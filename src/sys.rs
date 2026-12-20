//! Integración con el sistema (por plataforma) + icono generado (común).
#[cfg(windows)]
#[path = "sys_win.rs"]
mod imp;
#[cfg(target_os = "linux")]
#[path = "sys_linux.rs"]
mod imp;
pub use imp::*;

// ---------- icono generado ----------
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Icono: tile oscuro con un mouse estilizado y anillo de luz degradado.
pub fn icon_rgba(n: u32) -> Vec<u8> {
    let mut out = vec![0u8; (n * n * 4) as usize];
    let s = n as f32;
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / s * 2.0 - 1.0, (y as f32 + 0.5) / s * 2.0 - 1.0);
            // tile redondeado
            let q = (u.abs() - 0.72).max(0.0).hypot((v.abs() - 0.72).max(0.0)) - 0.24;
            let tile = 1.0 - smooth(-0.01, 0.015, q);
            let bg = [12.0 + 10.0 * (1.0 - v) * 0.5, 14.0 + 12.0 * (1.0 - v) * 0.5, 20.0 + 16.0 * (1.0 - v) * 0.5];
            // cuerpo del mouse (elipse ensanchada abajo)
            let (mx, my) = (u / (0.42 + 0.08 * v.max(-0.3)), (v + 0.02) / 0.66);
            let d = (mx * mx + my * my).sqrt();
            let body = 1.0 - smooth(0.97, 1.0, d);
            // anillo de luz en la parte inferior
            let ring = (1.0 - smooth(0.0, 0.07, (d - 1.04).abs())) * smooth(-0.2, 0.35, my);
            let glow = (1.0 - smooth(0.0, 0.35, (d - 1.04).abs())) * smooth(0.0, 0.6, my) * 0.55;
            let hue = (u * 0.5 + 0.5) * 0.45 + 0.5;
            let lc = crate_hsv(hue, 0.85, 1.0);
            let mut c = bg;
            for i in 0..3 {
                c[i] += lc[i] * glow * 0.6;
            }
            // cuerpo con brillo superior
            let shade = 34.0 + 30.0 * (1.0 - my).max(0.0) * 0.5;
            for i in 0..3 {
                c[i] = c[i] * (1.0 - body) + shade * body;
            }
            // línea central y rueda
            let split = (1.0 - smooth(0.0, 0.018, u.abs())) * (1.0 - smooth(-0.35, -0.3, my)) * body;
            let wheel = (1.0 - smooth(0.0, 0.02, ((u / 0.07).powi(2) + ((my + 0.62) / 0.16).powi(2)).sqrt() - 1.0)) * body;
            for i in 0..3 {
                c[i] = c[i] * (1.0 - split * 0.8) + 10.0 * split * 0.8;
                c[i] = c[i] * (1.0 - wheel) + 90.0 * wheel;
                c[i] = c[i] * (1.0 - ring) + lc[i] * ring;
            }
            let i = ((y * n + x) * 4) as usize;
            out[i] = c[0].min(255.0) as u8;
            out[i + 1] = c[1].min(255.0) as u8;
            out[i + 2] = c[2].min(255.0) as u8;
            out[i + 3] = (tile * 255.0) as u8;
        }
    }
    out
}

fn crate_hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [r * 255.0, g * 255.0, b * 255.0]
}

/// Archivo .ico con varias resoluciones (DIB de 32 bits).
pub fn ico_file() -> Vec<u8> {
    let sizes = [256u32, 64, 48, 32, 16];
    let mut images = Vec::new();
    for &n in &sizes {
        let px = icon_rgba(n);
        let mut b = Vec::new();
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(n as i32).to_le_bytes());
        b.extend_from_slice(&((n * 2) as i32).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&[0u8; 24]);
        for y in (0..n).rev() {
            for x in 0..n {
                let i = ((y * n + x) * 4) as usize;
                b.extend_from_slice(&[px[i + 2], px[i + 1], px[i], px[i + 3]]);
            }
        }
        let mask_row = ((n + 31) / 32 * 4) as usize;
        b.extend(std::iter::repeat(0u8).take(mask_row * n as usize));
        images.push(b);
    }
    let mut f = Vec::new();
    f.extend_from_slice(&[0, 0, 1, 0]);
    f.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut off = 6 + 16 * sizes.len() as u32;
    for (i, &n) in sizes.iter().enumerate() {
        let d = if n >= 256 { 0 } else { n as u8 };
        f.extend_from_slice(&[d, d, 0, 0]);
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(&(images[i].len() as u32).to_le_bytes());
        f.extend_from_slice(&off.to_le_bytes());
        off += images[i].len() as u32;
    }
    for img in images {
        f.extend_from_slice(&img);
    }
    f
}
