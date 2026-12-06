use super::*;
use super::gdi::GdiCapture;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

pub(super) struct DxgiCapture {
    pub(super) width: i32,
    pub(super) height: i32,
    origin: (i32, i32),
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    duplication: Option<IDXGIOutputDuplication>,
    /// Staging texture sized to the *crop*, not to the desktop: the GPU does the
    /// crop in `CopySubresourceRegion`, so only `size x size` ever crosses PCIe.
    staging: Option<ID3D11Texture2D>,
    staging_size: usize,
    cropped: Vec<u8>,
    /// Consecutive failures. Desktop duplication dies for good while a game owns
    /// the display in exclusive fullscreen, so after a few tries this falls back
    /// to GDI instead of rebuilding a D3D device every frame.
    failures: u32,
    gdi: Option<GdiCapture>,
    frame_acquired: bool,
    skip_first: bool,
    next_rebuild: Option<Instant>,
    last_crop: Option<(i32, i32, usize)>,
    qpc_frequency: i64,
}

impl DxgiCapture {
    pub(super) fn new() -> Result<Self> {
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
            .context("D3D11CreateDevice")?;
            let device = device.context("没有 D3D11 设备")?;
            let context = context.context("没有 D3D11 上下文")?;

            let dxgi_device: IDXGIDevice = device.cast().context("IDXGIDevice")?;
            let adapter = dxgi_device.GetAdapter().context("GetAdapter")?;
            let output = adapter.EnumOutputs(0).context("EnumOutputs(0)")?;
            let output1: IDXGIOutput1 = output.cast().context("IDXGIOutput1")?;
            let duplication = output1
                .DuplicateOutput(&device)
                .context("DuplicateOutput")?;

            let desc = output1.GetDesc().context("GetDesc")?;
            if !matches!(desc.Rotation, DXGI_MODE_ROTATION_IDENTITY | DXGI_MODE_ROTATION_UNSPECIFIED) {
                anyhow::bail!("旋转显示器改用 GDI 截图");
            }
            let width = (desc.DesktopCoordinates.right - desc.DesktopCoordinates.left).abs();
            let height = (desc.DesktopCoordinates.bottom - desc.DesktopCoordinates.top).abs();
            if width <= 0 || height <= 0 {
                anyhow::bail!("DXGI 输出没有有效区域");
            }

            let mut qpc_frequency = 0;
            let _ = QueryPerformanceFrequency(&mut qpc_frequency);
            Ok(Self {
                width,
                height,
                origin: (desc.DesktopCoordinates.left, desc.DesktopCoordinates.top),
                device,
                context,
                duplication: Some(duplication),
                staging: None,
                staging_size: 0,
                cropped: Vec::new(),
                failures: 0,
                gdi: None,
                frame_acquired: false,
                skip_first: true,
                next_rebuild: None,
                last_crop: None,
                qpc_frequency,
            })
        }
    }

    /// Recreates the duplication chain in place (resolution change, monitor
    /// switch, UAC prompt, alt-tab out of exclusive fullscreen).
    fn rebuild(&mut self) -> Result<()> {
        self.duplication = None;
        let next_rebuild = self.next_rebuild;
        let mut fresh = Self::new()?;
        fresh.cropped = std::mem::take(&mut self.cropped);
        fresh.gdi = self.gdi.take();
        fresh.next_rebuild = next_rebuild;
        *self = fresh;
        Ok(())
    }

    /// 目标 `_nextRebuildTicks`：重建最多 4 秒一次，避免独占全屏下反复重建。
    fn rebuild_allowed(&mut self) -> bool {
        let now = Instant::now();
        if self.next_rebuild.is_some_and(|at| now < at) { return false; }
        self.next_rebuild = Some(now + std::time::Duration::from_secs(4));
        true
    }

    fn release_frame(&mut self) -> windows::core::Result<()> {
        if std::mem::take(&mut self.frame_acquired) {
            if let Some(duplication) = &self.duplication {
                return unsafe { duplication.ReleaseFrame() };
            }
        }
        Ok(())
    }

    fn ensure_staging(&mut self, size: usize) -> Result<()> {
        if self.staging.is_some() && self.staging_size == size {
            return Ok(());
        }
        self.staging = None;
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size as u32,
            Height: size as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut texture: Option<ID3D11Texture2D> = None;
        unsafe {
            self.device
                .CreateTexture2D(&desc, None, Some(&mut texture))
                .context("CreateTexture2D(staging)")?;
        }
        self.staging = texture;
        self.staging_size = size;
        Ok(())
    }

    /// Pulls one desktop frame into `self.cropped`. Returns `None` when the
    /// desktop has not presented anything new (the previous crop still stands).
    fn refresh(&mut self, left: i32, top: i32, size: usize) -> Result<Option<FrameTime>> {
        if self.duplication.is_none() {
            if self.rebuild_allowed() {
                self.rebuild().context("重建 DXGI 桌面复制")?;
            }
            return Ok(None);
        }
        self.ensure_staging(size)?;

        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        // 1ms: the desktop only presents when it changes, and a static screen must
        // not burn a full 16ms timeout per frame.
        let released = self.release_frame();
        let duplication = self.duplication.as_ref().context("DXGI duplication")?;
        let acquired = released.and_then(|()| unsafe {
            duplication.AcquireNextFrame(1, &mut info, &mut resource)
        });
        match acquired {
            Ok(()) => self.frame_acquired = true,
            Err(err) if err.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
            Err(err) if recoverable(err.code()) => {
                self.failures += 1;
                if self.failures >= 8 && self.rebuild_allowed() {
                    self.rebuild().context("重建 DXGI 桌面复制")?;
                }
                if self.failures == 10 {
                    logwarn!("[capture] DXGI 连续失败（{err:#}），改用 GDI");
                }
                return Ok(None);
            }
            Err(err) => anyhow::bail!("AcquireNextFrame 失败: {err}"),
        }
        if std::mem::take(&mut self.skip_first) {
            // 目标 `_skipFirstFrame`：重建后的第一帧可能是黑帧，丢弃。
            let _ = self.release_frame();
            return Ok(None);
        }

        if info.LastPresentTime == 0 && self.last_crop == Some((left, top, size)) {
            return Ok(None);
        }
        self.last_crop = None;
        let resource = resource.context("DXGI acquired frame without desktop resource")?;
        let staging = self.staging.as_ref().context("staging 纹理")?;
        let texture: ID3D11Texture2D = resource.cast().context("桌面资源转纹理")?;
        let dst: ID3D11Resource = staging.cast()?;
        let src: ID3D11Resource = texture.cast()?;
        unsafe {
            let region = D3D11_BOX {
                left: left as u32,
                top: top as u32,
                front: 0,
                right: left as u32 + size as u32,
                bottom: top as u32 + size as u32,
                back: 1,
            };
            self.context
                .CopySubresourceRegion(&dst, 0, 0, 0, 0, &src, 0, Some(&region));
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&dst, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .context("Map staging")?;
            let pitch = mapped.RowPitch as usize;
            let ptr = mapped.pData as *const u8;
            let row = size * 4;
            if pitch == row {
                std::ptr::copy_nonoverlapping(ptr, self.cropped.as_mut_ptr(), row * size);
            } else {
                for (y, destination) in self.cropped.chunks_exact_mut(row).enumerate() {
                    std::ptr::copy_nonoverlapping(ptr.add(y * pitch), destination.as_mut_ptr(), row);
                }
            }
            self.context.Unmap(&dst, 0);
        }
        self.failures = 0;
        self.last_crop = Some((left, top, size));
        Ok(Some(self.frame_time(info.LastPresentTime)))
    }

    fn frame_time(&self, presented_at: i64) -> FrameTime {
        let mut now = 0;
        if presented_at > 0 && self.qpc_frequency > 0
            && unsafe { QueryPerformanceCounter(&mut now) }.is_ok()
            && now >= presented_at
        {
            let age = std::time::Duration::from_secs_f64(
                (now - presented_at) as f64 / self.qpc_frequency as f64,
            );
            if let Some(at) = Instant::now().checked_sub(age) {
                return FrameTime { at };
            }
        }
        FrameTime::received()
    }

    pub(super) fn grab(&mut self, center_x: i32, center_y: i32, size: usize) -> Result<(&[u8], Option<FrameTime>)> {
        let (left, top) = clamp_crop(
            center_x - self.origin.0,
            center_y - self.origin.1,
            size,
            self.width,
            self.height,
        );
        let fits_output = self.width >= size as i32 && self.height >= size as i32;
        if fits_output && self.failures < 10 {
            let need = size * size * 4;
            if self.cropped.len() != need {
                self.cropped.resize(need, 0);
            }
            match self.refresh(left, top, size) {
                Ok(frame_time) => return Ok((&self.cropped, frame_time)),
                Err(err) => {
                    self.failures += 1;
                    if self.failures >= 10 {
                        logwarn!("[capture] DXGI 连续失败（{err:#}），改用 GDI");
                    } else {
                        return Err(err);
                    }
                }
            }
        }

        let _ = self.release_frame();
        self.last_crop = None;
        if self.gdi.is_none() {
            self.gdi = Some(GdiCapture::new(size, None)?);
        }
        let frame = self.gdi.as_mut().context("GDI fallback")?.grab(center_x, center_y)?;
        Ok((frame, Some(FrameTime::received())))
    }
}

/// `DxgiCapture.IsRecoverable`: these go through the 8-strike rebuild path.
fn recoverable(code: windows::core::HRESULT) -> bool {
    [DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_ACCESS_DENIED, DXGI_ERROR_INVALID_CALL].contains(&code)
}

impl Drop for DxgiCapture {
    fn drop(&mut self) {
        let _ = self.release_frame();
    }
}
