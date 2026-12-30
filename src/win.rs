//! Small wrappers around the Windows calls used in more than one place.

use std::ptr::{null, null_mut};
use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn width(r: &RECT) -> i32 {
    r.right - r.left
}
pub fn height(r: &RECT) -> i32 {
    r.bottom - r.top
}

pub fn monitors() -> Vec<HMONITOR> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        (*(list as *mut Vec<HMONITOR>)).push(m);
        1
    }
    let mut v: Vec<HMONITOR> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(add), &mut v as *mut _ as LPARAM) };
    v
}

pub fn monitor_info(m: HMONITOR) -> MONITORINFO {
    unsafe {
        let mut i: MONITORINFO = std::mem::zeroed();
        i.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(m, &mut i);
        i
    }
}

/// Every top level window, front to back.
pub fn top_windows() -> Vec<HWND> {
    unsafe extern "system" fn add(h: HWND, list: LPARAM) -> BOOL {
        (*(list as *mut Vec<HWND>)).push(h);
        1
    }
    let mut v: Vec<HWND> = Vec::with_capacity(256);
    unsafe { EnumWindows(Some(add), &mut v as *mut _ as LPARAM) };
    v
}

/// The part of the window the eye sees (without the invisible resize border).
pub fn frame(hwnd: HWND) -> RECT {
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        let ok = DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as _, &mut r as *mut _ as _, size_of::<RECT>() as u32);
        if ok != 0 || width(&r) <= 0 {
            GetWindowRect(hwnd, &mut r);
        }
        r
    }
}

pub fn is_cloaked(hwnd: HWND) -> bool {
    let mut c = 0u32;
    unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as _, &mut c as *mut _ as _, 4) };
    c != 0
}

/// Windows has no import library entry for this one.
pub fn is_snapped(hwnd: HWND) -> bool {
    unsafe {
        let user = GetModuleHandleW(wide("user32.dll").as_ptr());
        match GetProcAddress(user, c"IsWindowArranged".as_ptr() as _) {
            Some(f) => {
                let f: unsafe extern "system" fn(HWND) -> BOOL = std::mem::transmute(f);
                f(hwnd) != 0
            }
            None => false,
        }
    }
}

pub fn class_name(hwnd: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, b.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

unsafe fn elevated(process: HANDLE) -> Option<bool> {
    let mut token = null_mut();
    if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
        return None;
    }
    let (mut e, mut n) = (TOKEN_ELEVATION { TokenIsElevated: 0 }, 0);
    let ok = GetTokenInformation(token, TokenElevation, &mut e as *mut _ as _, 4, &mut n);
    CloseHandle(token);
    (ok != 0).then_some(e.TokenIsElevated != 0)
}

/// Is ScreenHop itself running as administrator?
pub fn is_elevated() -> bool {
    unsafe { elevated(GetCurrentProcess()) == Some(true) }
}

/// Windows run as administrator cannot be moved by a normal program.
pub fn is_out_of_reach(hwnd: HWND) -> bool {
    unsafe {
        if is_elevated() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return true;
        }
        let e = elevated(p);
        CloseHandle(p);
        // An elevated program's token cannot be opened from here either.
        e.unwrap_or(true)
    }
}
