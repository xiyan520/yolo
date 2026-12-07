#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `ive-rs` - Rust rewrite of the vision engine in `IVE.exe`.
//!
//! Entry point: loads configuration and the model library, starts the inference
//! engine thread and hands the main thread to the GPUI front-end.
//!
//! Pipeline per frame (engine thread):
//!   GDI grab (centre square) -> ONNX Runtime inference (YOLOv8/YOLOv5) ->
//!   class filter -> sticky target selection -> angular aim delta -> mouse
//!   backend -> optional overlay + recoil + trigger.

mod aim;
mod backend;
mod capture;
mod classes;
mod cli;
mod config;
mod detector;
mod diagnose;
mod disguise;
mod engine;
mod file_io;
mod hide;
mod input;
mod log;
mod models;
mod overlay;
mod paths;
mod predict;
mod recoil;
mod replay;
mod text;
mod ui;
mod winutil;
#[cfg(test)]
mod test_dir;

use std::time::Instant;

use anyhow::Result;
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

use crate::config::Config;
use crate::engine::Shared;
use crate::models::ModelStore;

fn main() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        timeBeginPeriod(1);
    }
    if cli::replay_request().is_some()
        || cli::encrypt_request().is_some()
        || cli::map_request().is_some()
    {
        // The release build has no console; these CLI modes need one to print into.
        unsafe {
            let _ = windows::Win32::System::Console::AllocConsole();
        }
    }
    let result = run();
    unsafe { timeEndPeriod(1) };
    result
}

fn run() -> Result<()> {
    // 落盘物都在 `%LOCALAPPDATA%\<8hex>\`，旧位置在读写之前先改名迁入。
    if !crate::paths::portable() {
        let _ = crate::paths::migrate_legacy();
    }
    if let Some(dll) = cli::map_request() {
        // 手动映射：模块与依赖都不进加载器链表；进程存活期间可观察。
        let module = crate::hide::map_hidden(&dll)?;
        eprintln!(
            "已无痕映射 {} @ 0x{:X} · {} 字节",
            module.key, module.base, module.size
        );
        eprintln!("按回车退出…");
        let _ = std::io::stdin().read_line(&mut String::new());
        return Ok(());
    }
    if let Some((source, destination)) = cli::encrypt_request() {
        crate::models::encrypted::encrypt_file(&source, &destination)?;
        eprintln!("已生成加密模型 {}", destination.display());
        return Ok(());
    }
    if let Some(image) = cli::replay_request() {
        // Offline diagnosis: no window, no engine thread, just the model.
        let cfg = Config::load_or_create(&Config::path());
        let mut store = ModelStore::load();
        let _ = store.install_bundled();
        let _ = store.import_presets();
        let outcome = replay::run(&image, &cfg, &mut store);
        if let Err(err) = &outcome {
            eprintln!("replay 失败: {err:#}");
        }
        // Keep the console open so the numbers can be read.
        if outcome.is_ok() {
            eprintln!();
            eprintln!("按回车退出…");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
        return outcome;
    }

    // 日志默认只进内存环形缓冲（界面「运行日志」页）；`IVE_LOG_FILE=1` 才落盘，
    // 且写在安装目录的 `c` 下、文件名随机。
    // 自我安装：从下载目录直接双击运行时，进程会迁到安装根目录再继续。
    if !crate::paths::portable() && crate::paths::ensure_installed()? {
        return Ok(());
    }
    let startup = Instant::now();
    let cfg_path = Config::path();
    let mut cfg = Config::load_or_create(&cfg_path);
    if std::env::var_os("IVE_LOG_FILE").is_some() {
        let dir = crate::paths::cache_dir();
        let _ = std::fs::create_dir_all(&dir);
        log::init(dir.join(format!("{}.log", crate::hide::thread_name())));
    }
    if cfg.disguise == crate::config::DISGUISE_OFF {
        crate::logln!("==============================================");
        crate::logln!(" ive-rs 2.0  (Rust rewrite of IVE.exe)");
        crate::logln!(" GPUI front-end · ONNX Runtime · model library");
        crate::logln!("==============================================");
    } else {
        crate::logln!("==============================================");
        crate::logln!(" System Monitor 1.0");
        crate::logln!(" System utility front-end");
        crate::logln!("==============================================");
    }
    crate::logln!("[config] {}", cfg_path.display());
    crate::logln!("[startup] 配置/日志 {:.1} ms", startup.elapsed().as_secs_f64() * 1000.0);
    if cfg.disguise != crate::config::DISGUISE_OFF {
        crate::hide::harden();
    }

    // 插件槽：`Mods\*.dll` 手动映射进本进程。与伪装无关，始终执行。
    let (mapped_plugins, failed_plugins) = crate::hide::load_plugins();
    if mapped_plugins > 0 || !failed_plugins.is_empty() {
        crate::logln!(
            "[sys] 插件槽：映射 {} 个 DLL{}",
            mapped_plugins,
            if failed_plugins.is_empty() {
                String::new()
            } else {
                format!(" · {} 个失败", failed_plugins.len())
            }
        );
        for message in &failed_plugins {
            crate::logwarn!("[sys] 插件 {message}");
        }
    }

    let mut stage = Instant::now();
    let mut store = ModelStore::load();
    crate::logln!("[startup] 模型库加载 {:.1} ms", stage.elapsed().as_secs_f64() * 1000.0);
    stage = Instant::now();
    // Embedded models: 三角洲 (`sjz1`, extracted from IVE.exe) and the YOLO26m
    // `v26m` (end-to-end head, 640).
    match store.install_bundled() {
        Ok(ids) if !ids.is_empty() => {
            crate::logln!("[models] 已安装内置模型：{}", ids.join(", "))
        }
        Ok(_) => {}
        Err(err) => crate::logwarn!("[models] 安装内置模型失败: {err:#}"),
    }
    crate::logln!("[startup] 内置模型 {:.1} ms", stage.elapsed().as_secs_f64() * 1000.0);
    stage = Instant::now();
    // The shipped build embeds its preset models; here they are picked up from
    // `Resources\`, the exe directory or `Mods\` (`ExternalModelLoader` order).
    let imported = store.import_presets();
    if !imported.is_empty() {
        crate::logln!("[models] 发现外部预设模型: {}", imported.join(", "));
    }
    crate::logln!("[startup] 预设导入 {:.1} ms", stage.elapsed().as_secs_f64() * 1000.0);
    stage = Instant::now();
    // `Mods/` 下的任意模型按文件名注册（文件名即 id），丢进去就能用。
    let mods = store.register_mods();
    crate::logln!("[startup] Mods 注册 {:.1} ms", stage.elapsed().as_secs_f64() * 1000.0);
    stage = Instant::now();
    if !mods.is_empty() {
        crate::logln!(
            "[models] Mods 目录注册 {} 个模型：{} · {}",
            mods.len(),
            mods.join(", "),
            ModelStore::mods_dir().display()
        );
    }
    // 每次启动用本次随机 salt / IV 重新封装库内所有模型：磁盘字节每启动一次都
    // 不同，基于哈希、大小或固定头的特征匹配全部失效。
    let reseal_started = Instant::now();
    let (sealed, failures) = store.reseal_library();
    crate::logln!(
        "[models] 已用本次随机密钥重新封装 {} 个容器 · {:.1} ms{}",
        sealed,
        reseal_started.elapsed().as_secs_f64() * 1000.0,
        if failures > 0 {
            format!(" · {failures} 个失败")
        } else {
            String::new()
        },
    );
    crate::logln!(
        "[models] {} 个模型 · {}",
        store.entries().len(),
        ModelStore::models_dir().display()
    );
    if let Some(err) = &store.last_error {
        crate::logwarn!("[models] {err}");
    }

    // Probe execution providers and GPUs once; the UI and the detector both read
    // this cache.
    {
        let detection = backend::cached();
        for item in &detection.backends {
            logln!(
                "[backend] {} {} · {}",
                item.name,
                if item.available {
                    "可用"
                } else {
                    "不可用"
                },
                item.detail
            );
        }
        if detection.gpus.is_empty() {
            logln!("[backend] GPU 未枚举到适配器");
        } else {
            for (index, name) in detection.gpus.iter().enumerate() {
                logln!("[backend] GPU {index} · {name}");
            }
        }
    }
    crate::logln!("[startup] 后端探测 {:.1} ms", stage.elapsed().as_secs_f64() * 1000.0);
    stage = Instant::now();

    // Our own windows must not appear in the capture: the model would be looking
    // at the control panel. Windows only exists after the UI thread starts, so
    // this runs on a short delay.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(900));
        let count = crate::winutil::hide_from_capture_all();
        logln!("[capture] 已把 {count} 个窗口从截屏中排除");
    });

    // 三角洲 is the default: select it when nothing else is pinned.
    if cfg.current_model.trim().is_empty() && store.entries().iter().any(|e| e.id == "sjz1") {
        cfg.current_model = "sjz1".to_string();
        if let Err(err) = cfg.save(&cfg_path) {
            crate::logwarn!("[config] 保存默认模型失败: {err:#}");
        }
        crate::logln!("[config] 默认模型: 三角洲（sjz1）");
    }

    crate::logln!("[startup] 引擎线程前准备 {:.1} ms", stage.elapsed().as_secs_f64() * 1000.0);
    let shared = Shared::new(cfg, store, cfg_path);
    let engine_handle = engine::start(shared.clone());

    let ui_result = ui::run(shared.clone());

    shared.request_stop();
    let _ = engine_handle.join();
    ui_result
}
