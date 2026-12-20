//! Muestreo de pantalla: implementación por plataforma + cálculo de color común.
#[cfg(windows)]
#[path = "capture_win.rs"]
mod imp;
#[cfg(target_os = "linux")]
#[path = "capture_linux.rs"]
mod imp;
pub use imp::Sampler;

pub const W: i32 = 48;
pub const H: i32 = 27;

/// Peso de un píxel: los colores saturados dominan con fuerza (cuadrático), así
/// un poco de contenido de color gana a un fondo oscuro/gris que ocupa casi todo.
fn weight(r: f32, g: f32, b: f32) -> f32 {
    let mx = r.max(g).max(b);
    let d = mx - r.min(g).min(b);
    d * d / 64.0 + mx * 0.05 + 1.0
}

impl Sampler {
    /// Color dominante de una franja vertical [x0,x1) — pesa más los píxeles saturados.
    pub fn zone(&self, x0: i32, x1: i32) -> [f32; 3] {
        let (mut r, mut g, mut b, mut wsum) = (0f32, 0f32, 0f32, 0f32);
        for y in 0..H {
            for x in x0..x1 {
                let i = ((y * W + x) * 4) as usize;
                let (bb, gg, rr) = (self.px[i] as f32, self.px[i + 1] as f32, self.px[i + 2] as f32);
                let w = weight(rr, gg, bb);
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
                let w = weight(rr, gg, bb);
                r += rr * w;
                g += gg * w;
                b += bb * w;
                wsum += w;
            }
        }
        [r / wsum, g / wsum, b / wsum]
    }
}

