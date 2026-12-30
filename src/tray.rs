//! The icon next to the clock and its menu.

use crate::admin;
use crate::win::*;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "ScreenHop";
static ON: AtomicBool = AtomicBool::new(true);
static CREATED: AtomicU32 = AtomicU32::new(0);

pub fn buttons_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Sent when Explorer restarts, which drops all tray icons.
pub fn taskbar_created() -> u32 {
    CREATED.load(Ordering::Relaxed)
}

fn data(h: HWND) -> NOTIFYICONDATAW {
    unsafe {
        let mut d: NOTIFYICONDATAW = std::mem::zeroed();
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = h;
        d.uID = 1;
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = crate::MSG_TRAY;
        let (w, t) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        d.hIcon = LoadImageW(GetModuleHandleW(null()), 1 as _, IMAGE_ICON, w, t, LR_SHARED) as HICON;
        for (to, from) in d.szTip.iter_mut().zip(wide(NAME)) {
            *to = from;
        }
        d
    }
}

pub fn add(h: HWND) {
    unsafe {
        CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);
        // In administrator mode Windows would hold back messages from the taskbar.
        for m in [taskbar_created(), crate::MSG_TRAY] {
            ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, null_mut());
        }
        Shell_NotifyIconW(NIM_ADD, &data(h));
    }
}

pub fn remove(h: HWND) {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data(h)) };
}

fn command() -> String {
    format!("\"{}\"", std::env::current_exe().unwrap_or_default().display())
}

const OWN: &str = r"Software\ScreenHop";

fn read(key: &str, name: &str) -> Option<String> {
    unsafe {
        let mut b = [0u16; 1024];
        let mut n = size_of_val(&b) as u32;
        let ok = RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n);
        (ok == 0).then(|| String::from_utf16_lossy(&b).trim_end_matches('\0').to_string())
    }
}

fn write(key: &str, name: &str, value: &str) {
    let v = wide(value);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2) };
}

/// Where the user keeps the program, for going back from administrator mode.
pub fn remember_home(exe: &str) {
    write(OWN, "Home", exe);
}
pub fn home() -> Option<String> {
    read(OWN, "Home")
}

pub fn in_run_key() -> bool {
    read(RUN, NAME).is_some()
}
pub fn set_run_key(exe: Option<&str>) {
    match exe {
        Some(exe) => write(RUN, NAME, &format!("\"{exe}\"")),
        None => unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr());
        },
    }
}

fn starts_with_windows() -> bool {
    read(RUN, NAME).is_some_and(|v| v.eq_ignore_ascii_case(&command()))
}

pub fn set_startup(on: bool) {
    set_run_key(on.then(|| std::env::current_exe().unwrap_or_default().display().to_string()).as_deref());
}

pub fn menu(h: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        let task = admin::starts_with_windows(); // only in administrator mode
        let startup = task.unwrap_or_else(starts_with_windows);
        let tick = |on: bool| MF_STRING | if on { MF_CHECKED } else { 0 };
        AppendMenuW(m, tick(buttons_on()), 1, wide("Show buttons").as_ptr());
        AppendMenuW(m, tick(startup), 2, wide("Start with Windows").as_ptr());
        AppendMenuW(m, tick(task.is_some()), 4, wide("Also work on administrator windows").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, 3, wide("Exit").as_ptr());
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(h); // or the menu would stay open after a click elsewhere
        let pick = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
        PostMessageW(h, WM_NULL, 0, 0);
        DestroyMenu(m);
        match pick {
            1 => {
                ON.fetch_xor(true, Ordering::Relaxed);
            }
            2 if task.is_some() => {
                admin::write_task(!startup);
            }
            2 => set_startup(!startup),
            4 if task.is_some() => {
                admin::turn_off();
                DestroyWindow(h);
            }
            4 => admin::ask_to_turn_on(),
            3 => {
                DestroyWindow(h);
            }
            _ => {}
        }
    }
}
