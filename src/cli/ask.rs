use crate::app::rag_service::RagService;
use crate::cli::args::AskArgs;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use crate::provider::llm::recorder::LlmRecorder;
use rustyline::DefaultEditor;
use tracing::info;

pub async fn handle(args: AskArgs, config: &AppConfig) -> Result<()> {
    let mut rag_config = config.rag.clone();
    if let Some(prompt) = args.system_prompt {
        rag_config.system_prompt = prompt;
    }
    rag_config.top_k = args.top_k;

    let log_dir = crate::infra::config::config_dir().join("log/llm_record");
    let recorder = LlmRecorder::new(
        log_dir,
        config.log.llm_max_file_size,
        config.log.llm_max_files,
    )?;

    let mut service = RagService::new(
        &config.qdrant,
        &config.embedding,
        &config.llm,
        rag_config,
        recorder,
    )?;

    let mut conversation = if args.no_history {
        crate::model::chat::Conversation::default()
    } else {
        RagService::load_history(&args.collection).await?
    };

    println!("进入问答模式，输入 /quit 退出\n");

    let mut rl = DefaultEditor::new()
        .map_err(|e| crate::infra::error::AppError::Unknown(e.to_string()))?;
    loop {
        let readline = rl.readline("> ");
        match readline {
            Ok(line) => {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }

                // Handle built-in commands
                match line {
                    "/quit" | "/q" => break,
                    "/clear" => {
                        conversation.clear();
                        println!("对话历史已清空");
                        continue;
                    }
                    "/history" => {
                        for msg in &conversation.messages {
                            println!("{:?}: {}", msg.role, msg.content);
                        }
                        continue;
                    }
                    _ => {}
                }

                // Process question
                match service
                    .ask(&args.collection, line, &mut conversation)
                    .await
                {
                    Ok((answer, results)) => {
                        println!("\n{}\n", answer);
                        if !results.is_empty() {
                            println!("[引用来源]");
                            for r in &results {
                                println!("  - {} (score: {:.3})", r.file_name, r.score);
                            }
                            println!();
                        }
                    }
                    Err(e) => {
                        eprintln!("错误: {}", e);
                    }
                }
            }
            Err(_) => break,
        }
    }

    if !args.no_history {
        RagService::save_history(&args.collection, &conversation).await?;
        info!("对话历史已保存");
    }

    println!("再见！");
    Ok(())
}
