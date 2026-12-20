use image::RgbaImage;

use crate::error::AutomationResult;
use crate::model::{Rect, Size};
use crate::window;

#[cfg(windows)]
pub use windows::WindowCaptureClient;

#[cfg(not(windows))]
#[derive(Debug, Default)]
pub struct WindowCaptureClient;

impl WindowCaptureClient {
    #[cfg(not(windows))]
    pub fn new(_hwnd: usize) -> Self {
        Self
    }

    pub fn capture_client(&mut self, size: Size) -> AutomationResult<RgbaImage> {
        self.capture_rect(Rect {
            x: 0,
            y: 0,
            width: size.width,
            height: size.height,
        })
    }

    pub fn capture_rect(&mut self, rect: Rect) -> AutomationResult<RgbaImage> {
        let rgba = self
            .capture_bgra(rect)?
            .iter()
            .map(|&[b, g, r, _]| [r, g, b, 255])
            .collect::<Vec<_>>();
        Ok(RgbaImage::from_raw(rect.width, rect.height, rgba.into_flattened()).unwrap())
    }

    #[cfg(not(windows))]
    pub(crate) fn capture_bgra(&mut self, _rect: Rect) -> AutomationResult<&[[u8; 4]]> {
        let _ = self;
        window::require_windows()?;
        unreachable!()
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::error::AutomationError;
    use crate::model::Point;

    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC,
        SRCCOPY, SelectObject,
    };

    #[derive(Debug)]
    pub struct WindowCaptureClient {
        hwnd: usize,
        buffer: Option<CaptureBuffer>,
    }

    impl WindowCaptureClient {
        pub fn new(hwnd: usize) -> Self {
            Self { hwnd, buffer: None }
        }

        pub(crate) fn capture_bgra(&mut self, rect: Rect) -> AutomationResult<&[[u8; 4]]> {
            let origin = window::client_to_screen(
                self.hwnd,
                Point {
                    x: rect.x,
                    y: rect.y,
                },
            )?;
            let screen = unsafe { GetDC(null_mut()) };
            if screen.is_null() {
                return Err(AutomationError::message("GetDC failed"));
            }
            let result = self.capture(screen, origin, rect.size());
            unsafe { ReleaseDC(null_mut(), screen) };
            result
        }

        fn capture(
            &mut self,
            screen: HDC,
            origin: Point,
            size: Size,
        ) -> AutomationResult<&[[u8; 4]]> {
            if self.buffer.as_ref().is_none_or(|buf| buf.size != size) {
                self.buffer = Some(CaptureBuffer::new(screen, size)?);
            }
            self.buffer.as_mut().unwrap().read(screen, origin)
        }
    }

    #[derive(Debug)]
    struct CaptureBuffer {
        size: Size,
        dc: HDC,
        bitmap: HBITMAP,
        previous: HGDIOBJ,
        pixels: *const [u8; 4],
    }

    impl CaptureBuffer {
        fn new(screen: HDC, size: Size) -> AutomationResult<Self> {
            let Some(bytes) = size
                .width
                .checked_mul(size.height)
                .and_then(|pixels| pixels.checked_mul(4))
                .filter(|&n| n > 0 && isize::try_from(n).is_ok())
            else {
                return Err(AutomationError::message("invalid capture size"));
            };
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size.width as i32,
                    biHeight: -(size.height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: bytes,
                    ..Default::default()
                },
                ..Default::default()
            };
            unsafe {
                let dc = CreateCompatibleDC(screen);
                if dc.is_null() {
                    return Err(AutomationError::message("CreateCompatibleDC failed"));
                }
                let mut pixels = null_mut();
                let bitmap =
                    CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
                if bitmap.is_null() {
                    DeleteDC(dc);
                    return Err(AutomationError::message("CreateDIBSection failed"));
                }
                let previous = SelectObject(dc, bitmap);
                if previous.is_null() {
                    DeleteObject(bitmap);
                    DeleteDC(dc);
                    return Err(AutomationError::message("SelectObject failed"));
                }
                Ok(Self {
                    size,
                    dc,
                    bitmap,
                    previous,
                    pixels: pixels.cast(),
                })
            }
        }

        fn read(&mut self, screen: HDC, origin: Point) -> AutomationResult<&[[u8; 4]]> {
            let Size { width, height } = self.size;
            unsafe {
                if BitBlt(
                    self.dc,
                    0,
                    0,
                    width as i32,
                    height as i32,
                    screen,
                    origin.x,
                    origin.y,
                    SRCCOPY,
                ) == 0
                {
                    return Err(AutomationError::message("BitBlt failed"));
                }
                if GdiFlush() == 0 {
                    return Err(AutomationError::message("GdiFlush failed"));
                }
                // The top-down 32-bit DIB has no row padding. Flushing completes GDI
                // writes. The exclusive borrow prevents recapture or dropping the DIB
                // until the caller has finished reading its pixels.
                Ok(std::slice::from_raw_parts(
                    self.pixels,
                    (width * height) as usize,
                ))
            }
        }
    }

    impl Drop for CaptureBuffer {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.dc, self.previous);
                DeleteObject(self.bitmap);
                DeleteDC(self.dc);
            }
        }
    }
}
