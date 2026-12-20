#![windows_subsystem = "windows"]
mod capture;
mod hid;
mod hidpp;
mod sys;
mod ui;
mod via;
mod worker;

use std::sync::{Arc, Mutex};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--write-ico") {
        let _ = std::fs::write(&args[i + 1], sys::ico_file());
        return;
    }
    if args.iter().any(|a| a == "--install") {
        let auto = !args.iter().any(|a| a == "--no-autostart");
        if sys::install(auto).is_ok() {
            let mut c = sys::load_config();
            c.autostart = auto;
            sys::save_config(&c);
            sys::launch_installed();
        }
        return;
    }
    if args.iter().any(|a| a == "--uninstall") {
        sys::uninstall();
        return;
    }
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if sys::delegate_to_service(&args) {
        return;
    }
    let installer = !sys::is_installed_copy() && !args.iter().any(|a| a == "--portable");
    if !sys::single_instance() && !installer {
        return;
    }

    let cfg = sys::load_config();
    let hidden = !installer && sys::start_hidden(&args, &cfg);
    let state = Arc::new(Mutex::new(worker::Shared { cfg, ..Default::default() }));
    let (tx, rx) = std::sync::mpsc::channel();
    if !installer {
        worker::spawn(state.clone(), rx);
    }

    let icon = egui_icon();
    let size = if installer { [860.0, 640.0] } else { [1180.0, 760.0] };
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(sys::TITLE)
            .with_app_id("lumen")
            .with_inner_size(size)
            .with_min_inner_size([980.0, 640.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_visible(!hidden)
            .with_icon(icon),
        centered: true,
        // Sin vsync: en Wayland, si la ventana no es visible (workspace especial,
        // minimizada) el compositor deja de mandar frame callbacks y eglSwapBuffers
        // bloquearía el hilo principal -> Hyprland la marca "Not Responding".
        vsync: false,
        ..Default::default()
    };
    let _ = eframe::run_native(sys::TITLE, opts, Box::new(move |cc| Ok(Box::new(ui::LumenApp::new(cc, state, tx, installer, hidden)))));
}

fn egui_icon() -> eframe::egui::IconData {
    eframe::egui::IconData { rgba: sys::icon_rgba(64), width: 64, height: 64 }
}
