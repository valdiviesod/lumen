//! Integración con Windows: instalación, inicio automático, configuración, ventana e icono.
use crate::worker::Config;
use std::path::PathBuf;
use std::process::Command;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const APP: &str = "Lumen";
pub const TITLE: &str = "Lumen";
const NO_WINDOW: u32 = 0x0800_0000;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn env(k: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(k).unwrap_or_default())
}

pub fn install_dir() -> PathBuf {
    env("LOCALAPPDATA").join("Programs").join(APP)
}
pub fn installed_exe() -> PathBuf {
    install_dir().join("Lumen.exe")
}
fn data_dir() -> PathBuf {
    let d = env("APPDATA").join(APP);
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn is_installed_copy() -> bool {
    let me = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok());
    let inst = installed_exe().canonicalize().ok();
    me.is_some() && me == inst
}

// ---------- configuración ----------
pub fn load_config() -> Config {
    std::fs::read_to_string(data_dir().join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
pub fn save_config(c: &Config) {
    if let Ok(s) = serde_json::to_string_pretty(c) {
        let _ = std::fs::write(data_dir().join("config.json"), s);
    }
}

// ---------- registro ----------
fn reg_set(path: &str, name: &str, val: &str) {
    unsafe {
        let mut k: HKEY = std::ptr::null_mut();
        if RegCreateKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, std::ptr::null(), 0, KEY_WRITE, std::ptr::null(), &mut k, std::ptr::null_mut()) == 0 {
            let v = wide(val);
            RegSetValueExW(k, wide(name).as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32);
            RegCloseKey(k);
        }
    }
}
fn reg_set_dword(path: &str, name: &str, val: u32) {
    unsafe {
        let mut k: HKEY = std::ptr::null_mut();
        if RegCreateKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, std::ptr::null(), 0, KEY_WRITE, std::ptr::null(), &mut k, std::ptr::null_mut()) == 0 {
            RegSetValueExW(k, wide(name).as_ptr(), 0, REG_DWORD, &val as *const u32 as *const u8, 4);
            RegCloseKey(k);
        }
    }
}
fn reg_del_value(path: &str, name: &str) {
    unsafe {
        let mut k: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, KEY_WRITE, &mut k) == 0 {
            RegDeleteValueW(k, wide(name).as_ptr());
            RegCloseKey(k);
        }
    }
}

pub fn set_autostart(on: bool) {
    if on {
        reg_set(RUN, APP, &format!("\"{}\" --tray", installed_exe().display()));
    } else {
        reg_del_value(RUN, APP);
    }
}

fn ps(script: &str) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", script]).creation_flags(NO_WINDOW).status();
}

fn shortcut_dirs() -> Vec<PathBuf> {
    vec![env("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs"), env("USERPROFILE").join("Desktop")]
}

/// Instala la copia actual en %LOCALAPPDATA%\Programs\Lumen y la registra en Windows.
pub fn install(autostart: bool) -> Result<(), String> {
    let dir = install_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // si ya hay una instancia instalada corriendo, ciérrala
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill").args(["/F", "/IM", "Lumen.exe"]).creation_flags(NO_WINDOW).status();
    std::thread::sleep(std::time::Duration::from_millis(400));
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::copy(&me, installed_exe()).map_err(|e| format!("No se pudo copiar: {e}"))?;
    let ico = dir.join("lumen.ico");
    std::fs::write(&ico, ico_file()).map_err(|e| e.to_string())?;
    let exe = installed_exe();
    for d in shortcut_dirs() {
        let lnk = d.join("Lumen.lnk");
        ps(&format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.IconLocation='{}';$s.Description='Configura tu G203 LIGHTSYNC';$s.Save()",
            lnk.display(), exe.display(), ico.display()
        ));
    }
    let size_kb = std::fs::metadata(&exe).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
    reg_set(UNINST, "DisplayName", "Lumen");
    reg_set(UNINST, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    reg_set(UNINST, "Publisher", "Lumen");
    reg_set(UNINST, "DisplayIcon", &ico.display().to_string());
    reg_set(UNINST, "InstallLocation", &dir.display().to_string());
    reg_set(UNINST, "UninstallString", &format!("\"{}\" --uninstall", exe.display()));
    reg_set_dword(UNINST, "EstimatedSize", size_kb);
    reg_set_dword(UNINST, "NoModify", 1);
    reg_set_dword(UNINST, "NoRepair", 1);
    set_autostart(autostart);
    Ok(())
}

pub fn uninstall() {
    set_autostart(false);
    unsafe {
        RegDeleteTreeW(HKEY_CURRENT_USER, wide(UNINST).as_ptr());
    }
    for d in shortcut_dirs() {
        let _ = std::fs::remove_file(d.join("Lumen.lnk"));
    }
    use std::os::windows::process::CommandExt;
    let dir = install_dir();
    let _ = Command::new("cmd")
        .args(["/C", &format!("timeout /t 2 /nobreak >nul & rmdir /s /q \"{}\"", dir.display())])
        .creation_flags(NO_WINDOW)
        .spawn();
}

pub fn launch_installed() {
    let _ = Command::new(installed_exe()).spawn();
}

// ---------- ventana ----------
pub fn hwnd() -> HWND {
    unsafe { FindWindowW(std::ptr::null(), wide(TITLE).as_ptr()) }
}
pub fn show_window() {
    unsafe {
        let h = hwnd();
        if !h.is_null() {
            ShowWindow(h, SW_SHOW);
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
    }
}
pub fn hide_window() {
    unsafe {
        let h = hwnd();
        if !h.is_null() {
            ShowWindow(h, SW_HIDE);
        }
    }
}

/// true si somos la única instancia; si no, enseña la ventana existente.
pub fn single_instance() -> bool {
    unsafe {
        let _m = CreateMutexW(std::ptr::null(), 1, wide("Local\\LumenG203").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            show_window();
            return false;
        }
        true
    }
}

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
