//! Hilo dueño del dispositivo: efectos de luz a 30 fps + lectura/escritura de perfiles.
use crate::capture::{Sampler, W};
use crate::hidpp::{Mouse, Profile};
use crate::via::{KbLight, Keyboard};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub enum Effect {
    Screen,
    Static,
    Breathing,
    Cycle,
    Wave,
    Off,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub effect: Effect,
    pub color: [u8; 3],
    pub speed: f32,
    pub brightness: f32,
    pub boost: f32,
    pub smoothing: f32,
    pub split_zones: bool,
    /// Teclado con firmware Lumen: seguir la misma iluminación que el mouse.
    pub kb_sync: bool,
    pub autostart: bool,
    pub start_hidden: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            effect: Effect::Screen,
            color: [0, 160, 255],
            speed: 0.5,
            brightness: 1.0,
            boost: 0.6,
            smoothing: 0.65,
            split_zones: true,
            kb_sync: true,
            autostart: true,
            start_hidden: false,
        }
    }
}

pub enum Cmd {
    ReadProfile,
    WriteProfile(Profile),
    KbApply(KbLight),
}

#[derive(Default)]
pub struct Shared {
    pub cfg: Config,
    pub colors: [[u8; 3]; 3],
    pub connected: bool,
    pub profile: Option<Profile>,
    pub busy: bool,
    pub message: Option<(String, bool)>, // (texto, es_error)
    pub ctx: Option<eframe::egui::Context>,
    pub kb_connected: bool,
    pub kb_name: String,
    pub kb: Option<KbLight>,
    pub kb_lumen: bool,
    pub kb_streaming: bool,
    /// Último cuadro enviado al teclado: ((x, y) del LED, color).
    pub kb_live: Vec<((u8, u8), [u8; 3])>,
}

pub type State = Arc<Mutex<Shared>>;

fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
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

fn to_hsv(c: [f32; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if mx == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

fn vivid(c: [f32; 3], boost: f32) -> [f32; 3] {
    let (h, s, v) = to_hsv(c);
    // Tonos pastel: conservamos el matiz de la pantalla pero con saturación
    // contenida (mezcla con blanco) y siempre claros, aunque la pantalla sea oscura.
    let s2 = ((s * (1.0 + boost * 1.5)).min(1.0)) * 0.5;
    let v2 = (0.75 + 0.25 * v.sqrt()).min(1.0);
    hsv(h, s2, v2)
}

pub fn spawn(state: State, rx: Receiver<Cmd>) {
    std::thread::spawn(move || run(state, rx));
}

fn set_msg(state: &State, s: &str, err: bool) {
    let mut st = state.lock().unwrap();
    st.message = Some((s.to_string(), err));
    if let Some(c) = &st.ctx {
        c.request_repaint();
    }
}

fn run(state: State, rx: Receiver<Cmd>) {
    let mut sampler = Sampler::new();
    let mut mouse: Option<Mouse> = None;
    let mut kb: Option<Keyboard> = None;
    let mut kb_check = Instant::now() - Duration::from_secs(10);
    let mut last_try = Instant::now() - Duration::from_secs(10);
    let mut cur = [[0f32; 3]; 3];
    let mut kb_cur: Vec<[f32; 3]> = Vec::new();
    let mut kb_last: Vec<[u8; 3]> = Vec::new();
    let mut kb_last_t = Instant::now();
    let mut kb_streaming = false;
    let mut last_sent = [[255u8; 3]; 3];
    let mut last_send_t = Instant::now();
    let t0 = Instant::now();
    let frame = Duration::from_millis(33);
    let dbg = std::env::var_os("LUMEN_DEBUG").is_some();
    let mut dbg_t = Instant::now();

    loop {
        let tick = Instant::now();
        if mouse.is_none() && last_try.elapsed() > Duration::from_secs(2) {
            last_try = Instant::now();
            if let Ok(m) = Mouse::open() {
                let _ = m.lighting_init();
                let prof = m.read_profile().ok();
                let mut st = state.lock().unwrap();
                st.connected = true;
                if prof.is_some() {
                    st.profile = prof;
                }
                if let Some(c) = &st.ctx {
                    c.request_repaint();
                }
                drop(st);
                last_sent = [[255; 3]; 3];
                mouse = Some(m);
            }
        }

        // teclado: conectar / comprobar cada 3 s
        if kb_check.elapsed() > Duration::from_secs(3) {
            kb_check = Instant::now();
            if kb.is_none() {
                if let Some(k) = Keyboard::open() {
                    if k.is_lumen() {
                        k.stop_stream(); // por si quedó un modo PC de una sesión anterior
                    }
                    let light = k.read();
                    let mut st = state.lock().unwrap();
                    st.kb_connected = true;
                    st.kb_name = k.name.to_string();
                    st.kb = light;
                    st.kb_lumen = k.is_lumen();
                    if let Some(c) = &st.ctx {
                        c.request_repaint();
                    }
                    drop(st);
                    kb_cur = vec![[0.0; 3]; k.leds.len()];
                    kb_last.clear();
                    kb_streaming = false;
                    kb = Some(k);
                }
            } else if kb.as_ref().and_then(|k| k.read()).is_none() {
                kb = None;
                kb_streaming = false;
                let mut st = state.lock().unwrap();
                st.kb_connected = false;
                st.kb_lumen = false;
                st.kb_streaming = false;
                if let Some(c) = &st.ctx {
                    c.request_repaint();
                }
            }
        }

        // comandos de la UI
        while let Ok(cmd) = rx.try_recv() {
            if let Cmd::KbApply(want) = cmd {
                match &kb {
                    Some(k) => {
                        state.lock().unwrap().busy = true;
                        if kb_streaming {
                            k.stop_stream(); // el efecto guardado se edita sin el modo PC encima
                            kb_streaming = false;
                            kb_last.clear();
                        }
                        match k.apply(&want) {
                            Ok(0) => {}
                            Ok(_) => {
                                state.lock().unwrap().kb = k.read();
                                set_msg(&state, "Iluminación del teclado actualizada", false);
                            }
                            Err(e) => set_msg(&state, &e, true),
                        }
                        state.lock().unwrap().busy = false;
                    }
                    None => set_msg(&state, "El teclado no está conectado por USB", true),
                }
                continue;
            }
            let Some(m) = &mouse else {
                set_msg(&state, "El mouse no está conectado", true);
                continue;
            };
            state.lock().unwrap().busy = true;
            match cmd {
                Cmd::ReadProfile => match m.read_profile() {
                    Ok(p) => {
                        state.lock().unwrap().profile = Some(p);
                        set_msg(&state, "Configuración leída del mouse", false);
                    }
                    Err(e) => set_msg(&state, &format!("No se pudo leer: {e}"), true),
                },
                Cmd::KbApply(_) => {}
                Cmd::WriteProfile(p) => match m.write_profile(&p).and_then(|_| m.read_profile()) {
                    Ok(np) => {
                        let ok = np.buttons == p.buttons && np.dpis == p.dpis && np.rate_hz == p.rate_hz;
                        state.lock().unwrap().profile = Some(np);
                        if ok {
                            set_msg(&state, "Guardado en la memoria del mouse", false);
                        } else {
                            set_msg(&state, "El mouse no aceptó algunos cambios", true);
                        }
                    }
                    Err(e) => set_msg(&state, &format!("No se guardó: {e}"), true),
                },
            }
            let _ = m.lighting_init();
            last_sent = [[255; 3]; 3];
            state.lock().unwrap().busy = false;
        }

        let cfg = state.lock().unwrap().cfg.clone();
        let t = t0.elapsed().as_secs_f32();
        let spd = 0.15 + cfg.speed * 1.6;
        let base = [cfg.color[0] as f32, cfg.color[1] as f32, cfg.color[2] as f32];
        let mut target = [[0f32; 3]; 3];
        let mut alpha = 1.0;
        let mut sampler_ok = false;
        match cfg.effect {
            Effect::Screen => {
                if sampler.grab() {
                    sampler_ok = true;
                    if cfg.split_zones {
                        for z in 0..3 {
                            let x0 = W * z as i32 / 3;
                            let x1 = W * (z as i32 + 1) / 3;
                            target[z] = vivid(sampler.zone(x0, x1), cfg.boost);
                        }
                    } else {
                        let c = vivid(sampler.zone(0, W), cfg.boost);
                        target = [c; 3];
                    }
                } else {
                    target = cur;
                }
                alpha = 1.0 - cfg.smoothing * 0.9;
            }
            Effect::Static => target = [base; 3],
            Effect::Breathing => {
                let k = 0.5 - 0.5 * (t * spd * 2.0).cos();
                target = [[base[0] * k, base[1] * k, base[2] * k]; 3];
            }
            Effect::Cycle => target = [hsv(t * spd * 0.15, 1.0, 1.0); 3],
            Effect::Wave => {
                for z in 0..3 {
                    target[z] = hsv(t * spd * 0.15 + z as f32 * 0.12, 1.0, 1.0);
                }
            }
            Effect::Off => {}
        }
        let mut out = [[0u8; 3]; 3];
        for z in 0..3 {
            for c in 0..3 {
                cur[z][c] += (target[z][c] - cur[z][c]) * alpha;
                out[z][c] = (cur[z][c] * cfg.brightness).clamp(0.0, 255.0) as u8;
            }
        }

        // teclado con firmware Lumen: misma iluminación, tecla por tecla
        if let Some(k) = kb.as_ref().filter(|k| k.is_lumen()) {
            if cfg.kb_sync {
                let have = cfg.effect == Effect::Screen && sampler_ok;
                let ka = if cfg.effect == Effect::Screen { alpha } else { 1.0 };
                let mut out_kb = Vec::with_capacity(k.leds.len());
                // Los LEDs del teclado no corrigen gamma (el mouse sí): un 25 % lineal
                // se ve casi al máximo. Aplicamos el brillo en escala perceptual.
                let kb_bright = cfg.brightness.clamp(0.0, 1.0).powf(2.2);
                for (i, &(x, y)) in k.leds.iter().enumerate() {
                    let u = x as f32 / 224.0;
                    let v = y as f32 / 64.0;
                    let tgt = match cfg.effect {
                        Effect::Screen if have => vivid(sampler.spot(u, v), cfg.boost),
                        Effect::Screen => kb_cur[i],
                        Effect::Wave => hsv(t * spd * 0.15 + u * 0.36, 1.0, 1.0),
                        _ => target[1],
                    };
                    let c = &mut kb_cur[i];
                    let mut o = [0u8; 3];
                    for j in 0..3 {
                        c[j] += (tgt[j] - c[j]) * ka;
                        o[j] = (c[j] * kb_bright).clamp(0.0, 255.0) as u8;
                    }
                    out_kb.push(o);
                }
                if out_kb != kb_last || kb_last_t.elapsed() > Duration::from_millis(1000) {
                    if k.stream(&out_kb) {
                        state.lock().unwrap().kb_live = k.leds.iter().copied().zip(out_kb.iter().copied()).collect();
                        kb_last = out_kb;
                        kb_last_t = Instant::now();
                        kb_streaming = true;
                    }
                }
            } else if kb_streaming {
                k.stop_stream();
                kb_streaming = false;
                kb_last.clear();
            }
        }
        {
            let mut st = state.lock().unwrap();
            if st.kb_streaming != kb_streaming {
                st.kb_streaming = kb_streaming;
                if let Some(c) = &st.ctx {
                    c.request_repaint();
                }
            }
        }

        let mut lost = false;
        if let Some(m) = &mouse {
            if out != last_sent || last_send_t.elapsed() > Duration::from_secs(2) {
                if m.set_zones(&out).is_err() {
                    lost = true;
                } else {
                    last_sent = out;
                    last_send_t = Instant::now();
                }
            }
        }
        if lost {
            mouse = None;
            let mut st = state.lock().unwrap();
            st.connected = false;
            if let Some(c) = &st.ctx {
                c.request_repaint();
            }
        }
        {
            let mut st = state.lock().unwrap();
            if st.colors != out {
                st.colors = out;
            }
        }
        if dbg && dbg_t.elapsed() > Duration::from_secs(1) {
            dbg_t = Instant::now();
            eprintln!("[lumen] effect={:?} grab={} mouse={} lost={} out={:?} kb={} kb_lumen={} kb_sync={} streaming={} tick={:?}",
                cfg.effect, sampler_ok, mouse.is_some(), lost, out, kb.is_some(), kb.as_ref().map_or(false, |k| k.is_lumen()), cfg.kb_sync, kb_streaming, tick.elapsed());
        }
        let el = tick.elapsed();
        if el < frame {
            std::thread::sleep(frame - el);
        }
    }
}

#[allow(dead_code)]
pub fn channel() -> (Sender<Cmd>, Receiver<Cmd>) {
    std::sync::mpsc::channel()
}
