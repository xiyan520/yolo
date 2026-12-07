//! 构建期把内嵌模型从明文 ONNX 变成异或密文。
//!
//! `assets/<id>.onnx` → `$OUT_DIR/<id>.bin`（`[u32 校验][密文]`），密钥常量写进
//! `$OUT_DIR/sealed_key.rs`，由 `src/models/presets.rs` 用 `include!` 取用。
//! 这样 PE 里不再出现连续的 ONNX protobuf 结构（`0x08 0x07` 起的大块）。
//!
//! 只依赖 std。异或是混淆，不是加密——容器加密仍然由 `models/encrypted.rs` 负责。

use std::path::PathBuf;

/// 与 `models/presets.rs` 里的 `SEALED_KEY` 必须一致：两者由同一个 include 生成。
const KEY: [u8; 32] = [
    0x3C, 0x91, 0x5E, 0x27, 0xD4, 0x6A, 0x0B, 0xF8, 0x13, 0x8C, 0x47, 0xA9, 0x02, 0xE5, 0x7B,
    0x36, 0xC8, 0x5D, 0x94, 0x1E, 0xB7, 0x60, 0x2D, 0xFA, 0x49, 0x83, 0x0C, 0xD7, 0x6E, 0x21,
    0x9B, 0x54,
];

fn fnv1a(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for byte in bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn seal(plain: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(plain.len() + 4);
    out.extend_from_slice(&fnv1a(plain).to_le_bytes());
    for (index, byte) in plain.iter().enumerate() {
        out.push(byte ^ KEY[index % KEY.len()]);
    }
    out
}

fn main() {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    for id in ["sjz1", "v26m"] {
        let source = PathBuf::from("assets").join(format!("{id}.onnx"));
        println!("cargo:rerun-if-changed=assets/{id}.onnx");
        let plain = std::fs::read(&source).unwrap_or_else(|error| {
            panic!(
                "缺少 {}（{error}）：内嵌模型需要它，见 README「环境要求」",
                source.display()
            )
        });
        std::fs::write(out_dir.join(format!("{id}.bin")), seal(&plain))
            .expect("写入密封模型");
    }
    let key: Vec<String> = KEY.iter().map(|byte| format!("0x{byte:02X}")).collect();
    std::fs::write(
        out_dir.join("sealed_key.rs"),
        format!("pub(super) const SEALED_KEY: [u8; 32] = [{}];\n", key.join(", ")),
    )
    .expect("写入密封密钥");
}
