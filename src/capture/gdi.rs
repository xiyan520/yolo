use super::*;

pub(super) struct GdiCapture {
    size: usize,
    /// `Some` = target-style window-client DC; `None` = desktop DC.
    hwnd: Option<HWND>,
    screen_dc: HDC,
    mem_dc: HDC,
    bitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    previous: HGDIOBJ,
    pub(super) bits: *mut u8,
}

impl GdiCapture {
    pub(super) fn new(size: usize, hwnd: Option<HWND>) -> Result<Self> {
        unsafe {
            let screen_dc = GetDC(hwnd);
            if screen_dc.is_invalid() {
                anyhow::bail!("GetDC 失败");
            }
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            if mem_dc.is_invalid() {
                let _ = ReleaseDC(hwnd, screen_dc);
                anyhow::bail!("CreateCompatibleDC 失败");
            }

            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size as i32,
                    biHeight: -(size as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(
                Some(mem_dc),
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                Some(HANDLE::default()),
                0,
            ) {
                Ok(bitmap) => bitmap,
                Err(err) => {
                    let _ = DeleteDC(mem_dc);
                    let _ = ReleaseDC(None, screen_dc);
                    return Err(err).context("CreateDIBSection");
                }
            };
            let previous = SelectObject(mem_dc, bitmap.into());

            Ok(Self {
                size,
                hwnd,
                screen_dc,
                mem_dc,
                bitmap,
                previous,
                bits: bits as *mut u8,
            })
        }
    }

    pub(super) fn grab(&mut self, center_x: i32, center_y: i32) -> Result<&[u8]> {
        let (source_x, source_y, surface_w, surface_h) = match self.hwnd {
            Some(hwnd) => unsafe {
                let mut rect = RECT::default();
                GetClientRect(hwnd, &mut rect).ok().context("GetClientRect")?;
                let mut origin = POINT { x: 0, y: 0 };
                if !ClientToScreen(hwnd, &mut origin).as_bool() {
                    anyhow::bail!("ClientToScreen");
                }
                (
                    center_x - origin.x,
                    center_y - origin.y,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                )
            },
            None => {
                let (width, height) = primary_size();
                (center_x, center_y, width, height)
            }
        };
        let (left, top) = clamp_crop(source_x, source_y, self.size, surface_w, surface_h);
        unsafe {
            BitBlt(
                self.mem_dc,
                0,
                0,
                self.size as i32,
                self.size as i32,
                Some(self.screen_dc),
                left,
                top,
                SRCCOPY,
            )
            .context("BitBlt")?;
            Ok(std::slice::from_raw_parts(
                self.bits,
                self.size * self.size * 4,
            ))
        }
    }
}

impl Drop for GdiCapture {
    fn drop(&mut self) {
        unsafe {
            if !self.previous.is_invalid() {
                SelectObject(self.mem_dc, self.previous);
            }
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(self.bitmap.into());
            }
            if !self.mem_dc.is_invalid() {
                let _ = DeleteDC(self.mem_dc);
            }
            if !self.screen_dc.is_invalid() {
                ReleaseDC(self.hwnd, self.screen_dc);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// DXGI backend
// ---------------------------------------------------------------------------

