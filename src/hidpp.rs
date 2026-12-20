//! HID++ 2.0 para el G203 LIGHTSYNC: perfiles integrados (0x8100) y luces directas (0x8071/0x8081).
use crate::hid::HidDevice;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const VID: u16 = 0x046D;
pub const PID: u16 = 0xC092;
const SWID: u8 = 0x0A;

pub struct Mouse {
    dev: HidDevice,
    feat: HashMap<u16, u8>,
    ob: u8,
    rgb: u8,
    perkey: u8,
    pub sector_size: usize,
    pub button_count: usize,
}

#[derive(Debug)]
pub struct HppError(pub String);
impl std::fmt::Display for HppError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
type R<T> = Result<T, HppError>;
fn e<T>(s: &str) -> R<T> {
    Err(HppError(s.to_string()))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub sector: u16,
    pub raw: Vec<u8>,
    pub rate_hz: u32,
    pub default_dpi: usize,
    pub shift_dpi: usize,
    pub dpis: [u16; 5],
    pub buttons: Vec<[u8; 4]>,
    pub onboard: bool,
}

impl Profile {
    pub fn read_only(&self) -> bool {
        self.sector >= 0x100
    }
}

pub fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
    }
    crc
}

pub fn rate_to_byte(hz: u32) -> u8 {
    match hz {
        1000 => 1,
        500 => 2,
        250 => 4,
        _ => 8,
    }
}

impl Mouse {
    pub fn open() -> R<Self> {
        let dev = HidDevice::open_first(VID, PID, 0xFF00, 0x0002).ok_or(HppError("G203 no conectado".into()))?;
        let mut m = Mouse { dev, feat: HashMap::new(), ob: 0, rgb: 0, perkey: 0, sector_size: 255, button_count: 6 };
        m.ob = m.index(0x8100)?;
        m.rgb = m.index(0x8071)?;
        m.perkey = m.index(0x8081)?;
        if m.ob == 0 {
            return e("El mouse no tiene memoria integrada");
        }
        let d = m.call(m.ob, 0, &[])?;
        m.button_count = (d[5] as usize).clamp(1, 16);
        m.sector_size = (((d[7] as usize) << 8) | d[8] as usize).max(64);
        Ok(m)
    }

    fn drain(&self) {
        let mut b = [0u8; 20];
        while let Ok(n) = self.dev.read(&mut b, 1) {
            if n == 0 {
                break;
            }
        }
    }

    pub fn call(&self, idx: u8, func: u8, params: &[u8]) -> R<[u8; 16]> {
        let mut pkt = [0u8; 20];
        pkt[0] = 0x11;
        pkt[1] = 0xFF;
        pkt[2] = idx;
        pkt[3] = (func << 4) | SWID;
        pkt[4..4 + params.len()].copy_from_slice(params);
        if !self.dev.write(&pkt) {
            return e("No se pudo escribir al mouse");
        }
        let end = Instant::now() + Duration::from_millis(1500);
        let mut r = [0u8; 20];
        while Instant::now() < end {
            let n = self.dev.read(&mut r, 200).map_err(|_| HppError("Mouse desconectado".into()))?;
            if n < 4 || (r[0] != 0x11 && r[0] != 0x10) || r[1] != 0xFF {
                continue;
            }
            if r[2] == 0xFF && r[3] == idx && (r[4] & 0x0F) == SWID {
                return Err(HppError(format!("Error HID++ 0x{:02X}", r[5])));
            }
            if r[2] == idx && r[3] == pkt[3] {
                let mut out = [0u8; 16];
                out.copy_from_slice(&r[4..20]);
                return Ok(out);
            }
        }
        e("El mouse no respondió")
    }

    fn index(&mut self, fid: u16) -> R<u8> {
        if let Some(&i) = self.feat.get(&fid) {
            return Ok(i);
        }
        let r = self.call(0, 0, &[(fid >> 8) as u8, fid as u8])?;
        self.feat.insert(fid, r[0]);
        Ok(r[0])
    }

    // ---------- Luces ----------
    pub fn lighting_init(&self) -> R<()> {
        if self.rgb != 0 {
            self.call(self.rgb, 5, &[0x01, 0x03, 0x07])?;
        }
        self.drain();
        Ok(())
    }

    /// Fija las 3 zonas sin esperar respuesta larga (rápido para 30 fps).
    pub fn set_zones(&self, c: &[[u8; 3]; 3]) -> R<()> {
        if self.perkey == 0 {
            return e("Sin control de luces");
        }
        let mut p = Vec::with_capacity(13);
        for (i, col) in c.iter().enumerate() {
            p.push(i as u8 + 1);
            p.extend_from_slice(col);
        }
        p.push(0xFF);
        self.call(self.perkey, 1, &p)?;
        self.call(self.perkey, 7, &[])?;
        Ok(())
    }

    // ---------- Perfiles integrados ----------
    pub fn onboard_mode(&self) -> R<bool> {
        Ok(self.call(self.ob, 2, &[])?[0] == 1)
    }

    pub fn set_onboard(&self) -> R<()> {
        self.call(self.ob, 1, &[1]).map(|_| ())
    }

    fn current_sector(&self) -> R<u16> {
        let r = self.call(self.ob, 4, &[])?;
        Ok(((r[0] as u16) << 8) | r[1] as u16)
    }

    fn read_sector(&self, sector: u16) -> R<Vec<u8>> {
        let size = self.sector_size;
        let mut out = vec![0u8; size];
        let mut off = 0;
        while off < size {
            let o = off.min(size - 16);
            let r = self.call(self.ob, 5, &[(sector >> 8) as u8, sector as u8, (o >> 8) as u8, o as u8])?;
            out[o..o + 16].copy_from_slice(&r);
            off += 16;
        }
        Ok(out)
    }

    fn write_sector(&self, sector: u16, data: &[u8]) -> R<()> {
        let mut d = data[..self.sector_size - 2].to_vec();
        let c = crc16(&d);
        d.extend_from_slice(&c.to_be_bytes());
        let len = d.len();
        self.call(self.ob, 6, &[(sector >> 8) as u8, sector as u8, 0, 0, (len >> 8) as u8, len as u8])?;
        for chunk in d.chunks(16) {
            let mut b = [0u8; 16];
            b[..chunk.len()].copy_from_slice(chunk);
            self.call(self.ob, 7, &b)?;
        }
        self.call(self.ob, 8, &[])?;
        Ok(())
    }

    pub fn read_profile(&self) -> R<Profile> {
        let onboard = self.onboard_mode()?;
        let sector = self.current_sector()?;
        let raw = self.read_sector(sector)?;
        let mut dpis = [0u16; 5];
        for i in 0..5 {
            dpis[i] = u16::from_le_bytes([raw[3 + 2 * i], raw[4 + 2 * i]]);
            if dpis[i] == 0xFFFF {
                dpis[i] = 0;
            }
        }
        let buttons = (0..self.button_count).map(|i| raw[32 + 4 * i..36 + 4 * i].try_into().unwrap()).collect();
        let rate_hz = match raw[0] {
            1 => 1000,
            2 => 500,
            4 => 250,
            _ => 125,
        };
        Ok(Profile {
            sector,
            rate_hz,
            default_dpi: (raw[1] as usize).min(4),
            shift_dpi: (raw[2] as usize).min(4),
            dpis,
            buttons,
            onboard,
            raw,
        })
    }

    pub fn write_profile(&self, p: &Profile) -> R<()> {
        if p.read_only() {
            return e("El perfil activo es de fábrica (solo lectura)");
        }
        let mut raw = p.raw.clone();
        raw[0] = rate_to_byte(p.rate_hz);
        raw[1] = p.default_dpi as u8;
        raw[2] = p.shift_dpi as u8;
        for i in 0..5 {
            raw[3 + 2 * i..5 + 2 * i].copy_from_slice(&p.dpis[i].to_le_bytes());
        }
        for (i, b) in p.buttons.iter().enumerate() {
            raw[32 + 4 * i..36 + 4 * i].copy_from_slice(b);
        }
        self.write_sector(p.sector, &raw)?;
        if !p.onboard {
            self.set_onboard()?;
        }
        // reactiva el perfil para que el firmware relea la memoria
        self.call(self.ob, 3, &[(p.sector >> 8) as u8, p.sector as u8])?;
        Ok(())
    }
}

// ---------- Descripción de asignaciones ----------
pub const BUTTON_NAMES: [&str; 6] = ["Clic izquierdo", "Clic derecho", "Clic de rueda", "Lateral atrás", "Lateral adelante", "Botón DPI"];
pub const MOUSE_ACTIONS: [(u16, &str); 5] = [(1, "Clic izquierdo"), (2, "Clic derecho"), (4, "Clic central"), (8, "Atrás"), (16, "Adelante")];
pub const SPECIAL_ACTIONS: [(u8, &str); 7] = [
    (1, "Rueda izquierda"), (2, "Rueda derecha"), (3, "DPI +"), (4, "DPI −"), (5, "Ciclo de DPI"), (6, "DPI por defecto"), (7, "DPI Shift"),
];
pub const MEDIA_ACTIONS: [(u16, &str); 7] = [
    (0xCD, "Reproducir / Pausa"), (0xB5, "Pista siguiente"), (0xB6, "Pista anterior"), (0xB7, "Detener"),
    (0xE9, "Subir volumen"), (0xEA, "Bajar volumen"), (0xE2, "Silenciar"),
];
pub const MODS: [(u8, &str); 4] = [(0x01, "Ctrl"), (0x02, "Shift"), (0x04, "Alt"), (0x08, "Win")];

pub fn key_name(code: u8) -> String {
    match code {
        4..=29 => ((b'A' + code - 4) as char).to_string(),
        30..=38 => ((b'1' + code - 30) as char).to_string(),
        39 => "0".into(),
        40 => "Enter".into(),
        41 => "Esc".into(),
        42 => "Retroceso".into(),
        43 => "Tab".into(),
        44 => "Espacio".into(),
        45 => "-".into(),
        46 => "=".into(),
        47 => "[".into(),
        48 => "]".into(),
        49 => "\\".into(),
        51 => ";".into(),
        52 => "'".into(),
        53 => "`".into(),
        54 => ",".into(),
        55 => ".".into(),
        56 => "/".into(),
        57 => "Bloq Mayús".into(),
        58..=69 => format!("F{}", code - 57),
        70 => "Impr Pant".into(),
        73 => "Insert".into(),
        74 => "Inicio".into(),
        75 => "Re Pág".into(),
        76 => "Supr".into(),
        77 => "Fin".into(),
        78 => "Av Pág".into(),
        79 => "→".into(),
        80 => "←".into(),
        81 => "↓".into(),
        82 => "↑".into(),
        104..=115 => format!("F{}", code - 91),
        _ => format!("Tecla {code}"),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Mouse,
    Key,
    Media,
    Special,
    Disabled,
    Other,
}

pub fn kind(b: &[u8; 4]) -> Kind {
    match (b[0], b[1]) {
        (0x80, 1) => Kind::Mouse,
        (0x80, 2) => Kind::Key,
        (0x80, 3) => Kind::Media,
        (0x90, _) => Kind::Special,
        (0x8F, _) | (0xFF, 0xFF) => Kind::Disabled,
        _ => Kind::Other,
    }
}

pub fn describe(b: &[u8; 4]) -> String {
    match kind(b) {
        Kind::Mouse => {
            let m = u16::from_be_bytes([b[2], b[3]]);
            MOUSE_ACTIONS.iter().find(|a| a.0 == m).map(|a| a.1.to_string()).unwrap_or(format!("Botón {m}"))
        }
        Kind::Key => {
            let mut parts: Vec<String> = MODS.iter().filter(|m| b[2] & m.0 != 0 || b[2] & (m.0 << 4) != 0).map(|m| m.1.to_string()).collect();
            if b[3] != 0 {
                parts.push(key_name(b[3]));
            }
            parts.join(" + ")
        }
        Kind::Media => {
            let c = u16::from_be_bytes([b[2], b[3]]);
            MEDIA_ACTIONS.iter().find(|a| a.0 == c).map(|a| a.1.to_string()).unwrap_or(format!("Multimedia 0x{c:X}"))
        }
        Kind::Special => SPECIAL_ACTIONS.iter().find(|a| a.0 == b[1]).map(|a| a.1.to_string()).unwrap_or(format!("Especial {}", b[1])),
        Kind::Disabled => "Desactivado".into(),
        Kind::Other => "Macro (no editable)".into(),
    }
}

pub fn enc_mouse(m: u16) -> [u8; 4] {
    [0x80, 1, (m >> 8) as u8, m as u8]
}
pub fn enc_key(mods: u8, key: u8) -> [u8; 4] {
    [0x80, 2, mods, key]
}
pub fn enc_media(c: u16) -> [u8; 4] {
    [0x80, 3, (c >> 8) as u8, c as u8]
}
pub fn enc_special(s: u8) -> [u8; 4] {
    [0x90, s, 0xFF, 0xFF]
}
pub const DISABLED: [u8; 4] = [0x8F, 0, 0, 0];
