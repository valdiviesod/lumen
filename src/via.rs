//! Teclados Royal Kludge con firmware QMK/VIA (R65 y compatibles, VID 0x342D).
//! Firmware de fábrica: cada "set" se guarda en flash, así que solo se escribe lo que cambió.
//! Firmware Lumen (QMK propio): además acepta colores por tecla desde el PC sin tocar la flash.
use crate::hid::HidDevice;
use std::time::{Duration, Instant};

pub const VID: u16 = 0x342D;
pub const PIDS: [(u16, &str); 3] = [(0xE453, "RK R65"), (0xE481, "RK R65"), (0xE452, "RK R65")];
const CH_RGB: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct KbLight {
    pub brightness: u8,
    pub effect: u8,
    pub speed: u8,
    pub hue: u8,
    pub sat: u8,
}

pub struct Keyboard {
    dev: HidDevice,
    pub name: &'static str,
    pub pid: u16,
    /// Posiciones (x 0..224, y 0..64) de cada LED si el firmware es Lumen.
    pub leds: Vec<(u8, u8)>,
}

impl Keyboard {
    pub fn open() -> Option<Self> {
        for (pid, name) in PIDS {
            if let Some(dev) = HidDevice::open_first(VID, pid, 0xFF60, 0x61) {
                let mut k = Keyboard { dev, name, pid, leds: Vec::new() };
                if k.cmd(&[0x01]).map(|r| r[0] == 0x01).unwrap_or(false) {
                    k.leds = k.lumen_leds().unwrap_or_default();
                    return Some(k);
                }
            }
        }
        None
    }

    /// Envía un comando VIA de 32 bytes y espera su eco.
    fn cmd(&self, data: &[u8]) -> Option<[u8; 32]> {
        let mut out = [0u8; 33];
        out[1..1 + data.len()].copy_from_slice(data);
        if !self.dev.write(&out) {
            return None;
        }
        let end = Instant::now() + Duration::from_millis(1000);
        let mut buf = [0u8; 33];
        while Instant::now() < end {
            match self.dev.read(&mut buf, 250) {
                Ok(0) => continue,
                Ok(_) => {
                    let r: [u8; 32] = buf[1..33].try_into().unwrap();
                    if r[0] == 0xFF {
                        return None;
                    }
                    if r[0] == data[0] {
                        return Some(r);
                    }
                }
                Err(_) => return None,
            }
        }
        None
    }

    /// Firmware Lumen: cuenta y posiciones de los LED (None en el firmware de fábrica).
    fn lumen_leds(&self) -> Option<Vec<(u8, u8)>> {
        let r = self.cmd(&[0xF2])?;
        if &r[1..3] != b"LM" || r[3] < 1 {
            return None;
        }
        let n = r[4] as usize;
        let mut v = Vec::with_capacity(n);
        let mut s = 0;
        while s < n {
            let c = (n - s).min(9);
            let r = self.cmd(&[0xF3, s as u8, c as u8])?;
            for i in 0..c {
                v.push((r[3 + i * 3], r[4 + i * 3]));
            }
            s += c;
        }
        Some(v)
    }

    pub fn is_lumen(&self) -> bool {
        !self.leds.is_empty()
    }

    /// Envía un cuadro de colores (uno por LED). Sin respuesta; no escribe en flash.
    pub fn stream(&self, cols: &[[u8; 3]]) -> bool {
        for (ci, chunk) in cols.chunks(9).enumerate() {
            let mut out = [0u8; 33];
            out[1] = 0xF0;
            out[2] = (ci * 9) as u8;
            out[3] = chunk.len() as u8;
            for (i, c) in chunk.iter().enumerate() {
                out[4 + i * 3..7 + i * 3].copy_from_slice(c);
            }
            if !self.dev.write(&out) {
                return false;
            }
        }
        true
    }

    /// Vuelve al efecto guardado en el teclado.
    pub fn stop_stream(&self) {
        let _ = self.cmd(&[0xF1]);
    }

    fn get(&self, id: u8) -> Option<[u8; 32]> {
        let r = self.cmd(&[0x08, CH_RGB, id])?;
        (r[1] == CH_RGB && r[2] == id).then_some(r)
    }

    pub fn read(&self) -> Option<KbLight> {
        let c = self.get(4)?;
        Some(KbLight {
            brightness: self.get(1)?[3],
            effect: self.get(2)?[3],
            speed: self.get(3)?[3],
            hue: c[3],
            sat: c[4],
        })
    }

    fn set(&self, id: u8, vals: &[u8]) -> bool {
        let mut d = vec![0x07, CH_RGB, id];
        d.extend_from_slice(vals);
        self.cmd(&d).is_some()
    }

    /// Escribe solo los valores que difieren (protege la memoria flash del teclado).
    pub fn apply(&self, want: &KbLight) -> Result<u32, String> {
        let cur = self.read().ok_or("El teclado no respondió")?;
        let mut writes = 0;
        if cur.effect != want.effect {
            if !self.set(2, &[want.effect]) {
                return Err("El teclado rechazó el efecto".into());
            }
            writes += 1;
        }
        if cur.brightness.abs_diff(want.brightness) > 2 {
            if !self.set(1, &[want.brightness]) {
                return Err("El teclado rechazó el brillo".into());
            }
            writes += 1;
        }
        if cur.speed != want.speed {
            if !self.set(3, &[want.speed]) {
                return Err("El teclado rechazó la velocidad".into());
            }
            writes += 1;
        }
        if cur.hue != want.hue || cur.sat != want.sat {
            if !self.set(4, &[want.hue, want.sat]) {
                return Err("El teclado rechazó el color".into());
            }
            writes += 1;
        }
        // QMK aplica los cambios en RAM; "save" los guarda (con nivelación de desgaste).
        if writes > 0 && self.is_lumen() && self.cmd(&[0x09, CH_RGB]).is_none() {
            return Err("El teclado no guardó los cambios".into());
        }
        Ok(writes)
    }
}

pub const EFFECTS: [&str; 46] = [
    "Apagado", "Color sólido", "Alfas y modificadores", "Degradado vertical", "Degradado horizontal", "Respiración",
    "Banda (saturación)", "Banda (brillo)", "Molinete (saturación)", "Molinete (brillo)", "Espiral (saturación)", "Espiral (brillo)",
    "Ciclo total", "Ciclo izquierda-derecha", "Ciclo arriba-abajo", "Chevron arcoíris", "Ciclo hacia fuera", "Ciclo hacia fuera doble",
    "Ciclo molinete", "Ciclo espiral", "Faro doble", "Faro arcoíris", "Molinetes arcoíris", "Gotas de lluvia", "Gotas de colores",
    "Respiración de tono", "Péndulo de tono", "Ola de tono", "Lluvia de píxeles", "Flujo de píxeles", "Fractal de píxeles",
    "Mapa de calor", "Lluvia digital", "Reactivo simple", "Reactivo", "Reactivo amplio", "Reactivo multi-amplio", "Reactivo cruz",
    "Reactivo multi-cruz", "Reactivo nexo", "Reactivo multi-nexo", "Salpicadura", "Multi-salpicadura", "Salpicadura sólida",
    "Multi-salpicadura sólida", "WASD y flechas",
];

/// Nombre del efecto según el firmware (en el firmware Lumen, el 45 es la grabación RGB).
pub fn effect_name(e: u8, lumen: bool) -> &'static str {
    match (e, lumen) {
        (45, true) => "Grabación RGB",
        (46, true) => "Lumen (pantalla)",
        _ => EFFECTS.get(e as usize).copied().unwrap_or("Efecto"),
    }
}

/// Efectos agrupados para la interfaz.
pub const GROUPS: [(&str, &[u8]); 5] = [
    ("Básicos", &[1, 5, 2, 3, 4, 0]),
    ("Arcoíris", &[12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 27, 26, 25]),
    ("Bandas", &[6, 7, 8, 9, 10, 11]),
    ("Partículas", &[23, 24, 28, 29, 30, 32]),
    ("Al teclear", &[33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 31, 45]),
];

/// Efectos en los que el color elegido no se usa.
pub fn uses_color(e: u8) -> bool {
    !matches!(e, 0 | 12..=19 | 21 | 22 | 24 | 28 | 29 | 31 | 32 | 45)
}
pub fn uses_speed(e: u8) -> bool {
    !matches!(e, 0 | 1 | 2 | 3 | 4 | 45)
}
