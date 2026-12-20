//! Integración con Linux: instalación en ~/.local, autostart XDG, configuración, ventana.
use crate::worker::Config;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub const APP: &str = "Lumen";
pub const TITLE: &str = "Lumen";
pub const AUTOSTART_LABEL: &str = "Iniciar con el sistema";

static CTX: OnceLock<eframe::egui::Context> = OnceLock::new();
pub fn set_ctx(c: &eframe::egui::Context) {
    let _ = CTX.set(c.clone());
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}
fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(fallback))
}
fn config_home() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config")
}
fn data_home() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

pub fn install_dir() -> PathBuf {
    home().join(".local/bin")
}
pub fn installed_exe() -> PathBuf {
    install_dir().join("lumen")
}
fn data_dir() -> PathBuf {
    let d = config_home().join("lumen");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn icon_path() -> PathBuf {
    data_home().join("icons/hicolor/256x256/apps/lumen.png")
}
fn desktop_path() -> PathBuf {
    data_home().join("applications/lumen.desktop")
}
fn autostart_path() -> PathBuf {
    config_home().join("autostart/lumen.desktop")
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

fn desktop_entry(args: &str, extra: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Lumen\nComment=Iluminación del G203 LIGHTSYNC y el RK R65\nExec=\"{}\"{args}\nIcon=lumen\nTerminal=false\nCategories=Settings;HardwareSettings;\nStartupWMClass=lumen\n{extra}",
        installed_exe().display()
    )
}

pub fn set_autostart(on: bool) {
    let p = autostart_path();
    if on {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(&p, desktop_entry(" --tray", "X-GNOME-Autostart-enabled=true\n"));
    } else {
        let _ = std::fs::remove_file(p);
    }
}

/// Instala la copia actual en ~/.local/bin/lumen con su entrada de menú.
pub fn install(autostart: bool) -> Result<(), String> {
    std::fs::create_dir_all(install_dir()).map_err(|e| e.to_string())?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = installed_exe();
    if me.canonicalize().ok() != exe.canonicalize().ok() {
        // cierra la instancia instalada y reemplaza el binario (unlink: evita "text file busy")
        if let Ok(o) = Command::new("pgrep").args(["-x", "lumen"]).output() {
            let me = std::process::id().to_string();
            for pid in String::from_utf8_lossy(&o.stdout).split_whitespace().filter(|p| *p != me) {
                let _ = Command::new("kill").arg(pid).status();
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        let _ = std::fs::remove_file(&exe);
        std::fs::copy(&me, &exe).map_err(|e| format!("No se pudo copiar: {e}"))?;
    }
    let ico = icon_path();
    std::fs::create_dir_all(ico.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&ico, png(256)).map_err(|e| e.to_string())?;
    let d = desktop_path();
    std::fs::create_dir_all(d.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&d, desktop_entry("", "")).map_err(|e| e.to_string())?;
    set_autostart(autostart);
    let _ = Command::new("update-desktop-database").arg(d.parent().unwrap()).stderr(Stdio::null()).status();
    Ok(())
}

pub fn uninstall() {
    set_autostart(false);
    let _ = std::fs::remove_file(desktop_path());
    let _ = std::fs::remove_file(icon_path());
    let _ = std::fs::remove_file(installed_exe());
}

pub fn launch_installed() {
    let _ = Command::new(installed_exe()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

// ---------- ventana ----------
// En Wayland no se puede ocultar una ventana desde el cliente; en Hyprland la
// mandamos a un workspace especial y la traemos de vuelta.
fn hyprland() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
}
fn hypr(args: &[&str]) -> Option<String> {
    let o = Command::new("hyprctl").args(args).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
fn win() -> String {
    format!("pid:{}", std::process::id())
}
/// Ejecuta un dispatcher: sintaxis Lua (Hyprland >= 0.57) y, si falla, la clásica.
fn dispatch(lua: String, legacy: &[&str]) {
    if hypr(&["dispatch", &lua]).map(|o| o.trim() == "ok").unwrap_or(false) {
        return;
    }
    let mut a = vec!["dispatch"];
    a.extend_from_slice(legacy);
    let _ = hypr(&a);
}
fn hypr_move(ws: &str, w: &str) {
    dispatch(format!("hl.dsp.window.move({{workspace='{ws}', window='{w}', follow=false}})"), &["movetoworkspacesilent", &format!("{ws},{w}")]);
}
fn hypr_show(w: &str) {
    let ws = hypr(&["activeworkspace", "-j"])
        .and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok())
        .and_then(|v| v["id"].as_i64())
        .unwrap_or(1)
        .to_string();
    hypr_move(&ws, w);
    dispatch(format!("hl.dsp.focus({{window='{w}'}})"), &["focuswindow", w]);
}

pub fn show_window() {
    if hyprland() {
        hypr_show(&win());
    }
    if let Some(c) = CTX.get() {
        c.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(true));
        c.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
        c.request_repaint();
    }
}
pub fn hide_window() {
    if hyprland() {
        hypr_move("special:lumen", &win());
    } else if let Some(c) = CTX.get() {
        c.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(false));
    }
}

/// true si somos la única instancia; si no, muestra la existente.
pub fn single_instance() -> bool {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let lock = dir.join("lumen.lock");
    let Ok(f) = std::fs::OpenOptions::new().create(true).truncate(false).write(true).read(true).open(&lock) else { return true };
    if f.try_lock().is_err() {
        if let Ok(pid) = std::fs::read_to_string(dir.join("lumen.pid")) {
            if hyprland() {
                hypr_show(&format!("pid:{}", pid.trim()));
            }
        }
        return false;
    }
    let _ = std::fs::write(dir.join("lumen.pid"), std::process::id().to_string());
    Box::leak(Box::new(f));
    true
}

// ---------- PNG mínimo (deflate sin compresión) ----------
fn crc32(d: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}
fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut c = kind.to_vec();
    c.extend_from_slice(data);
    out.extend_from_slice(&c);
    out.extend_from_slice(&crc32(&c).to_be_bytes());
}
pub fn png(n: u32) -> Vec<u8> {
    let px = super::icon_rgba(n);
    let mut raw = Vec::new();
    for y in 0..n as usize {
        raw.push(0);
        raw.extend_from_slice(&px[y * n as usize * 4..(y + 1) * n as usize * 4]);
    }
    let mut z = vec![0x78, 0x01];
    for (i, blk) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend_from_slice(&(blk.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(blk.len() as u16)).to_le_bytes());
        z.extend_from_slice(blk);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&n.to_be_bytes());
    ihdr.extend_from_slice(&n.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
