//! Muestreo de pantalla vía GDI: reduce todo el escritorio a una miniatura con HALFTONE.
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub use super::{H, W};

pub struct Sampler {
    screen: HDC,
    mem: HDC,
    bmp: HBITMAP,
    pub px: Vec<u8>,
}

unsafe impl Send for Sampler {}

impl Sampler {
    pub fn new() -> Self {
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let mem = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, W, H);
            SelectObject(mem, bmp);
            SetStretchBltMode(mem, HALFTONE);
            SetBrushOrgEx(mem, 0, 0, std::ptr::null_mut());
            Sampler { screen, mem, bmp, px: vec![0; (W * H * 4) as usize] }
        }
    }

    /// Captura y devuelve píxeles BGRA de W×H.
    pub fn grab(&mut self) -> bool {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            let _ = (x, y);
            if StretchBlt(self.mem, 0, 0, W, H, self.screen, 0, 0, sw, sh, SRCCOPY) == 0 {
                return false;
            }
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = W;
            bi.bmiHeader.biHeight = -H;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            GetDIBits(self.mem, self.bmp, 0, H as u32, self.px.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS) != 0
        }
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.bmp);
            DeleteDC(self.mem);
            ReleaseDC(std::ptr::null_mut(), self.screen);
        }
    }
}
