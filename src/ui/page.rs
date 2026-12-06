//! Pages and small per-page enums.

use crate::models::ModelEntry;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Models,
    Capture,
    Aim,
    Combat,
    Input,
    Overlay,
    Hotkeys,
    Logs,
}

impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "首页",
            Page::Models => "模型库",
            Page::Capture => "采集推理",
            Page::Aim => "瞄准",
            Page::Combat => "战斗",
            Page::Input => "输入",
            Page::Overlay => "叠加伪装",
            Page::Hotkeys => "热键",
            Page::Logs => "运行日志",
        }
    }

    /// Compact capsule labels (two characters keep the nav inside 640 px).
    pub fn short_label(self) -> &'static str {
        match self {
            Page::Home => "首页",
            Page::Models => "模型",
            Page::Capture => "采集",
            Page::Aim => "瞄准",
            Page::Combat => "战斗",
            Page::Input => "输入",
            Page::Overlay => "叠加",
            Page::Hotkeys => "热键",
            Page::Logs => "日志",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Page::Home => "当前模型、推理管线、键位与战斗状态的总览",
            Page::Models => "以列表视图管理 ONNX 模型文件、查看图结构与配置输出格式",
            Page::Capture => "配置抓屏管线、执行后端、FOV 换算与识别类别",
            Page::Aim => "搜索范围、部位与跟踪动力学、吸附强度和人味参数",
            Page::Combat => "自动扳机、后坐力压枪与目标预测",
            Page::Input => "移动后端、Win32 输出与 KMBox / MAKCU 连接参数",
            Page::Overlay => "叠加方框样式、颜色、透明度与窗口伪装",
            Page::Hotkeys => "绑定全局快捷键、瞄准热键与部位微调按键",
            Page::Logs => "查看与筛选引擎运行记录、导出诊断日志",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|page| *page == self).unwrap_or(0)
    }

    pub const ALL: [Page; 9] = [
        Page::Home,
        Page::Models,
        Page::Capture,
        Page::Aim,
        Page::Combat,
        Page::Input,
        Page::Overlay,
        Page::Hotkeys,
        Page::Logs,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Info,
    Warn,
}

#[derive(Clone, Copy)]
pub enum ClassBatch {
    All,
    None,
    Enemy,
}

/// Job outcomes produced off the UI thread and drained by the poll loop.
pub enum JobResult {
    ModelSaved {
        entry: ModelEntry,
    },
    ModelSaveFailed(String),
    Added {
        id: String,
        stem: String,
        detail: String,
    },
    Imported {
        dir: std::path::PathBuf,
        added: Vec<String>,
        failed: Vec<String>,
    },
    LogExported {
        bytes: usize,
        target: std::path::PathBuf,
    },
    LogExportFailed(String),
    Failed(String),
    Cancelled,
}
