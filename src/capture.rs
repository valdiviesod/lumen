//! Muestreo de pantalla vía GDI: reduce todo el escritorio a una miniatura con HALFTONE.
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const W: i32 = 48;
pub const H: i32 = 27;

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

    /// Color dominante de una franja vertical [x0,x1) — pesa más los píxeles saturados.
    pub fn zone(&self, x0: i32, x1: i32) -> [f32; 3] {
        let (mut r, mut g, mut b, mut wsum) = (0f32, 0f32, 0f32, 0f32);
        for y in 0..H {
            for x in x0..x1 {
                let i = ((y * W + x) * 4) as usize;
                let (bb, gg, rr) = (self.px[i] as f32, self.px[i + 1] as f32, self.px[i + 2] as f32);
                let mx = rr.max(gg).max(bb);
                let mn = rr.min(gg).min(bb);
                let w = (mx - mn) + 6.0 + mx * 0.05;
                r += rr * w;
                g += gg * w;
                b += bb * w;
                wsum += w;
            }
        }
        [r / wsum, g / wsum, b / wsum]
    }

    /// Color de la zona de pantalla que corresponde a una tecla (u, v en 0..1).
    pub fn spot(&self, u: f32, v: f32) -> [f32; 3] {
        let cx = (u.clamp(0.0, 1.0) * (W - 1) as f32).round() as i32;
        let cy = (v.clamp(0.0, 1.0) * (H - 1) as f32).round() as i32;
        let (mut r, mut g, mut b, mut wsum) = (0f32, 0f32, 0f32, 0f32);
        for y in (cy - 3).max(0)..=(cy + 3).min(H - 1) {
            for x in (cx - 2).max(0)..=(cx + 2).min(W - 1) {
                let i = ((y * W + x) * 4) as usize;
                let (bb, gg, rr) = (self.px[i] as f32, self.px[i + 1] as f32, self.px[i + 2] as f32);
                let mx = rr.max(gg).max(bb);
                let w = (mx - rr.min(gg).min(bb)) + 6.0 + mx * 0.05;
                r += rr * w;
                g += gg * w;
                b += bb * w;
                wsum += w;
            }
        }
        [r / wsum, g / wsum, b / wsum]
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
