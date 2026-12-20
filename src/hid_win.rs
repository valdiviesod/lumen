//! Acceso HID nativo de Windows (sin dependencias C).
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::IO::*;

pub struct HidDevice {
    handle: HANDLE,
    ev_r: HANDLE,
    ev_w: HANDLE,
}

unsafe impl Send for HidDevice {}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Busca la interfaz HID con VID/PID y usage page/usage dados; devuelve su ruta.
pub fn find(vid: u16, pid: u16, usage_page: u16, usage: u16) -> Option<Vec<u16>> {
    unsafe {
        let mut guid = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set as isize == -1 {
            return None;
        }
        let mut idx = 0;
        let mut found = None;
        loop {
            let mut ifd: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            ifd.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, null(), &guid, idx, &mut ifd) == 0 {
                break;
            }
            idx += 1;
            let mut need = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &ifd, null_mut(), 0, &mut need, null_mut());
            let mut buf = vec![0u8; need as usize + 8];
            let det = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*det).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &ifd, det, need, null_mut(), null_mut()) == 0 {
                continue;
            }
            let p = std::ptr::addr_of!((*det).DevicePath) as *const u16;
            let mut len = 0;
            while *p.add(len) != 0 {
                len += 1;
            }
            let mut path: Vec<u16> = std::slice::from_raw_parts(p, len).to_vec();
            path.push(0);
            let h = CreateFileW(path.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
            if h == INVALID_HANDLE_VALUE {
                continue;
            }
            let mut attr: HIDD_ATTRIBUTES = std::mem::zeroed();
            attr.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
            let mut ok = false;
            if HidD_GetAttributes(h, &mut attr) != 0 && attr.VendorID == vid && attr.ProductID == pid {
                let mut pre: PHIDP_PREPARSED_DATA = 0;
                if HidD_GetPreparsedData(h, &mut pre) != 0 {
                    let mut caps: HIDP_CAPS = std::mem::zeroed();
                    if HidP_GetCaps(pre, &mut caps) == HIDP_STATUS_SUCCESS {
                        ok = caps.UsagePage == usage_page && caps.Usage == usage;
                    }
                    HidD_FreePreparsedData(pre);
                }
            }
            CloseHandle(h);
            if ok {
                found = Some(path);
                break;
            }
        }
        SetupDiDestroyDeviceInfoList(set);
        found
    }
}

impl HidDevice {
    pub fn open(path: &[u16]) -> Option<Self> {
        unsafe {
            let h = CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            );
            if h == INVALID_HANDLE_VALUE {
                return None;
            }
            Some(HidDevice {
                handle: h,
                ev_r: CreateEventW(null(), 1, 0, null()),
                ev_w: CreateEventW(null(), 1, 0, null()),
            })
        }
    }

    pub fn open_first(vid: u16, pid: u16, page: u16, usage: u16) -> Option<Self> {
        let _ = wide("");
        find(vid, pid, page, usage).and_then(|p| Self::open(&p))
    }

    pub fn write(&self, data: &[u8]) -> bool {
        unsafe {
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.ev_w;
            ResetEvent(self.ev_w);
            let mut n = 0u32;
            let r = WriteFile(self.handle, data.as_ptr(), data.len() as u32, &mut n, &mut ov);
            if r == 0 && GetLastError() != ERROR_IO_PENDING {
                return false;
            }
            if WaitForSingleObject(self.ev_w, 1000) != WAIT_OBJECT_0 {
                CancelIo(self.handle);
                return false;
            }
            GetOverlappedResult(self.handle, &ov, &mut n, 0) != 0
        }
    }

    /// Lee un reporte (hasta `buf.len()` bytes). Devuelve bytes leídos, 0 si expira.
    pub fn read(&self, buf: &mut [u8], timeout_ms: u32) -> Result<usize, ()> {
        unsafe {
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.ev_r;
            ResetEvent(self.ev_r);
            let mut n = 0u32;
            let r = ReadFile(self.handle, buf.as_mut_ptr(), buf.len() as u32, &mut n, &mut ov);
            if r == 0 {
                let e = GetLastError();
                if e != ERROR_IO_PENDING {
                    return Err(());
                }
                if WaitForSingleObject(self.ev_r, timeout_ms) != WAIT_OBJECT_0 {
                    CancelIo(self.handle);
                    GetOverlappedResult(self.handle, &ov, &mut n, 1);
                    return Ok(0);
                }
            }
            if GetOverlappedResult(self.handle, &ov, &mut n, 0) == 0 {
                return Err(());
            }
            Ok(n as usize)
        }
    }
}

impl Drop for HidDevice {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
            CloseHandle(self.ev_r);
            CloseHandle(self.ev_w);
        }
    }
}
