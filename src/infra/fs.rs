use crate::infra::error::Result;
use std::path::{Path, PathBuf};

/// Recursively collect all file paths under `root` that match any of the given extensions.
/// If `extensions` is empty, collects all files.
pub fn collect_files(root: &Path, extensions: &[&str]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    if root.is_file() {
        files.push(root.to_path_buf());
        return Ok(files);
    }
    for entry in walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            let path = entry.path();
            if extensions.is_empty() {
                files.push(path.to_path_buf());
            } else if let Some(ext) = path.extension() {
                let ext = ext.to_string_lossy().to_lowercase();
                if extensions.iter().any(|e| e.to_lowercase() == ext) {
                    files.push(path.to_path_buf());
                }
            }
        }
    }
    Ok(files)
}

/// Extract file extension as lowercase string.
pub fn extension(path: &Path) -> Option<String> {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
}
