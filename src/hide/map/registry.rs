//! 已映射模块登记表。
//!
//! 键是 DLL 文件名小写（`gh.dll`、`kb.dll`、`probe.dll`）：同一文件名只映射
//! 一份，不论候选路径。登记发生在导入解析之前，循环依赖才能拿到已可用基址。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct MappedModule {
    pub key: String,
    pub path: PathBuf,
    pub base: usize,
    pub size: usize,
}

fn table() -> &'static Mutex<HashMap<String, MappedModule>> {
    static TABLE: OnceLock<Mutex<HashMap<String, MappedModule>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn insert(module: MappedModule) {
    if let Ok(mut table) = table().lock() {
        table.insert(module.key.clone(), module);
    }
}

pub(crate) fn get(key: &str) -> Option<MappedModule> {
    table().lock().ok()?.get(key).cloned()
}

pub(crate) fn base(key: &str) -> Option<usize> {
    get(key).map(|module| module.base)
}

pub(crate) fn remove(key: &str) {
    if let Ok(mut table) = table().lock() {
        table.remove(key);
    }
}
