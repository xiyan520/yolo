//! `Mods\*.dll` 插件槽：启动时手动映射，模块不进加载器链表。
//!
//! 任何失败都只影响该文件本身：其余插件与程序启动不受影响。

use std::path::{Path, PathBuf};

/// 返回（成功数, 失败描述）。
pub fn load_all() -> (usize, Vec<String>) {
    let directory = crate::models::ModelStore::mods_dir();
    let Ok(read) = std::fs::read_dir(&directory) else {
        return (0, Vec::new());
    };
    let mut files: Vec<PathBuf> = read
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_dll(path))
        .collect();
    files.sort();
    let erase = std::env::var_os("IVE_ERASE_HEADERS").is_some();
    let mut loaded = 0;
    let mut failed = Vec::new();
    for path in files {
        match super::map::map_hidden_with(&path, erase) {
            Ok(_) => loaded += 1,
            Err(error) => {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                failed.push(format!("{name}: {error:#}"));
            }
        }
    }
    (loaded, failed)
}

fn is_dll(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("dll"))
}
