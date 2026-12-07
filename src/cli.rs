//! 命令行入口解析：`--replay` / `--encrypt-model` / `--map`。
//!
//! 只解析参数，不执行；`main` 负责按返回值走对应分支。

use std::path::PathBuf;

/// `--replay <png>`：用当前模型对一张截图跑一次检测，不开窗口、不动鼠标。
pub(crate) fn replay_request() -> Option<PathBuf> {
    flag_value("--replay").map(PathBuf::from)
}

/// `--encrypt-model <plain.onnx> <out>`：按本安装的容器重新封装后退出。
pub(crate) fn encrypt_request() -> Option<(PathBuf, PathBuf)> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--encrypt-model" {
            let source = args.next()?;
            let destination = args.next()?;
            return Some((source.into(), destination.into()));
        }
    }
    None
}

/// `--map <dll>`：手动映射一个 DLL（模块与依赖都不进加载器链表）。
pub(crate) fn map_request() -> Option<PathBuf> {
    flag_value("--map").map(PathBuf::from)
}

fn flag_value(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next();
        }
    }
    None
}
