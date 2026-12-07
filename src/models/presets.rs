use super::*;

/// Built-in model presets from `ModelManager`'s static table.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ModelKind,
    pub image_size: i32,
}

pub const PRESETS: &[Preset] = &[
    Preset { id: "cf", name: "CF", kind: ModelKind::YoloV5, image_size: 320 },
    Preset { id: "wa", name: "瓦", kind: ModelKind::YoloV5, image_size: 320 },
    Preset { id: "sjz1", name: "三角洲", kind: ModelKind::Yolo11, image_size: 320 },
    Preset { id: "cs2", name: "CS2", kind: ModelKind::YoloV5, image_size: 320 },
    Preset { id: "pubg", name: "PUBG", kind: ModelKind::YoloV5, image_size: 320 },
    Preset { id: "marvel", name: "漫威争锋", kind: ModelKind::YoloV5, image_size: 320 },
    Preset { id: "valorant", name: "无畏契约", kind: ModelKind::YoloV5, image_size: 320 },
    Preset { id: "darkzone", name: "暗区突围", kind: ModelKind::YoloV8, image_size: 320 },
    Preset { id: "peacekeeper", name: "和平精英", kind: ModelKind::YoloV5, image_size: 320 },
    Preset { id: "lostlight", name: "LOSTLIGHT", kind: ModelKind::YoloV5, image_size: 320 },
    Preset { id: "v26m", name: "V26m", kind: ModelKind::Yolo26, image_size: 640 },
];

// 密封密钥由 `build.rs` 生成，保证与构建期封装用的是同一份。
include!(concat!(env!("OUT_DIR"), "/sealed_key.rs"));

/// Models compiled into this binary: written into the library on first run and
/// registered under their stable ids. `bytes` 是构建期密封过的映像，不是明文 ONNX。
pub(super) struct Bundled {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) kind: ModelKind,
    pub(super) image_size: i32,
    pub(super) num_classes: i32,
    pub(super) output_shape: &'static str,
    pub(super) bytes: &'static [u8],
}

pub const BUNDLED_SJZ1_ID: &str = "sjz1";
pub const BUNDLED_V26M_ID: &str = "v26m";

pub(super) static BUNDLED: &[Bundled] = &[
    Bundled {
        id: BUNDLED_SJZ1_ID,
        name: "三角洲",
        description: "内置默认模型（YOLO11n · 320 · 7 类）",
        kind: ModelKind::Yolo11,
        image_size: 320,
        num_classes: 7,
        output_shape: "[1, 11, 2100]",
        bytes: include_bytes!(concat!(env!("OUT_DIR"), "/sjz1.bin")),
    },
    Bundled {
        id: BUNDLED_V26M_ID,
        name: "V26m",
        description: "内置端到端模型（YOLO26m · 640 · 9 类 · 无 NMS）",
        kind: ModelKind::Yolo26,
        image_size: 640,
        num_classes: 9,
        output_shape: "[1, 300, 6]",
        bytes: include_bytes!(concat!(env!("OUT_DIR"), "/v26m.bin")),
    },
];

fn fnv1a(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for byte in bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// 解回明文 ONNX。校验和或密钥不一致时返回 `None`（构建产物与源码不同步）。
pub(super) fn unseal(sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < 4 {
        return None;
    }
    let body = &sealed[4..];
    let plain: Vec<u8> = body
        .iter()
        .enumerate()
        .map(|(index, byte)| byte ^ SEALED_KEY[index % SEALED_KEY.len()])
        .collect();
    let check = u32::from_le_bytes(sealed[..4].try_into().ok()?);
    (fnv1a(&plain) == check).then_some(plain)
}
