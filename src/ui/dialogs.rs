use super::*;

use crate::models::probe_model;

/// 把本进程主窗口的 HWND 交给 `rfd` 当父窗：对话框才会以本程序为 owner
/// 弹到前面并保持模态。不加父窗时它可能出现在全屏游戏后面，看起来像「没反应」。
pub(super) struct DialogParent(windows::Win32::Foundation::HWND);

impl raw_window_handle::HasWindowHandle for DialogParent {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let mut handle = raw_window_handle::Win32WindowHandle::new(
            std::num::NonZeroIsize::new(self.0 .0 as isize)
                .ok_or(raw_window_handle::HandleError::Unavailable)?,
        );
        handle.hinstance = std::num::NonZeroIsize::new(
            unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None) }
                .map(|module| module.0 as isize)
                .unwrap_or(0),
        );
        Ok(unsafe {
            raw_window_handle::WindowHandle::borrow_raw(
                raw_window_handle::RawWindowHandle::Win32(handle),
            )
        })
    }
}

impl raw_window_handle::HasDisplayHandle for DialogParent {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(unsafe {
            raw_window_handle::DisplayHandle::borrow_raw(
                raw_window_handle::RawDisplayHandle::Windows(
                    raw_window_handle::WindowsDisplayHandle::new(),
                ),
            )
        })
    }
}

pub(super) fn dialog_parent() -> Option<DialogParent> {
    crate::winutil::main_window().map(DialogParent)
}

/// 工作线程上的「添加模型」：探测图 → 复制入库。
/// 任何一步失败都返回 `JobResult::Failed`，不 panic、不阻塞 UI。
pub(super) fn register_model(shared: &Shared, path: &std::path::Path) -> JobResult {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "model".to_string());
    let probe = probe_model(path);
    let detail = format!(
        "{} · {}",
        probe.kind.label(),
        if probe.image_size > 0 {
            format!("{}×{}", probe.image_size, probe.image_size)
        } else {
            "尺寸由模型内定".to_string()
        }
    );

    let outcome = with_store(shared, |store| store.add(path, &stem, "", probe));
    match outcome {
        Some(Ok(id)) => JobResult::Added { id, stem, detail },
        Some(Err(err)) => JobResult::Failed(format!("添加失败：{err}")),
        None => JobResult::Failed("模型库状态异常".to_string()),
    }
}
