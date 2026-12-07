//! 本机密钥环：容器密钥不再来自二进制里的常量。
//!
//! 原版 `MachineCodeService` 把机器码硬编码成 `8F4C2B9D-…`，反编译就能解密
//! 所有 `.mbonx`。这里改成首次运行生成 32 字节随机密钥，保存在模型库目录的
//! `models.key`；容器密钥由它与**每次启动**新生成的 salt 派生。于是：
//!
//! * 二进制里没有任何可提取的密钥常量；
//! * 同一模型两次启动后的磁盘字节完全不同，没有稳定特征；
//! * 换机或删掉 `models.key` 后旧容器不可读，内置模型会自动用内嵌字节重新封装。

use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::file_io::publish_file;

pub(crate) const KEY_LEN: usize = 32;
const FILE_MAGIC: &[u8; 4] = b"IvK1";
const TOKEN_HEX: usize = 8;

static KEY: OnceLock<[u8; KEY_LEN]> = OnceLock::new();
static TOKEN: OnceLock<String> = OnceLock::new();

fn key_path() -> PathBuf {
    crate::paths::key_file()
}

/// 本机密钥。首次调用时读取或生成，之后全程复用（同一进程内一致）。
pub(crate) fn install_key() -> &'static [u8; KEY_LEN] {
    KEY.get_or_init(|| match read() {
        Some((key, token)) => {
            let _ = TOKEN.set(token);
            key
        }
        None => {
            let (key, token) = generate();
            write(&key, &token);
            let _ = TOKEN.set(token);
            key
        }
    })
}

/// 本次安装的容器扩展名（8 位十六进制）。替代固定的 `.mbonx` 后缀，因此
/// 目录里连"这是哪种容器"都不再是稳定特征。
pub(crate) fn blob_ext() -> String {
    let _ = install_key();
    TOKEN.get().cloned().unwrap_or_else(|| "blob".to_string())
}

fn read() -> Option<([u8; KEY_LEN], String)> {
    let data = fs::read(key_path()).ok()?;
    if data.len() < 4 + KEY_LEN + 1 || &data[..4] != FILE_MAGIC {
        return None;
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&data[4..4 + KEY_LEN]);
    let len = *data.get(4 + KEY_LEN)? as usize;
    let raw = data.get(5 + KEY_LEN..5 + KEY_LEN + len)?;
    let token = String::from_utf8(raw.to_vec()).ok()?;
    if token.len() != TOKEN_HEX || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some((key, token.to_ascii_lowercase()))
}

fn generate() -> ([u8; KEY_LEN], String) {
    use rand::RngCore;
    let mut rng = rand::rngs::OsRng;
    let mut key = [0u8; KEY_LEN];
    rng.fill_bytes(&mut key);
    let mut raw = [0u8; 4];
    rng.fill_bytes(&mut raw);
    let token = raw.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    (key, token)
}

fn write(key: &[u8; KEY_LEN], token: &str) {
    let path = key_path();
    let mut data = Vec::with_capacity(5 + KEY_LEN + token.len());
    data.extend_from_slice(FILE_MAGIC);
    data.extend_from_slice(key);
    data.push(token.len() as u8);
    data.extend_from_slice(token.as_bytes());
    if let Err(err) = publish_file(&path, &data, true) {
        crate::logwarn!(
            "[keyring] 写入 {} 失败，密钥只在本次进程内有效: {err:#}",
            path.display()
        );
    }
}
