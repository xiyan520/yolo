//! Layered overlay window.
//!
//! The original program used a WPF window with a `Canvas` full of `Rectangle`
//! elements. The rewrite keeps the same visual semantics (box outline with
//! configurable colour/width/dash/opacity plus an optional distance readout) but
//! rasterises everything into a 32bpp bitmap and pushes it with
//! `UpdateLayeredWindow`, which avoids a whole UI framework.
//!
//! The window is `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` and is
//! excluded from capture (`WDA_EXCLUDEFROMCAPTURE`) so the detection loop can
//! never feed on its own drawing.

use anyhow::{Context, Result};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, PeekMessageW, RegisterClassW,
    SetWindowDisplayAffinity, SetWindowPos, ShowWindow, TranslateMessage, UpdateLayeredWindow,
    HWND_TOPMOST, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WDA_EXCLUDEFROMCAPTURE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

pub struct OverlayStyle {
    pub target_color: u32,
    pub normal_color: u32,
    pub thickness: i32,
    /// 0 = solid, 1 = 5/5 dash, 2 = 2/2 dash.
    pub dash: i32,
    pub opacity: f32,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self {
            target_color: 0xFF0000,
            normal_color: 0x00FF00,
            thickness: 2,
            dash: 0,
            opacity: 1.0,
        }
    }
}

pub struct OverlayBox {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub is_target: bool,
    pub distance: f64,
    pub show_distance: bool,
}

pub struct Overlay {
    hwnd: HWND,
    mem_dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
    width: i32,
    height: i32,
}

impl Overlay {
    pub fn new(width: i32, height: i32, disguise: i32) -> Result<Self> {
        let width = width.max(64);
        let height = height.max(64);

        unsafe {
            let instance = GetModuleHandleW(None).context("GetModuleHandleW")?;
            // The original tried to rename the class through a non-existent
            // `user32!SetClassName`; registering the disguised name directly
            // achieves the same intent.
            let class = crate::disguise::overlay_class(disguise);
            let class_wide: Vec<u16> = class.encode_utf16().chain(std::iter::once(0)).collect();
            let class_name = PCWSTR(class_wide.as_ptr());

            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: HINSTANCE(instance.0),
                lpszClassName: class_name,
                ..Default::default()
            };
            // A duplicate registration just means another instance is alive.
            RegisterClassW(&wc);

            let ex_style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_TOPMOST;

            let hwnd = CreateWindowExW(
                ex_style,
                class_name,
                w!(""),
                WS_POPUP,
                0,
                0,
                width,
                height,
                None,
                None,
                Some(HINSTANCE(instance.0)),
                None,
            )
            .context("CreateWindowExW(overlay)")?;

            let screen_dc = windows::Win32::Graphics::Gdi::GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));

            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB.0;

            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(mem_dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .context("CreateDIBSection(overlay)")?;
            let previous = SelectObject(mem_dc, HGDIOBJ(bitmap.0));

            crate::winutil::OVERLAY_HWND
                .store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
            // `OverlayWindow.qFtQTsWHsjquNOhztUQTCXOzrOun`: random helper title.
            crate::disguise::apply_overlay_title(hwnd, disguise);
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

            Ok(Self {
                hwnd,
                mem_dc,
                bitmap,
                previous,
                pixels: bits.cast(),
                width,
                height,
            })
        }
    }

    /// Moves the overlay over the capture rectangle (screen coordinates).
    pub fn set_rect(&self, x: i32, y: i32, width: i32, height: i32) {
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    /// Clears the window (no boxes) without tearing it down.
    pub fn clear(&mut self) {
        self.begin_frame();
        self.push();
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            if !self.previous.is_invalid() {
                SelectObject(self.mem_dc, self.previous);
            }
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.mem_dc);
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(self.hwnd);
        }
    }
}
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

mod render;
mod window;

pub use window::{parse_color, pump};
