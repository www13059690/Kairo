use crate::infra::error::{AppError, Result};
use crate::model::chat::ChatMessage;
use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

#[derive(Debug, Serialize)]
pub struct LlmRecord {
    pub timestamp: String,
    pub source: String,
    pub provider: String,
    pub latency_ms: u64,
    pub messages: Vec<ChatMessage>,
    pub response: String,
}

pub struct LlmRecorder {
    log_dir: PathBuf,
    max_file_size: u64,
    max_files: usize,
    current_writer: Option<BufWriter<File>>,
    current_size: u64,
    current_index: usize,
}

impl LlmRecorder {
    pub fn new(log_dir: PathBuf, max_file_size: u64, max_files: usize) -> Result<Self> {
        fs::create_dir_all(&log_dir)
            .map_err(|e| AppError::Config(format!("创建日志目录失败: {e}")))?;

        let (index, size) = Self::find_latest_file(&log_dir, max_file_size)?;

        let mut recorder = Self {
            log_dir,
            max_file_size,
            max_files,
            current_writer: None,
            current_size: size,
            current_index: index,
        };

        if recorder.current_writer.is_none() {
            recorder.open_new_file()?;
        }

        Ok(recorder)
    }

    fn file_path(log_dir: &PathBuf, index: usize) -> PathBuf {
        log_dir.join(format!("llm_record_{:03}.jsonl", index))
    }

    fn find_latest_file(log_dir: &PathBuf, max_file_size: u64) -> Result<(usize, u64)> {
        let mut max_index = 0;
        let mut max_size = 0u64;

        if log_dir.exists() {
            for entry in fs::read_dir(log_dir)
                .map_err(|e| AppError::Config(format!("读取日志目录失败: {e}")))?
            {
                let entry = entry.map_err(|e| AppError::Config(format!("读取目录项失败: {e}")))?;
                let name = entry.file_name().to_string_lossy().to_string();

                if let Some(idx) = parse_file_index(&name) {
                    let meta = entry.metadata().map_err(|e| {
                        AppError::Config(format!("读取文件元数据失败: {e}"))
                    })?;
                    let size = meta.len();

                    if idx > max_index {
                        max_index = idx;
                        max_size = size;
                    }
                }
            }
        }

        if max_index == 0 {
            Ok((1, 0))
        } else if max_size >= max_file_size {
            Ok((max_index + 1, 0))
        } else {
            Ok((max_index, max_size))
        }
    }

    fn open_new_file(&mut self) -> Result<()> {
        if self.current_index > self.max_files {
            self.current_index = 1;
        }

        let path = Self::file_path(&self.log_dir, self.current_index);

        if path.exists() {
            fs::remove_file(&path)
                .map_err(|e| AppError::Config(format!("删除旧日志文件失败: {e}")))?;
        }

        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| AppError::Config(format!("打开日志文件失败: {e}")))?;

        self.current_writer = Some(BufWriter::new(file));
        self.current_size = 0;
        Ok(())
    }

    fn rotate(&mut self) -> Result<()> {
        if let Some(writer) = &mut self.current_writer {
            writer.flush().map_err(|e| AppError::Config(format!("刷新日志文件失败: {e}")))?;
        }
        self.current_writer = None;

        self.current_index += 1;
        if self.current_index > self.max_files {
            let oldest = Self::file_path(&self.log_dir, 1);
            if oldest.exists() {
                fs::remove_file(&oldest)
                    .map_err(|e| AppError::Config(format!("删除旧日志文件失败: {e}")))?;
            }
        }

        self.open_new_file()
    }

    pub fn write(&mut self, record: &LlmRecord) -> Result<()> {
        let line = serde_json::to_string(record)
            .map_err(|e| AppError::Config(format!("序列化日志记录失败: {e}")))?;
        let bytes = line.as_bytes();
        let record_size = bytes.len() as u64 + 1;

        if self.current_size + record_size > self.max_file_size && self.current_size > 0 {
            self.rotate()?;
        }

        if let Some(writer) = &mut self.current_writer {
            writer.write_all(bytes)
                .map_err(|e| AppError::Config(format!("写入日志失败: {e}")))?;
            writer.write_all(b"\n")
                .map_err(|e| AppError::Config(format!("写入日志换行失败: {e}")))?;
            writer.flush()
                .map_err(|e| AppError::Config(format!("刷新日志失败: {e}")))?;
            self.current_size += record_size;
        }

        Ok(())
    }
}

fn parse_file_index(name: &str) -> Option<usize> {
    let name = name.strip_prefix("llm_record_")?;
    let name = name.strip_suffix(".jsonl")?;
    name.parse::<usize>().ok()
}
