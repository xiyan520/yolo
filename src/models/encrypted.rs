//! Machine-bound model container (original `MachineCodeService`).
//!
//! On-disk layout, little endian:
//!   magic "PDAIMBEN" (8) | salt (32) | IV (16) | cipher_len (i32)
//!   | AES-256-CBC/PKCS7 ciphertext | version (i32)
//!   | SHA-256(machine code) as .NET BinaryWriter string
//!   | [version >= 3: has_expiration (bool), DateTime.FromBinary (i64)]
//!
//! Key = PBKDF2-HMAC-SHA256(machine code, salt, 100000, 32 bytes). The shipped
//! build of the original returns a fixed machine code, so `.mbonx` files are
//! not actually hardware-bound; we keep the same constant for compatibility.

use std::fs;
use std::path::Path;

use aes::Aes256;
use anyhow::{bail, Context, Result};
use cbc::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};

const MAGIC: &[u8; 8] = b"PDAIMBEN";
const MACHINE_CODE: &str = "8F4C2B9D-7A31-4E26-B18C-90D4A77E5B39";
const SALT_LEN: usize = 32;
const IV_LEN: usize = 16;
const PBKDF2_ROUNDS: u32 = 100_000;
/// .NET ticks between 0001-01-01 and 1970-01-01.
const DOTNET_EPOCH_SECS: i64 = 62_135_596_800;

type Encryptor = cbc::Encryptor<Aes256>;
type Decryptor = cbc::Decryptor<Aes256>;

pub(crate) fn is_encrypted(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 8];
    file.read_exact(&mut magic).is_ok() && &magic == MAGIC
}

/// `None` for a plain `.onnx`, `Some(plaintext)` for a `.mbonx`. ONNX Runtime
/// accepts the decrypted bytes directly, so no temporary model ever hits disk.
pub(crate) fn load(path: &Path) -> Result<Option<Vec<u8>>> {
    if !is_encrypted(path) {
        return Ok(None);
    }
    let data = fs::read(path).with_context(|| format!("读取加密模型 {}", path.display()))?;
    Ok(Some(
        decrypt_bytes(&data).with_context(|| format!("解密模型 {}", path.display()))?,
    ))
}

pub(crate) fn encrypt_file(source: &Path, destination: &Path) -> Result<()> {
    let plain = fs::read(source).with_context(|| format!("读取模型 {}", source.display()))?;
    let container = encrypt_bytes(&plain)?;
    fs::write(destination, container)
        .with_context(|| format!("写入加密模型 {}", destination.display()))
}

pub(crate) fn encrypt_bytes(plain: &[u8]) -> Result<Vec<u8>> {
    use rand::RngCore;
    let mut salt = [0u8; SALT_LEN];
    let mut iv = [0u8; IV_LEN];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    rand::rngs::OsRng.fill_bytes(&mut iv);
    let key = derive_key(&salt);
    let cipher = Encryptor::new_from_slices(&key, &iv)
        .map_err(|_| anyhow::anyhow!("AES 密钥长度错误"))?
        .encrypt_padded_vec_mut::<Pkcs7>(plain);
    let mut out = Vec::with_capacity(MAGIC.len() + SALT_LEN + IV_LEN + 8 + cipher.len() + 65);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&iv);
    out.extend_from_slice(&(cipher.len() as i32).to_le_bytes());
    out.extend_from_slice(&cipher);
    out.extend_from_slice(&2i32.to_le_bytes());
    write_dotnet_string(&mut out, &machine_hash());
    Ok(out)
}

pub(crate) fn decrypt_bytes(data: &[u8]) -> Result<Vec<u8>> {
    let mut reader = Reader::new(data);
    if reader.take(MAGIC.len())? != MAGIC {
        bail!("不是加密模型（缺少 PDAIMBEN 头）");
    }
    let salt = reader.take(SALT_LEN)?;
    let iv = reader.take(IV_LEN)?;
    let len = reader.i32()?;
    if len < 0 {
        bail!("加密模型长度无效");
    }
    let cipher = reader.take(len as usize)?;
    let version = reader.i32()?;
    let stored_hash = reader.dotnet_string()?;
    if stored_hash != machine_hash() {
        bail!("机器码不匹配，无法使用此加密模型");
    }
    if version >= 3 && reader.bool()? {
        let ticks = reader.i64()? & 0x3FFF_FFFF_FFFF_FFFF;
        let unix = ticks / 10_000_000 - DOTNET_EPOCH_SECS;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        if now > unix {
            bail!("加密模型已过期（{}）", crate::log::format_unix(unix));
        }
    }
    let key = derive_key(salt);
    Decryptor::new_from_slices(&key, iv)
        .map_err(|_| anyhow::anyhow!("AES 密钥长度错误"))?
        .decrypt_padded_vec_mut::<Pkcs7>(cipher)
        .map_err(|_| anyhow::anyhow!("加密模型数据损坏"))
}

fn derive_key(salt: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(
        MACHINE_CODE.as_bytes(),
        salt,
        PBKDF2_ROUNDS,
        &mut key,
    );
    key
}

fn machine_hash() -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(MACHINE_CODE.as_bytes()))
}

/// .NET `BinaryWriter.Write(string)`: 7-bit encoded byte length + UTF-8.
fn write_dotnet_string(out: &mut Vec<u8>, value: &str) {
    let mut len = value.len();
    loop {
        let mut byte = (len & 0x7F) as u8;
        len >>= 7;
        if len != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if len == 0 {
            break;
        }
    }
    out.extend_from_slice(value.as_bytes());
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(len).context("加密模型长度溢出")?;
        if end > self.data.len() {
            bail!("加密模型被截断");
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn i32(&mut self) -> Result<i32> {
        let bytes = self.take(4)?;
        Ok(i32::from_le_bytes(bytes.try_into().expect("4 bytes")))
    }

    fn i64(&mut self) -> Result<i64> {
        let bytes = self.take(8)?;
        Ok(i64::from_le_bytes(bytes.try_into().expect("8 bytes")))
    }

    fn bool(&mut self) -> Result<bool> {
        Ok(self.take(1)?[0] != 0)
    }

    fn dotnet_string(&mut self) -> Result<String> {
        let mut len = 0usize;
        let mut shift = 0u32;
        loop {
            let byte = self.take(1)?[0];
            len |= ((byte & 0x7F) as usize) << shift;
            if byte & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 28 {
                bail!("加密模型字符串长度无效");
            }
        }
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).context("加密模型字符串不是 UTF-8")
    }
}

#[cfg(test)]
mod tests {
    use super::{decrypt_bytes, encrypt_bytes, is_encrypted, load, write_dotnet_string};

    #[test]
    fn round_trip_keeps_the_model_bytes() {
        let plain = b"\x08\x07onnx-test-payload".repeat(10);
        let container = encrypt_bytes(&plain).expect("encrypt");
        assert_eq!(&container[..8], b"PDAIMBEN");
        assert_eq!(decrypt_bytes(&container).expect("decrypt"), plain);
    }

    #[test]
    fn tampering_is_rejected() {
        let mut container = encrypt_bytes(b"payload").expect("encrypt");
        let last = container.len() - 1;
        container[last] ^= 0xFF;
        assert!(decrypt_bytes(&container).is_err());
    }

    #[test]
    fn dotnet_string_prefix_matches_binarywriter() {
        let mut out = Vec::new();
        write_dotnet_string(&mut out, &"a".repeat(64));
        assert_eq!(out[0], 64);
        assert_eq!(out.len(), 65);
    }

    #[test]
    fn decrypts_a_container_written_by_the_original() {
        // `MachineCodeService.EncryptModelWithMachineCode` on
        // `b"IVE-MBONX-TEST!!"` with the shipped machine code.
        let data: [u8; 161] = [
            0x50, 0x44, 0x41, 0x49, 0x4d, 0x42, 0x45, 0x4e, 0xf3, 0x23, 0x87, 0xc7, 0x75, 0x27,
            0x2b, 0xca, 0x91, 0xf8, 0x9d, 0xcd, 0x04, 0xcc, 0xd8, 0x60, 0x97, 0x78, 0xeb, 0xf5,
            0x18, 0xc2, 0xf7, 0x2a, 0x7c, 0x38, 0xf3, 0x73, 0xdd, 0x50, 0xd5, 0x1b, 0x14, 0x42,
            0x97, 0x30, 0xcc, 0x53, 0x4e, 0xd9, 0x87, 0x74, 0xfc, 0x83, 0xe4, 0xe6, 0x59, 0x87,
            0x20, 0x00, 0x00, 0x00, 0xe5, 0xd9, 0xdf, 0x56, 0x39, 0xe3, 0x12, 0x48, 0x1e, 0x8a,
            0x5e, 0xe4, 0xb2, 0xf7, 0x08, 0xef, 0x57, 0xa2, 0xc3, 0xa0, 0xe2, 0x22, 0x4a, 0x3e,
            0x42, 0xe6, 0xd1, 0x48, 0xe3, 0xe1, 0x34, 0xed, 0x02, 0x00, 0x00, 0x00, 0x40, 0x30,
            0x35, 0x38, 0x36, 0x39, 0x37, 0x62, 0x62, 0x65, 0x34, 0x63, 0x36, 0x61, 0x32, 0x39,
            0x66, 0x34, 0x37, 0x65, 0x39, 0x35, 0x31, 0x37, 0x32, 0x64, 0x31, 0x63, 0x33, 0x61,
            0x39, 0x37, 0x38, 0x62, 0x62, 0x30, 0x37, 0x66, 0x37, 0x64, 0x66, 0x36, 0x64, 0x30,
            0x37, 0x35, 0x64, 0x62, 0x64, 0x38, 0x33, 0x32, 0x64, 0x38, 0x30, 0x65, 0x61, 0x61,
            0x37, 0x61, 0x37, 0x31, 0x33, 0x64, 0x35,
        ];
        assert_eq!(decrypt_bytes(&data).expect("decrypt"), b"IVE-MBONX-TEST!!");
    }

    #[test]
    fn plain_and_encrypted_files_load_correctly() {
        let dir = crate::test_dir::TestDir::new();
        let plain = dir.path().join("plain.onnx");
        std::fs::write(&plain, b"onnx").unwrap();
        assert!(!is_encrypted(&plain));
        assert!(load(&plain).unwrap().is_none());

        let payload = b"PDAIMBEN-model-body".repeat(8);
        let encrypted = dir.path().join("model.mbonx");
        std::fs::write(&encrypted, encrypt_bytes(&payload).unwrap()).unwrap();
        assert!(is_encrypted(&encrypted));
        assert_eq!(load(&encrypted).unwrap().unwrap(), payload);
    }
}
