use super::*;

use std::sync::{Arc, Mutex};

use windows::core::{IInspectable, Interface};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem,
    GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Graphics::Gdi::{
    HMONITOR, MonitorFromWindow, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

/// `Windows.Graphics.Capture` window capture (target capture mode 6).
///
/// A `None` window captures the monitor nearest the desktop (primary), matching
/// the target's `CreateForMonitor` fallback.
pub(super) struct WgcCapture {
    size: usize,
    _item: GraphicsCaptureItem,
    _pool: Direct3D11CaptureFramePool,
    _session: GraphicsCaptureSession,
    latest: Arc<Mutex<Option<Direct3D11CaptureFrame>>>,
    _token: i64,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    staging: Option<ID3D11Texture2D>,
    last: Vec<u8>,
    last_at: Option<Instant>,
    blank_streak: u8,
    fallback: bool,
}

impl WgcCapture {
    pub(super) fn new(hwnd: Option<HWND>, size: usize) -> Result<Self> {
        unsafe {
            let mut device: Option<ID3D11Device> = None;
            let mut context: Option<ID3D11DeviceContext> = None;
            let mut level = D3D_FEATURE_LEVEL_11_0;
            D3D11CreateDevice(
                Option::<&IDXGIAdapter>::None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut level),
                Some(&mut context),
            )
            .context("WGC D3D11CreateDevice")?;
            let device = device.context("WGC 没有 D3D11 设备")?;
            let context = context.context("WGC 没有 D3D11 上下文")?;
            let dxgi: IDXGIDevice = device.cast().context("WGC IDXGIDevice")?;
            let inspectable = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)
                .context("WGC CreateDirect3D11DeviceFromDXGIDevice")?;
            let winrt: IDirect3DDevice = inspectable.cast().context("WGC IDirect3DDevice")?;

            let interop: IGraphicsCaptureItemInterop =
                windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
                    .context("WGC IGraphicsCaptureItemInterop")?;
            let item: GraphicsCaptureItem = match hwnd {
                Some(hwnd) => interop
                    .CreateForWindow(hwnd)
                    .context("WGC CreateForWindow")?,
                None => {
                    let monitor: HMONITOR =
                        MonitorFromWindow(GetDesktopWindow(), MONITOR_DEFAULTTOPRIMARY);
                    interop
                        .CreateForMonitor(monitor)
                        .context("WGC CreateForMonitor")?
                }
            };
            let content: SizeInt32 = item.Size().context("WGC item.Size")?;
            if content.Width < size as i32 || content.Height < size as i32 {
                anyhow::bail!("WGC 窗口 {}x{} 小于截图 {}", content.Width, content.Height, size);
            }
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &winrt,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                content,
            )
            .context("WGC CreateFreeThreaded")?;
            let session = pool.CreateCaptureSession(&item).context("WGC CreateCaptureSession")?;
            let _ = session.SetIsCursorCaptureEnabled(false);
            // Target parity: without a removable capture border the client
            // abandons WGC and re-initialises as DXGI.
            if session.SetIsBorderRequired(false).is_err() {
                anyhow::bail!("WGC 无法关闭捕获边框");
            }

            let latest = Arc::new(Mutex::new(None::<Direct3D11CaptureFrame>));
            let sink = latest.clone();
            let handler = TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(
                move |pool, _| {
                    if let Ok(pool) = pool.ok() {
                        if let Ok(frame) = pool.TryGetNextFrame() {
                            if let Ok(mut slot) = sink.lock() {
                                *slot = Some(frame);
                            }
                        }
                    }
                    Ok(())
                },
            );
            let token = pool.FrameArrived(&handler).context("WGC FrameArrived")?;
            session.StartCapture().context("WGC StartCapture")?;

            Ok(Self {
                size,
                _item: item,
                _pool: pool,
                _session: session,
                latest,
                _token: token,
                device,
                context,
                staging: None,
                last: Vec::new(),
                last_at: None,
                blank_streak: 0,
                fallback: false,
            })
        }
    }

    /// Returns `(pixels, fresh, blank)`. `fresh == false` means the 700 ms
    /// cached crop was reused; `blank == true` means the frame was black by the
    /// target's luma rule (`mean < 3 && variance < 4`).
    pub(super) fn grab(&mut self) -> Result<(&[u8], bool, bool)> {
        // ive-rs' detector and downscaler consume BGRA, unlike the target's
        // BGR24 path, so keep the fourth byte.
        let need = self.size * self.size * 4;
        let frame = self.latest.lock().ok().and_then(|mut slot| slot.take());
        let Some(frame) = frame else {
            let fresh = self.last_at.is_some_and(|at| {
                at.elapsed() < std::time::Duration::from_millis(700)
            });
            if self.last.len() == need && fresh {
                return Ok((&self.last, false, false));
            }
            anyhow::bail!("WGC 还没有新帧");
        };
        let surface = frame.Surface().context("WGC frame.Surface")?;
        let access: IDirect3DDxgiInterfaceAccess =
            surface.cast().context("WGC IDirect3DDxgiInterfaceAccess")?;
        let texture: ID3D11Texture2D =
            unsafe { access.GetInterface().context("WGC GetInterface<ID3D11Texture2D>")? };
        let content = frame.ContentSize().context("WGC frame.ContentSize")?;
        let width = content.Width.max(0) as usize;
        let height = content.Height.max(0) as usize;
        if width < self.size || height < self.size {
            let _ = frame.Close();
            anyhow::bail!("WGC 内容 {}x{} 小于截图 {}", width, height, self.size);
        }
        let left = (width - self.size) / 2;
        let top = (height - self.size) / 2;
        self.ensure_staging()?;
        let staging = self.staging.as_ref().context("WGC staging")?;
        let dst: ID3D11Resource = staging.cast()?;
        let src: ID3D11Resource = texture.cast()?;
        let blank;
        unsafe {
            let region = D3D11_BOX {
                left: left as u32,
                top: top as u32,
                front: 0,
                right: left as u32 + self.size as u32,
                bottom: top as u32 + self.size as u32,
                back: 1,
            };
            self.context
                .CopySubresourceRegion(&dst, 0, 0, 0, 0, &src, 0, Some(&region));
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&dst, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .context("WGC Map staging")?;
            let pitch = mapped.RowPitch as usize;
            let ptr = mapped.pData as *const u8;
            let row = self.size * 4;
            let mut sum = 0u64;
            let mut sum_sq = 0u64;
            for y in 0..self.size {
                let (s, q) = luma_stats(std::slice::from_raw_parts(ptr.add(y * pitch), row));
                sum += s;
                sum_sq += q;
            }
            blank = is_blank(sum, sum_sq, (self.size * self.size) as u64);
            if !blank {
                let out = &mut self.last;
                out.resize(need, 0);
                for y in 0..self.size {
                    let source = std::slice::from_raw_parts(ptr.add(y * pitch), row);
                    out[y * row..(y + 1) * row].copy_from_slice(source);
                }
            }
            self.context.Unmap(&dst, 0);
        }
        let _ = frame.Close();
        if blank {
            // 目标：连续 5 帧空白就放弃 WGC；`Capture` 在下一次 grab 前切换。
            // 空白帧不更新缓存，也不当作新画面交给推理循环。
            self.blank_streak += 1;
            if self.blank_streak >= 5 {
                self.blank_streak = 0;
                self.fallback = true;
            }
        } else {
            self.blank_streak = 0;
            self.last_at = Some(Instant::now());
        }
        Ok((&self.last, !blank, blank))
    }

    pub(super) fn take_fallback(&mut self) -> bool {
        std::mem::take(&mut self.fallback)
    }

    fn ensure_staging(&mut self) -> Result<()> {
        if self.staging.is_some() {
            return Ok(());
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: self.size as u32,
            Height: self.size as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut texture: Option<ID3D11Texture2D> = None;
        unsafe {
            self.device
                .CreateTexture2D(&desc, None, Some(&mut texture))
                .context("WGC CreateTexture2D(staging)")?;
        }
        self.staging = texture;
        Ok(())
    }
}

/// Target luma for BGRA: `(R*77 + G*151 + B*28) >> 8`. Returns (sum, sum²).
fn luma_stats(source: &[u8]) -> (u64, u64) {
    let mut sum = 0u64;
    let mut sum_sq = 0u64;
    for pixel in source.chunks_exact(4) {
        let luma = (pixel[2] as u32 * 77 + pixel[1] as u32 * 151 + pixel[0] as u32 * 28) >> 8;
        sum += luma as u64;
        sum_sq += (luma * luma) as u64;
    }
    (sum, sum_sq)
}

/// `WgcCapture.cs`: blank when mean luma < 3 and variance < 4.
fn is_blank(sum: u64, sum_sq: u64, count: u64) -> bool {
    let count = count as f64;
    let mean = sum as f64 / count;
    mean < 3.0 && sum_sq as f64 / count - mean * mean < 4.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_uses_rec601_weights_on_bgra() {
        assert_eq!(luma_stats(&[0, 0, 0, 0]), (0, 0));
        assert_eq!(luma_stats(&[0, 0, 255, 0]), (76, 76 * 76));
        assert_eq!(luma_stats(&[255, 255, 255, 0]), (255, 255 * 255));
    }

    #[test]
    fn blank_needs_low_mean_and_low_variance() {
        assert!(is_blank(0, 0, 64));
        assert!(!is_blank(192, 576, 64)); // mean 3.0
        assert!(!is_blank(128, 512, 64)); // mean 2, variance 4
        assert!(is_blank(128, 320, 64)); // mean 2, variance 1
    }
}
