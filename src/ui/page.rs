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
            Page::Input => "输入与热键",
            Page::Overlay => "叠加伪装",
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
            Page::Logs => "日志",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Page::Home => "运行状态、实时遥测与快捷控制",
            Page::Models => "简洁管理本地模型、备注与专属参数",
            Page::Capture => "配置抓屏管线、执行后端、FOV 换算与识别类别",
            Page::Aim => "搜索范围、部位与跟踪动力学、吸附强度和人味参数",
            Page::Combat => "自动扳机、后坐力压枪与目标预测",
            Page::Input => "移动后端、KMBox / MAKCU 参数与全部热键绑定",
            Page::Overlay => "叠加方框样式、颜色、透明度与窗口伪装",
            Page::Logs => "查看与筛选引擎运行记录、导出诊断日志",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|page| *page == self).unwrap_or(0)
    }

    pub const ALL: [Page; 8] = [
        Page::Home,
        Page::Models,
        Page::Capture,
        Page::Aim,
        Page::Combat,
        Page::Input,
        Page::Overlay,
        Page::Logs,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Info,
    Warn,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ModelFilter {
    #[default]
    All,
    Configured,
    Builtin,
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
    /// A background model probe updated `ModelStore`; no user-visible note.
    ProbeUpdated,
    Cancelled,
}
