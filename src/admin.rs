//! Administrator mode, so windows that run as administrator get a working button too.
//!
//! Windows only lets a program move such windows when it runs as administrator itself. Turning the
//! mode on asks once (UAC) and creates a scheduled task that starts ScreenHop that way from then on.
//! The task never runs the file the user downloaded: it runs a copy in Program Files, where only
//! administrators can change files. Otherwise any program could swap the file and gain full rights.

use crate::tray;
use crate::win::*;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TASK: &str = "ScreenHop";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

unsafe fn from_wide(p: *const u16) -> String {
    let n = (0..).take_while(|&i| *p.add(i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

// Both folders are asked from Windows: environment variables can be changed by any program.
fn system(tool: &str) -> PathBuf {
    let mut b = [0u16; 300];
    unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 300) };
    PathBuf::from(unsafe { from_wide(b.as_ptr()) }).join(tool)
}

fn folder() -> Option<PathBuf> {
    unsafe {
        let mut p = null_mut();
        let ok = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, null_mut(), &mut p);
        let dir = (ok == 0).then(|| PathBuf::from(from_wide(p)).join("ScreenHop"));
        CoTaskMemFree(p as _);
        dir
    }
}

fn copy() -> Option<PathBuf> {
    folder().map(|d| d.join("ScreenHop.exe"))
}

fn schtasks(args: &[&str]) -> Option<String> {
    let o = Command::new(system("schtasks.exe")).args(args).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Is administrator mode on?
pub fn is_on() -> bool {
    schtasks(&["/query", "/tn", TASK]).is_some()
}

/// Does the task start by itself at sign-in? None when administrator mode is off.
pub fn starts_with_windows() -> Option<bool> {
    let xml = schtasks(&["/query", "/tn", TASK, "/xml"])?;
    let trigger = xml.split("<LogonTrigger>").nth(1)?.split("</LogonTrigger>").next()?.to_string();
    Some(!trigger.contains("<Enabled>false</Enabled>"))
}

fn my_sid() -> Option<String> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut b = [0u64; 32];
        let mut n = 0;
        let ok = GetTokenInformation(token, TokenUser, b.as_mut_ptr() as _, size_of_val(&b) as u32, &mut n);
        CloseHandle(token);
        let mut s = null_mut();
        if ok == 0 || ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s) == 0 {
            return None;
        }
        let sid = from_wide(s);
        LocalFree(s as _);
        Some(sid)
    }
}

pub fn write_task(at_sign_in: bool) -> bool {
    let (Some(dir), Some(exe), Some(sid)) = (folder(), copy(), my_sid()) else { return false };
    let exe = exe.display().to_string().replace('&', "&amp;");
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts ScreenHop as administrator, so its button also works on administrator windows.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>{at_sign_in}</Enabled><UserId>{sid}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{exe}"</Command></Exec></Actions>
</Task>"#
    );
    let file = dir.join("task.xml");
    let bytes: Vec<u8> = [0xFEFFu16].into_iter().chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    if std::fs::write(&file, bytes).is_err() {
        return false;
    }
    let ok = schtasks(&["/create", "/f", "/tn", TASK, "/xml", &file.display().to_string()]).is_some();
    let _ = std::fs::remove_file(&file);
    ok
}

/// Opens this program again as administrator to do the change. Windows asks the user first.
pub fn ask_to_turn_on() {
    let Some(sid) = my_sid() else { return };
    let exe = std::env::current_exe().unwrap_or_default().display().to_string();
    unsafe {
        let args = wide(&format!("--admin-on {sid}"));
        ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe).as_ptr(), args.as_ptr(), null(), SW_SHOWNORMAL);
    }
}

fn close_running() {
    unsafe {
        let w = FindWindowW(wide(crate::CLASS).as_ptr(), null());
        if w.is_null() {
            return;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        PostMessageW(w, WM_CLOSE, 0, 0);
        if p.is_null() {
            std::thread::sleep(Duration::from_secs(2));
        } else {
            WaitForSingleObject(p, 5000);
            CloseHandle(p);
        }
    }
}

/// The old file can stay locked for a moment after its program is gone (virus scanners look at it).
fn put_in_place(from: &std::path::Path, to: &std::path::Path) -> bool {
    (0..20).any(|i| {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(250));
        }
        std::fs::copy(from, to).is_ok()
    })
}

/// Starts a program with the user's normal rights, also from an administrator one.
fn open_normally(exe: &str) {
    if std::path::Path::new(exe).is_file() {
        let explorer = system("").parent().map(|windows| windows.join("explorer.exe"));
        let _ = Command::new(explorer.unwrap_or_default()).arg(exe).spawn();
    }
}

/// Runs as administrator, started by `ask_to_turn_on`.
pub fn turn_on(asked_by: Option<String>) {
    let me = std::env::current_exe().unwrap_or_default();
    let say = |text: &str| unsafe {
        MessageBoxW(null_mut(), wide(text).as_ptr(), wide("ScreenHop").as_ptr(), MB_ICONWARNING | MB_SETFOREGROUND);
    };
    if !is_elevated() {
        return say("This needs administrator rights.");
    }
    if asked_by.is_some() && asked_by != my_sid() {
        return say("This works only when your own Windows account is an administrator.");
    }
    let (Some(dir), Some(copy)) = (folder(), copy()) else { return };
    let was_on = is_on();
    let startup = starts_with_windows().unwrap_or_else(tray::in_run_key);
    close_running();
    let copied = me == copy || (std::fs::create_dir_all(&dir).is_ok() && put_in_place(&me, &copy));
    if !copied || !write_task(startup) {
        // Back to what was running before; the message waits for the user, so start it first.
        if was_on {
            schtasks(&["/run", "/tn", TASK]);
        } else {
            open_normally(&me.display().to_string());
        }
        return say("Administrator mode could not be set up. ScreenHop keeps working as before.");
    }
    if me != copy {
        tray::remember_home(&me.display().to_string());
    }
    tray::set_run_key(None);
    schtasks(&["/run", "/tn", TASK]);
}

/// Back to a normal program. Called by the administrator copy itself, which then exits.
pub fn turn_off() {
    let startup = starts_with_windows().unwrap_or(false);
    if schtasks(&["/delete", "/f", "/tn", TASK]).is_none() {
        return;
    }
    let home = tray::home();
    if let Some(home) = &home {
        if startup {
            tray::set_run_key(Some(home));
        }
        open_normally(home);
    }
    // A running program cannot delete its own file, so that is left to a command that waits a little.
    if let (Some(dir), Some(copy)) = (folder(), copy()) {
        if std::env::current_exe().is_ok_and(|me| me == copy) {
            let line = format!(
                "/d /c \"\"{}\" -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"\"",
                system("ping.exe").display(), copy.display(), dir.display()
            );
            let _ = Command::new(system("cmd.exe")).raw_arg(line).current_dir(system("")).creation_flags(CREATE_NO_WINDOW).spawn();
        }
    }
}

/// The downloaded file was opened while administrator mode is on: hand over to the task.
/// Returns false when this copy should just run normally.
pub fn hand_over() -> bool {
    if is_elevated() || !is_on() {
        return false;
    }
    let me = std::env::current_exe().and_then(std::fs::read).ok();
    let installed = copy().and_then(|c| std::fs::read(c).ok());
    if me.is_some() && me == installed {
        schtasks(&["/run", "/tn", TASK]);
    } else {
        ask_to_turn_on(); // another version: put it in place of the installed one
    }
    true
}

/// `ScreenHop.exe --admin-off`, run as administrator.
pub fn turn_off_from_outside() {
    if is_elevated() && is_on() {
        close_running();
        turn_off();
    }
}
