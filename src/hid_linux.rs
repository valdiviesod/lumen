//! Acceso HID en Linux vía hidraw (/dev/hidrawN), sin dependencias C.
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

pub struct HidDevice {
    file: File,
    /// El dispositivo usa report IDs: hidraw los incluye en la lectura.
    numbered: bool,
}

/// Primer Usage Page / Usage de nivel superior y si hay report IDs.
fn parse_descriptor(d: &[u8]) -> (u16, u16, bool) {
    let (mut page, mut usage, mut numbered) = (None, None, false);
    let mut i = 0;
    let mut collections = 0;
    while i < d.len() {
        let b = d[i];
        if b == 0xFE {
            // item largo
            let n = *d.get(i + 1).unwrap_or(&0) as usize;
            i += 3 + n;
            continue;
        }
        let size = match b & 3 { 3 => 4, s => s as usize };
        let mut v = 0u32;
        for k in 0..size {
            v |= (*d.get(i + 1 + k).unwrap_or(&0) as u32) << (8 * k);
        }
        match b & 0xFC {
            0x04 if page.is_none() => page = Some(v as u16),
            0x08 if usage.is_none() && collections == 0 => usage = Some(v as u16),
            0xA0 => collections += 1,
            0x84 => numbered = true,
            _ => {}
        }
        i += 1 + size;
    }
    (page.unwrap_or(0), usage.unwrap_or(0), numbered)
}

fn hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).unwrap_or(0)
}

/// Busca la interfaz hidraw con VID/PID y usage page/usage dados.
pub fn find(vid: u16, pid: u16, usage_page: u16, usage: u16) -> Option<(PathBuf, bool)> {
    let mut entries: Vec<_> = std::fs::read_dir("/sys/class/hidraw").ok()?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let sys = e.path().join("device");
        let Ok(uev) = std::fs::read_to_string(sys.join("uevent")) else { continue };
        let Some(id) = uev.lines().find_map(|l| l.strip_prefix("HID_ID=")) else { continue };
        let p: Vec<&str> = id.split(':').collect();
        if p.len() != 3 || hex(p[1]) != vid as u32 || hex(p[2]) != pid as u32 {
            continue;
        }
        let Ok(desc) = std::fs::read(sys.join("report_descriptor")) else { continue };
        let (pg, us, numbered) = parse_descriptor(&desc);
        if pg == usage_page && us == usage {
            return Some((Path::new("/dev").join(e.file_name()), numbered));
        }
    }
    None
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}
extern "C" {
    fn poll(fds: *mut PollFd, n: u64, timeout: i32) -> i32;
}

impl HidDevice {
    pub fn open(path: &Path, numbered: bool) -> Option<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path).ok()?;
        Some(HidDevice { file, numbered })
    }

    pub fn open_first(vid: u16, pid: u16, page: u16, usage: u16) -> Option<Self> {
        find(vid, pid, page, usage).and_then(|(p, n)| Self::open(&p, n))
    }

    /// `data[0]` es el report ID (0 si no hay), como en Windows.
    pub fn write(&self, data: &[u8]) -> bool {
        (&self.file).write(data).map(|n| n > 0).unwrap_or(false)
    }

    /// Lee un reporte; `buf[0]` es siempre el report ID (0 si no hay). 0 si expira.
    pub fn read(&self, buf: &mut [u8], timeout_ms: u32) -> Result<usize, ()> {
        let mut p = PollFd { fd: self.file.as_raw_fd(), events: 1, revents: 0 };
        let r = unsafe { poll(&mut p, 1, timeout_ms as i32) };
        if r < 0 {
            return Err(());
        }
        if r == 0 {
            return Ok(0);
        }
        if p.revents & 1 == 0 {
            return Err(());
        }
        if self.numbered {
            (&self.file).read(buf).map_err(|_| ())
        } else {
            buf[0] = 0;
            (&self.file).read(&mut buf[1..]).map(|n| n + 1).map_err(|_| ())
        }
    }
}
