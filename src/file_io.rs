use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use anyhow::{Context, Result};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

/// Write a complete sibling file before publishing it under its final name.
pub(crate) fn publish_file(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let temp = path.with_extension(format!("{:016x}.tmp", rand::random::<u64>()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .with_context(|| format!("创建临时文件 {}", temp.display()))?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = written
        .with_context(|| format!("写入临时文件 {}", temp.display()))
        .and_then(|()| {
            let from = HSTRING::from(temp.as_os_str());
            let to = HSTRING::from(path.as_os_str());
            // Same directory, with no copy/delete fallback.
            let flags = if replace {
                MOVEFILE_WRITE_THROUGH | MOVEFILE_REPLACE_EXISTING
            } else {
                MOVEFILE_WRITE_THROUGH
            };
            unsafe { MoveFileExW(&from, &to, flags) }
                .with_context(|| format!("提交文件 {}", path.display()))
        });
    if result.is_err() {
        if let Some(warning) = cleanup_file(&temp) {
            return result.context(warning);
        }
    }
    result
}

pub(crate) fn cleanup_file(path: &Path) -> Option<String> {
    if path.as_os_str().is_empty() {
        return None;
    }
    match fs::remove_file(path) {
        Ok(()) => None,
        Err(err) if err.kind() == ErrorKind::NotFound => None,
        Err(err) => Some(format!("未能清理 {}：{err}", path.display())),
    }
}
