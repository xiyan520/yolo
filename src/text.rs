//! 敏感字面量的运行时解码。
//!
//! 编译进 PE 的只是异或密文：对 exe 或进程内存做字符串扫描时，拿不到
//! `System Monitor`、`DesktopHelper`、`[hide]` 这类可直接当签名的词。
//!
//! 密文由 `encode` 在编译期算出，明文只存在于源码里，不落 `.rodata`。
//! 单字节异或只提高扫描成本，不是加密。

/// 编译期异或：`const SEALED: [u8; N] = text::encode(b"...", KEY);`
pub(crate) const fn encode<const N: usize>(plain: &[u8; N], key: u8) -> [u8; N] {
    let mut out = [0u8; N];
    let mut index = 0;
    while index < N {
        out[index] = plain[index] ^ key;
        index += 1;
    }
    out
}

/// 运行时解回明文（按 UTF-8 解释，ASCII 与中文都能还原）。
pub(crate) fn decode(encoded: &[u8], key: u8) -> String {
    let bytes: Vec<u8> = encoded.iter().map(|byte| byte ^ key).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}
