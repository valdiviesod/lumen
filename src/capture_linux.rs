//! Muestreo de pantalla en Wayland con grim (monitor enfocado en Hyprland):
//! a tamaño real y se reduce a una miniatura W×H en BGRA.
use std::process::{Command, Stdio};

use super::{H, W};

pub struct Sampler {
    pub px: Vec<u8>,
    output: Option<String>,
    output_at: Option<std::time::Instant>,
}

/// Monitor enfocado en Hyprland (None fuera de Hyprland: grim captura todo).
fn focused_output() -> Option<String> {
    let o = Command::new("hyprctl").args(["monitors", "-j"]).stderr(Stdio::null()).output().ok()?;
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).ok()?;
    v.as_array()?.iter().find(|m| m["focused"].as_bool() == Some(true))?["name"].as_str().map(String::from)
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
        Sampler { px: vec![0; (W * H * 4) as usize], output: None, output_at: None }
    }

    /// Captura y deja píxeles BGRA de W×H.
    pub fn grab(&mut self) -> bool {
        // Escalar dentro de grim es lento; capturamos un monitor a tamaño real y reducimos aquí.
        if self.output_at.map_or(true, |t| t.elapsed().as_secs() >= 2) {
            self.output = focused_output();
            self.output_at = Some(std::time::Instant::now());
        }
        let mut cmd = Command::new("grim");
        cmd.args(["-t", "ppm"]);
        if let Some(o) = &self.output {
            cmd.args(["-o", o]);
        }
        let Ok(out) = cmd.arg("-").stderr(Stdio::null()).output() else { return false };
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
                for y in (y0..y1).step_by(2) {
                    for x in (x0..x1).step_by(2) {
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
