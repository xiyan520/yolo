//! 落盘物统一位置：`%LOCALAPPDATA%\<8hex>\`。
//!
//! 目录名由用户名 + 用户目录 + 机器名的哈希派生：无状态（不写注册表、不留指针
//! 文件）、可重建、不可预测，也不随 exe 位置变化（自我安装后会挪到别处）。
//!
//! 旧位置（exe 旁 `config.json`、`%APPDATA%\DesktopHelper\Models`）在启动时
//! **改名迁移**到新位置；改名失败（跨卷）才保留原文件。

use std::path::PathBuf;
use std::sync::OnceLock;

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

use crate::text;

const KEY: u8 = 0x5A;
const LEGACY_HELPER: [u8; 13] = text::encode(b"DesktopHelper", KEY);
const LEGACY_MODELS: [u8; 6] = text::encode(b"Models", KEY);
const LEGACY_CONFIG: [u8; 11] = text::encode(b"config.json", KEY);
const LEGACY_INDEX: [u8; 11] = text::encode(b"models.json", KEY);
const LEGACY_KEY: [u8; 10] = text::encode(b"models.key", KEY);

fn token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| {
        let mut hasher = Sha256::new();
        hasher.update(b"ive-rs paths");
        for key in ["USERNAME", "USERPROFILE", "COMPUTERNAME"] {
            hasher.update(std::env::var(key).unwrap_or_default().as_bytes());
        }
        let digest = hasher.finalize();
        digest[..4].iter().map(|byte| format!("{byte:02x}")).collect()
    })
}

fn local_app_data() -> PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
}

/// 本次安装的根目录。所有落盘物都在它下面。
/// `IVE_PORTABLE=1` 时退化为 exe 同目录（便携模式，不自我安装也不迁移）。
pub(crate) fn root() -> PathBuf {
    if portable() {
        if let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
        {
            return dir;
        }
    }
    local_app_data().join(token())
}

pub(crate) fn config_file() -> PathBuf {
    root().join(format!("{}.cfg", token()))
}

pub(crate) fn key_file() -> PathBuf {
    root().join(format!("{}.k", token()))
}

pub(crate) fn models_dir() -> PathBuf {
    root().join("m")
}

pub(crate) fn plugin_dir() -> PathBuf {
    root().join("p")
}

pub(crate) fn cache_dir() -> PathBuf {
    root().join("c")
}

/// 自我安装后的 exe 名字。
pub(crate) fn exe_file() -> PathBuf {
    root().join(format!("{}.exe", token()))
}

pub(crate) fn portable() -> bool {
    std::env::var_os("IVE_PORTABLE").is_some()
}

/// 本安装的短标记（8 位十六进制），用于索引/配置文件命名。
pub(crate) fn tag() -> &'static str {
    token()
}

fn legacy_models_dir() -> Option<PathBuf> {
    let base = std::env::var("APPDATA").ok()?;
    Some(
        PathBuf::from(base)
            .join(text::decode(&LEGACY_HELPER, KEY))
            .join(text::decode(&LEGACY_MODELS, KEY)),
    )
}

fn legacy_config_file() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join(text::decode(&LEGACY_CONFIG, KEY)))
}

/// 把旧位置的文件改名到新位置。返回（迁走的文件数, 是否还有残留）。
pub(crate) fn migrate_legacy() -> (usize, bool) {
    let mut moved = 0;
    if let Some(legacy) = legacy_models_dir() {
        if legacy.is_dir() {
            let target = models_dir();
            let _ = std::fs::create_dir_all(&target);
            if let Ok(read) = std::fs::read_dir(&legacy) {
                for entry in read.flatten() {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }
                    let Some(name) = path.file_name().map(|name| name.to_owned()) else {
                        continue;
                    };
                    let destination = target.join(name);
                    if destination.exists() {
                        continue;
                    }
                    if std::fs::rename(&path, &destination).is_ok() {
                        moved += 1;
                    }
                }
            }
            let empty = std::fs::read_dir(&legacy).is_ok_and(|mut read| read.next().is_none());
            if empty {
                let _ = std::fs::remove_dir(&legacy);
            }
            // 旧索引/密钥文件只是名字不同：跟着改名才能保住用户已导入的模型。
            // 索引属于模型库目录（`ModelStore::load_at` 在那里找），不能放到根目录。
            let legacy_index = target.join(text::decode(&LEGACY_INDEX, KEY));
            let index = target.join(format!("{}.idx", tag()));
            if legacy_index.is_file() && !index.exists() {
                let _ = std::fs::rename(&legacy_index, index);
            }
            let legacy_key = target.join(text::decode(&LEGACY_KEY, KEY));
            if legacy_key.is_file() && !key_file().exists() {
                let _ = std::fs::rename(&legacy_key, key_file());
                moved += 1;
            }
        }
    }
    if let Some(legacy) = legacy_config_file() {
        if legacy.is_file() && !config_file().exists() {
            let _ = std::fs::create_dir_all(root());
            if std::fs::rename(&legacy, config_file()).is_ok() {
                moved += 1;
            }
        }
    }
    let leftover = legacy_models_dir().is_some_and(|path| path.exists())
        || legacy_config_file().is_some_and(|path| path.exists());
    (moved, leftover)
}
/// 自我安装时需要跟过去的旁路 DLL：ORT 的 `load-dynamic` 会按 exe 目录找
/// `onnxruntime.dll`，驱动后端的 `gh.dll` / `kb.dll` 也在同一个目录。
const SIDE_DLLS: [&str; 4] = ["onnxruntime.dll", "DirectML.dll", "gh.dll", "kb.dll"];

/// 首次运行自我安装：把自身（和旁路 DLL）复制到安装根目录并以子进程接管，
/// 原进程退出。返回 `true` 表示已把控制权交给子进程。
///
/// 不写注册表 Run 键、不建计划任务、不装服务，也不删除源文件。
pub(crate) fn ensure_installed() -> Result<bool> {
    let target = exe_file();
    let current = std::env::current_exe()?;
    if current == target || std::env::var_os("IVE_INSTALLED").is_some() {
        return Ok(false);
    }
    if !target.exists() {
        let source_dir = current.parent().map(|dir| dir.to_path_buf());
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("创建 {}", parent.display()))?;
        }
        std::fs::copy(&current, &target)
            .with_context(|| format!("复制自身到 {}", target.display()))?;
        if let (Some(source_dir), Some(target_dir)) = (source_dir, target.parent()) {
            for name in SIDE_DLLS {
                let source = source_dir.join(name);
                let destination = target_dir.join(name);
                if source.is_file() && !destination.exists() {
                    if let Err(err) = std::fs::copy(&source, &destination) {
                        // 缺 DLL 会在后端探测时暴露原因，这里不阻断启动。
                        crate::logwarn!("[startup] 复制 {name} 失败: {err}");
                    }
                }
            }
        }
    }
    // 无论刚复制还是已就位，都把控制权交给安装副本：旁路 DLL 与落盘位置都在
    // 那边，原位置继续跑会拿到不同的运行库搜索路径。
    std::process::Command::new(&target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .env("IVE_INSTALLED", "1")
        .spawn()
        .with_context(|| format!("启动 {}", target.display()))?;
    Ok(true)
}