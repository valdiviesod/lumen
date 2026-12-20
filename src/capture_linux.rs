//! Muestreo de pantalla en Wayland (grim) con respaldo X11 (import de ImageMagick no requerido):
//! se captura a baja escala y se reduce a una miniatura W×H en BGRA.
use std::process::{Command, Stdio};

use super::{H, W};

pub struct Sampler {
    pub px: Vec<u8>,
}

/// Decodifica un PPM binario (P6) de 8 bits.
fn ppm(b: &[u8]) -> Option<(usize, usize, &[u8])> {
    let mut f = Vec::new();
    let mut i = 0;
    while f.len() < 4 {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b.get(i) == Some(&b'#') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let s = i;
        while i < b.len() && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        f.push(std::str::from_utf8(&b[s..i]).ok()?.to_string());
    }
    if f[0] != "P6" || f[3] != "255" {
        return None;
    }
    let (w, h): (usize, usize) = (f[1].parse().ok()?, f[2].parse().ok()?);
    let data = b.get(i + 1..i + 1 + w * h * 3)?;
    Some((w, h, data))
}

impl Sampler {
    pub fn new() -> Self {
        Sampler { px: vec![0; (W * H * 4) as usize] }
    }

    /// Captura y deja píxeles BGRA de W×H.
    pub fn grab(&mut self) -> bool {
        let Ok(out) = Command::new("grim").args(["-t", "ppm", "-s", "0.1", "-"]).stderr(Stdio::null()).output() else { return false };
        if !out.status.success() {
            return false;
        }
        let Some((w, h, d)) = ppm(&out.stdout) else { return false };
        if w == 0 || h == 0 {
            return false;
        }
        for ty in 0..H as usize {
            let (y0, y1) = (ty * h / H as usize, ((ty + 1) * h / H as usize).max(ty * h / H as usize + 1).min(h));
            for tx in 0..W as usize {
                let (x0, x1) = (tx * w / W as usize, ((tx + 1) * w / W as usize).max(tx * w / W as usize + 1).min(w));
                let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let i = (y * w + x) * 3;
                        r += d[i] as u32;
                        g += d[i + 1] as u32;
                        b += d[i + 2] as u32;
                        n += 1;
                    }
                }
                let o = (ty * W as usize + tx) * 4;
                let n = n.max(1);
                self.px[o] = (b / n) as u8;
                self.px[o + 1] = (g / n) as u8;
                self.px[o + 2] = (r / n) as u8;
                self.px[o + 3] = 255;
            }
        }
        true
    }
}
