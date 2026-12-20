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
    std::fs::write(&ico, super::ico_file()).map_err(|e| e.to_string())?;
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

pub const AUTOSTART_LABEL: &str = "Iniciar con Windows";
pub fn set_ctx(_: &eframe::egui::Context) {}

pub fn delegate_to_service(_: &[String]) -> bool {
    false
}
pub fn start_hidden(args: &[String], cfg: &crate::worker::Config) -> bool {
    args.iter().any(|a| a == "--tray") && cfg.start_hidden
}
