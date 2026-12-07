//! 每次启动用随机密钥重新封装的模型容器（v3）。
//!
//! 布局（little endian）：
//! ```text
//! tag(8)       SHA256(本机密钥 ‖ "tag")[..8]，每个安装不同，没有固定魔数
//! version(u32) 3
//! salt(32)     随机          iv(16)  随机
//! len(u32)     密文长度
//! mac(16)      SHA256(key ‖ tag ‖ version ‖ salt ‖ iv ‖ len ‖ cipher)[..16]
//! cipher       AES-256-CBC/PKCS7，key = SHA256(本机密钥 ‖ salt)
//! pad(0..=3072) 随机填充：文件大小同样每次启动都变
//! ```
//!
//! 磁盘上没有可识别的魔数、没有内置机器码，同一模型两次启动后的字节完全不同。
//! 旧版 `PDAIMBEN` 容器不再支持：它的密钥就是那个公开常量。

use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use aes::Aes256;
use anyhow::{anyhow, bail, Context, Result};
use cbc::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use sha2::{Digest, Sha256};

use super::keyring;

pub(crate) const VERSION: u32 = 3;
const TAG_LEN: usize = 8;
const SALT_LEN: usize = 32;
const IV_LEN: usize = 16;
const MAC_LEN: usize = 16;
const MAX_PAD: u32 = 3072;
const HEADER_LEN: usize = TAG_LEN + 4 + SALT_LEN + IV_LEN + 4 + MAC_LEN;
/// 旧容器的固定头，只用来给出可读的迁移提示。
const LEGACY_MAGIC: &[u8; 8] = b"PDAIMBEN";

type Encryptor = cbc::Encryptor<Aes256>;
type Decryptor = cbc::Decryptor<Aes256>;

/// 每个安装唯一的容器标记。它不是全局签名：别人机器上的容器头字节不同。
fn tag() -> &'static [u8; TAG_LEN] {
    static TAG: OnceLock<[u8; TAG_LEN]> = OnceLock::new();
    TAG.get_or_init(|| {
        let mut hasher = Sha256::new();
        hasher.update(keyring::install_key());
        hasher.update(b"tag");
        let digest = hasher.finalize();
        let mut out = [0u8; TAG_LEN];
        out.copy_from_slice(&digest[..TAG_LEN]);
        out
    })
}

/// 容器密钥：本机密钥 + 本次随机 salt，纯哈希派生（密钥本身已是高熵随机值，
/// 不需要口令拉伸，因此重新封装一个 80 MB 模型不会有可感知的启动开销）。
fn derive(salt: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(keyring::install_key());
    hasher.update(b"seal");
    hasher.update(salt);
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn mac(key: &[u8; 32], header: &[u8], cipher: &[u8]) -> [u8; MAC_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(key);
    hasher.update(header);
    hasher.update(cipher);
    let digest = hasher.finalize();
    let mut out = [0u8; MAC_LEN];
    out.copy_from_slice(&digest[..MAC_LEN]);
    out
}

fn random_bytes(len: usize) -> Vec<u8> {
    use rand::RngCore;
    let mut out = vec![0u8; len];
    rand::rngs::OsRng.fill_bytes(&mut out);
    out
}

/// 旧版 `PDAIMBEN` 容器（固定机器码，已不再支持）。只看 8 字节头，不读全文。
pub(crate) fn is_legacy(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; LEGACY_MAGIC.len()];
    file.read_exact(&mut magic).is_ok() && magic == *LEGACY_MAGIC
}

/// `None` 表示普通 `.onnx`；`Some(plaintext)` 表示本安装的容器。ONNX Runtime
/// 直接吃内存里的字节，所以解密后的模型从不落盘。
pub(crate) fn load(path: &Path) -> Result<Option<Vec<u8>>> {
    let data = fs::read(path).with_context(|| format!("读取模型 {}", path.display()))?;
    if data.len() >= LEGACY_MAGIC.len() && &data[..LEGACY_MAGIC.len()] == LEGACY_MAGIC {
        bail!(
            "{} 是旧版机器码容器，内置机器码已移除：用 `--encrypt-model` 重新封装，或从 Mods 重新导入",
            path.display()
        );
    }
    if data.len() < TAG_LEN || data[..TAG_LEN] != tag()[..] {
        return Ok(None);
    }
    Ok(Some(open(&data)?))
}

pub(crate) fn encrypt_file(source: &Path, destination: &Path) -> Result<()> {
    let plain = fs::read(source).with_context(|| format!("读取模型 {}", source.display()))?;
    let container = encrypt_bytes(&plain)?;
    fs::write(destination, container)
        .with_context(|| format!("写入加密模型 {}", destination.display()))
}

/// 一次全新的封装：随机 salt / IV / 填充长度，因此同一份明文每次结果都不同。
pub(crate) fn encrypt_bytes(plain: &[u8]) -> Result<Vec<u8>> {
    let salt = random_bytes(SALT_LEN);
    let iv = random_bytes(IV_LEN);
    let key = derive(&salt);
    let cipher = Encryptor::new_from_slices(&key, &iv)
        .map_err(|_| anyhow!("AES 密钥长度错误"))?
        .encrypt_padded_vec_mut::<Pkcs7>(plain);
    let mut head = Vec::with_capacity(HEADER_LEN);
    head.extend_from_slice(tag());
    head.extend_from_slice(&VERSION.to_le_bytes());
    head.extend_from_slice(&salt);
    head.extend_from_slice(&iv);
    head.extend_from_slice(&(cipher.len() as u32).to_le_bytes());
    let digest = mac(&key, &head, &cipher);
    head.extend_from_slice(&digest);
    let pad_len = (rand::random::<u32>() % (MAX_PAD + 1)) as usize;
    let mut out = head;
    out.extend_from_slice(&cipher);
    out.extend_from_slice(&random_bytes(pad_len));
    Ok(out)
}

fn open(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < HEADER_LEN {
        bail!("容器被截断");
    }
    let mut pos = TAG_LEN;
    let version = u32::from_le_bytes(data[pos..pos + 4].try_into().expect("4 bytes"));
    pos += 4;
    if version != VERSION {
        bail!("容器版本 {version} 不受支持");
    }
    let salt = &data[pos..pos + SALT_LEN];
    pos += SALT_LEN;
    let iv = &data[pos..pos + IV_LEN];
    pos += IV_LEN;
    let len = u32::from_le_bytes(data[pos..pos + 4].try_into().expect("4 bytes")) as usize;
    let header_end = pos + 4;
    pos += 4;
    let stored = &data[pos..pos + MAC_LEN];
    pos += MAC_LEN;
    let end = pos.checked_add(len).context("容器长度溢出")?;
    if end > data.len() {
        bail!("容器被截断");
    }
    let cipher = &data[pos..end];
    let key = derive(salt);
    let expected = mac(&key, &data[..header_end], cipher);
    if expected.as_slice() != stored {
        bail!("密钥不匹配或容器已损坏（换机、删掉本机密钥文件后需要重新导入模型）");
    }
    Decryptor::new_from_slices(&key, iv)
        .map_err(|_| anyhow!("AES 密钥长度错误"))?
        .decrypt_padded_vec_mut::<Pkcs7>(cipher)
        .map_err(|_| anyhow!("模型数据损坏（PKCS7 校验失败）"))
}
