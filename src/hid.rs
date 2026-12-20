#[cfg(windows)]
#[path = "hid_win.rs"]
mod imp;
#[cfg(target_os = "linux")]
#[path = "hid_linux.rs"]
mod imp;
pub use imp::HidDevice;
