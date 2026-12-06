//! Screen capture with three interchangeable backends.
//!
//! * **GDI**: `BitBlt` the centre square straight out of the desktop
//!   DC (or the configured window's client DC). One copy, no full-screen
//!   buffer, and `CAPTUREBLT` is deliberately left off so our own overlay never
//!   comes back through the pipeline.
//! * **DXGI** (default): Desktop Duplication (`IDXGIOutputDuplication`) — the only path the
//!   original `IVE.exe` used (`DXGIScreenCapture`). Only the requested region
//!   is copied into the CPU-readable staging texture.
//! * **WGC**: `Windows.Graphics.Capture` frame pool for the configured game
//!   window, matching the Edge client's default backend. Falls back to DXGI
//!   when no window is found or WGC cannot start.
//!
//! `Capture::new` falls back to GDI when DXGI cannot initialise (no D3D11 device,
//! headless session, WDDM below 1.2), so switching the backend can never leave
//! the engine blind.

use std::time::Instant;

use anyhow::{Context, Result};
use windows::core::{Interface, BOOL};
use windows::Win32::Foundation::{HANDLE, HMODULE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Resource, ID3D11Texture2D,
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_FLAG, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource,
    DXGI_ERROR_ACCESS_DENIED, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_INVALID_CALL, DXGI_ERROR_WAIT_TIMEOUT,
    DXGI_OUTDUPL_FRAME_INFO,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, HGDIOBJ,
    SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetSystemMetrics, GetWindowTextW, IsWindowVisible, SM_CXSCREEN,
    SM_CYSCREEN,
};

use crate::logwarn;

pub struct Capture {
    size: usize,
    backend: Backend,
    /// Reused by `prepare_reload` when a GDI window backend has to be rebuilt.
    window_title: String,
    /// `IVE_FAKE_CAPTURE=<image>`: feeds a fixed picture instead of the screen, so
    /// the whole capture → scale → infer pipeline can be exercised on a screenshot
    /// without a game running.
    fixed: Option<Vec<u8>>,
}

#[derive(Clone, Copy)]
pub(crate) struct FrameTime {
    pub(crate) at: Instant,
}

impl FrameTime {
    fn received() -> Self {
        Self { at: Instant::now() }
    }
}

fn load_fixed(size: usize) -> Option<Vec<u8>> {
    let path = std::env::var("IVE_FAKE_CAPTURE").ok()?;
    let image = image::open(&path).ok()?.to_rgba8();
    let (w, h) = (image.width(), image.height());
    let side = w.min(h);
    let left = (w - side) / 2;
    let top = (h - side) / 2;
    let square = image::imageops::crop_imm(&image, left, top, side, side).to_image();
    let resized = image::imageops::resize(
        &square,
        size as u32,
        size as u32,
        image::imageops::FilterType::Triangle,
    );
    let mut out = vec![0u8; size * size * 4];
    for (index, pixel) in resized.pixels().enumerate() {
        let [r, g, b, a] = pixel.0;
        let o = index * 4;
        out[o] = b;
        out[o + 1] = g;
        out[o + 2] = r;
        out[o + 3] = a;
    }
    crate::logln!("[capture] 固定输入 {path} → {size}x{size}");
    Some(out)
}

enum Backend {
    Gdi(GdiCapture),
    Dxgi(DxgiCapture),
    Wgc(WgcCapture),
}

impl Capture {
    pub fn new(size: usize, method: i32, window_title: &str) -> Result<Self> {
        let window_title = window_title.trim().to_string();
        if let Some(fixed) = load_fixed(size) {
            // No GDI/DXGI surface at all: nothing else can interfere.
            let mut gdi = GdiCapture::new(1, None)?;
            gdi.bits = std::ptr::null_mut();
            return Ok(Self {
                size,
                backend: Backend::Gdi(gdi),
                window_title,
                fixed: Some(fixed),
            });
        }
        if method == 2 {
            let hwnd = (!window_title.is_empty())
                .then(|| find_window(&window_title))
                .flatten();
            match WgcCapture::new(hwnd, size) {
                Ok(wgc) => {
                    let target = if hwnd.is_some() {
                        format!("窗口 · {window_title}")
                    } else {
                        "主显示器".to_string()
                    };
                    crate::logln!("[capture] WGC {target} {size}x{size}");
                    return Ok(Self {
                        size,
                        backend: Backend::Wgc(wgc),
                        window_title,
                        fixed: None,
                    });
                }
                Err(err) => logwarn!("[capture] WGC 不可用，回退 DXGI：{err:#}"),
            }
        }
        if method == 1 || method == 2 {
            match DxgiCapture::new() {
                Ok(dxgi) => {
                    crate::logln!("[capture] DXGI 桌面复制 {}x{}", dxgi.width, dxgi.height);
                    return Ok(Self {
                        size,
                        backend: Backend::Dxgi(dxgi),
                        window_title,
                        fixed: None,
                    });
                }
                Err(err) => logwarn!("[capture] DXGI 不可用，回退 GDI：{err:#}"),
            }
        }
        let hwnd = (!window_title.is_empty())
            .then(|| find_window(&window_title))
            .flatten();
        let gdi = GdiCapture::new(size, hwnd)?;
        match hwnd {
            Some(_) => crate::logln!("[capture] GDI 窗口客户区截取 {size}x{size} · {window_title}"),
            None => crate::logln!("[capture] GDI 中心截取 {size}x{size}"),
        }
        Ok(Self {
            size,
            backend: Backend::Gdi(gdi),
            window_title,
            fixed: None,
        })
    }

    pub(crate) fn prepare_reload(&self, size: usize, method: i32) -> Result<Option<Self>> {
        let reuse = if self.fixed.is_some() {
            self.size == size
        } else {
            match &self.backend {
                // DXGI supports resizing the crop without opening a second
                // duplication interface for the same display.
                Backend::Dxgi(_) => method == 1 || method == 2,
                Backend::Gdi(_) => method == 0 && self.size == size,
                // WGC captures a fixed item; rebuild on any session change.
                Backend::Wgc(_) => false,
            }
        };
        if reuse {
            Ok(None)
        } else {
            Self::new(size, method, &self.window_title).map(Some)
        }
    }

    pub(crate) fn commit_reload(&mut self, replacement: Option<Self>, size: usize) {
        if let Some(replacement) = replacement {
            *self = replacement;
        }
        self.size = size;
    }

    /// A missing timestamp means the desktop did not provide a fresh image.
    pub(crate) fn grab(&mut self, center_x: i32, center_y: i32) -> Result<(&[u8], Option<FrameTime>)> {
        if let Some(frame) = &self.fixed {
            return Ok((frame, Some(FrameTime::received())));
        }
        // WGC 连续 5 帧空白后，下一次 grab 前换成目标使用的 DXGI 后端。
        let mut fallback = false;
        if let Backend::Wgc(wgc) = &mut self.backend {
            fallback = wgc.take_fallback();
        }
        if fallback {
            self.backend = fallback_backend(self.size)?;
        }
        let size = self.size;
        match &mut self.backend {
            Backend::Gdi(gdi) => Ok((gdi.grab(center_x, center_y)?, Some(FrameTime::received()))),
            Backend::Dxgi(dxgi) => dxgi.grab(center_x, center_y, size),
            Backend::Wgc(wgc) => {
                let (frame, fresh, blank) = wgc.grab()?;
                Ok((frame, (fresh && !blank).then(FrameTime::received)))
            }
        }
    }

}

/// 目标在第 5 帧空白后丢弃 WGC、按模式 4 重建 DXGI；DXGI 失败再退 GDI。
fn fallback_backend(size: usize) -> Result<Backend> {
    match DxgiCapture::new() {
        Ok(dxgi) => {
            crate::logln!("[capture] WGC 连续空白帧，回退 DXGI {}x{}", dxgi.width, dxgi.height);
            Ok(Backend::Dxgi(dxgi))
        }
        Err(err) => {
            logwarn!("[capture] WGC 连续空白帧且 DXGI 不可用，回退 GDI：{err:#}");
            GdiCapture::new(size, None).map(Backend::Gdi)
        }
    }
}

pub fn primary_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

pub fn client_center(hwnd: HWND) -> Option<(i32, i32)> {
    unsafe {
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect).ok()?;
        let mut point = POINT {
            x: (rect.right - rect.left) / 2,
            y: (rect.bottom - rect.top) / 2,
        };
        if !ClientToScreen(hwnd, &mut point).as_bool() {
            return None;
        }
        Some((point.x, point.y))
    }
}

struct Collect {
    needle: String,
    found: Option<HWND>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let collect = &mut *(lparam.0 as *mut Collect);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut buffer = [0u16; 512];
    let len = GetWindowTextW(hwnd, &mut buffer);
    if len > 0 {
        let title = String::from_utf16_lossy(&buffer[..len as usize]);
        if title.contains(&collect.needle) {
            collect.found = Some(hwnd);
            return BOOL(0);
        }
    }
    BOOL(1)
}

pub fn find_window(needle: &str) -> Option<HWND> {
    let mut collect = Collect {
        needle: needle.to_string(),
        found: None,
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM(&mut collect as *mut Collect as isize),
        );
    }
    collect.found
}

mod crop;
mod dxgi;
mod gdi;
mod wgc;

use crop::clamp_crop;
use dxgi::DxgiCapture;
use gdi::GdiCapture;
use wgc::WgcCapture;
