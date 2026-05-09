use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "qdrant-cli")]
#[command(about = "个人 RAG CLI 工具 — 基于 Qdrant 的文档问答系统")]
#[command(version)]
pub struct Cli {
    /// 配置文件路径
    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,

    /// 详细日志输出
    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// 文档集管理
    Collection {
        #[command(subcommand)]
        command: CollectionCommands,
    },
    /// 文档管理
    Doc {
        #[command(subcommand)]
        command: DocCommands,
    },
    /// RAG 问答
    Ask(AskArgs),
    /// 配置管理
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
    /// 调试 RAG 管道各步骤，输出中间产物到文件
    Debug {
        /// 输出目录
        #[arg(long, default_value = ".debug")]
        out_dir: PathBuf,

        #[command(subcommand)]
        command: DebugCommands,
    },
    /// 直接查询和操作 Qdrant point 数据
    Data {
        /// 文档集名称
        collection: String,

        #[command(subcommand)]
        command: DataCommands,
    },
    /// 语义搜索，直接输出检索结果
    Search(SearchArgs),
    /// 爬取网页并保存为 Markdown
    Crawl(CrawlArgs),
    /// 低开销终端界面，用于文档导入和爬取管理
    Ui(UiArgs),
}

#[derive(Parser, Clone)]
pub struct SearchArgs {
    /// 文档集名称
    pub collection: String,
    /// 搜索查询文本
    pub query: String,
    /// 返回结果数量
    #[arg(short = 'k', long, default_value = "5", value_parser = parse_top_k)]
    pub top_k: usize,
    /// JSON 格式输出
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Clone)]
pub struct AskArgs {
    /// 文档集名称
    pub collection: String,
    /// 不加载/保存对话历史
    #[arg(long)]
    pub no_history: bool,
    /// 检索片段数量
    #[arg(long, default_value = "5", value_parser = parse_top_k)]
    pub top_k: usize,
    /// 自定义系统提示词
    #[arg(long)]
    pub system_prompt: Option<String>,
}

#[derive(Parser, Clone)]
pub struct CrawlArgs {
    /// sources.toml 路径
    #[arg(short, long)]
    pub sources: Option<PathBuf>,

    /// 输出目录
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// 只爬取指定名称的源
    #[arg(long)]
    pub name: Vec<String>,

    /// 爬取单个 URL
    #[arg(long)]
    pub url: Option<String>,

    /// 详细日志输出
    #[arg(short, long)]
    pub verbose: bool,
}

#[derive(Parser, Clone)]
pub struct UiArgs {
    /// sources.toml 路径
    #[arg(short, long)]
    pub sources: Option<PathBuf>,
}

fn parse_top_k(s: &str) -> std::result::Result<usize, String> {
    let value: usize = s.parse().map_err(|_| "必须是正整数".to_string())?;
    if value == 0 {
        Err("top_k 必须大于 0".to_string())
    } else {
        Ok(value)
    }
}

#[derive(Subcommand)]
pub enum CollectionCommands {
    /// 创建新文档集
    Create {
        /// 文档集名称
        name: String,
        /// 距离度量方式
        #[arg(long, default_value = "cosine")]
        distance: String,
    },
    /// 列出所有文档集
    List,
    /// 删除文档集
    Delete {
        /// 文档集名称
        name: String,
    },
    /// 查看文档集信息
    Info {
        /// 文档集名称
        name: String,
    },
}

#[derive(Subcommand)]
pub enum DocCommands {
    /// 添加文档到文档集
    Add {
        /// 文档集名称
        collection: String,
        /// 文件或目录路径
        path: PathBuf,
        /// 跳过已存在的文档
        #[arg(long)]
        skip_existing: bool,
    },
    /// 从文档集移除文档
    Remove {
        /// 文档集名称
        collection: String,
        /// 文档 ID
        doc_id: String,
    },
    /// 列出文档集中的文档
    List {
        /// 文档集名称
        collection: String,
    },
}

#[derive(Subcommand)]
pub enum DebugCommands {
    /// 解析文档，输出 chunks 到 .debug/parse/
    Parse {
        /// 文件路径
        path: PathBuf,
    },
    /// 解析文档并生成向量嵌入，输出到 .debug/embed/
    Embed {
        /// 文件路径
        path: PathBuf,
    },
    /// 对图片生成描述，输出到 .debug/vision/
    Vision {
        /// 图片文件路径
        path: PathBuf,
    },
    /// 向量化问题并检索，输出到 .debug/search/
    Search {
        /// 目标文档集
        collection: String,
        /// 检索问题
        question: String,
    },
    /// 构建完整 LLM prompt，输出到 .debug/prompt/
    Prompt {
        /// 目标文档集
        collection: String,
        /// 用户问题
        question: String,
    },
    /// 完整 RAG 流程，每步产物落盘到 .debug/chat/
    Chat {
        /// 目标文档集
        collection: String,
        /// 用户问题
        question: String,
    },
}

#[derive(Subcommand)]
pub enum ConfigCommands {
    /// 初始化默认配置文件
    Init,
    /// 显示当前配置
    Show,
}

#[derive(Subcommand)]
pub enum DataCommands {
    /// 分页列出 points（cursor-based 翻页）
    List {
        /// 返回数量
        #[arg(long, default_value = "50")]
        limit: u64,
        /// 翻页游标（上一页返回的 next_cursor 值）
        #[arg(long)]
        cursor: Option<String>,
        /// JSON 格式输出
        #[arg(long)]
        json: bool,
        /// 包含向量
        #[arg(long)]
        with_vector: bool,
    },
    /// 查看单个 point 详情
    Show {
        /// Point ID (UUID)
        id: String,
        /// JSON 格式输出
        #[arg(long)]
        json: bool,
        /// 包含向量
        #[arg(long)]
        with_vector: bool,
    },
    /// 统计 point 数量
    Count {
        /// 按 doc_id 分组统计
        #[arg(long)]
        by_doc: bool,
    },
    /// 删除单个 point
    Delete {
        /// Point ID (UUID)
        id: String,
    },
    /// 按 doc_id 批量删除
    DeleteByDoc {
        /// 文档 ID
        doc_id: String,
        /// 跳过确认
        #[arg(long)]
        force: bool,
    },
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn test_parse_ui_command_defaults() {
        let cli = Cli::parse_from(["qdrant-cli", "ui"]);
        match cli.command {
            Commands::Ui(args) => {
                assert!(args.sources.is_none());
            }
            _ => panic!("expected ui command"),
        }
    }

    #[test]
    fn test_parse_ui_command_sources_path() {
        let cli = Cli::parse_from(["qdrant-cli", "ui", "--sources", "custom-sources.toml"]);
        match cli.command {
            Commands::Ui(args) => {
                assert_eq!(
                    args.sources.as_deref(),
                    Some(std::path::Path::new("custom-sources.toml"))
                );
            }
            _ => panic!("expected ui command"),
        }
    }
}
