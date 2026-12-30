//! Finds a free place for the button on a title bar.
//!
//! The window itself is asked what is under each point (WM_NCHITTEST). That is how Windows knows
//! where a title bar can be dragged, so it also works for apps that draw their own title bar, and
//! the button never lands on a tab or on one of the app's own buttons.

use crate::button::Slot;
use crate::win::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn ask(hwnd: HWND, x: i32, y: i32) -> Option<u32> {
    let at = ((y as u16 as u32) << 16 | x as u16 as u32) as i32 as LPARAM;
    let mut hit = 0usize;
    let ok = unsafe { SendMessageTimeoutW(hwnd, WM_NCHITTEST, 0, at, SMTO_ABORTIFHUNG | SMTO_BLOCK, 60, &mut hit) };
    (ok != 0).then_some(hit as u32)
}

fn is_bar(hit: u32) -> bool {
    hit == HTCAPTION
}
fn is_control(hit: u32) -> bool {
    matches!(hit, HTMINBUTTON | HTMAXBUTTON | HTCLOSE | HTHELP)
}

/// Another program's small button (DisplayFusion, for example) already sitting at this point.
fn is_taken(hwnd: HWND, x: i32, y: i32) -> bool {
    unsafe {
        let h = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
        if h.is_null() || h == hwnd || class_name(h) == crate::button::CLASS {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        height(&r) < 70 && width(&r) < 300
    }
}

/// Is the place still free (a new browser tab may have grown into it)?
pub fn still_free(hwnd: HWND, s: Slot) -> bool {
    if s.by_eye {
        return true; // looked at again when the window comes to the front or changes size
    }
    let f = frame(hwnd);
    let y = f.top + s.from_top + s.h / 2;
    [2, s.w / 2, s.w - 3].iter().all(|dx| match ask(hwnd, f.right - s.from_right + dx, y) {
        Some(hit) => is_bar(hit),
        None => true,
    })
}

/// Left edge of minimize / maximize / close as Windows itself draws them.
fn system_buttons(hwnd: HWND, f: &RECT, dpi: i32) -> Option<i32> {
    unsafe {
        let (mut b, mut r): (RECT, RECT) = std::mem::zeroed();
        let ok = DwmGetWindowAttribute(hwnd, DWMWA_CAPTION_BUTTON_BOUNDS as _, &mut b as *mut _ as _, size_of::<RECT>() as u32);
        GetWindowRect(hwnd, &mut r);
        let left = r.left + b.left;
        let wide_enough = width(&b) >= 30 * dpi / 96 && width(&b) <= 260 * dpi / 96;
        (ok == 0 && wide_enough && left > f.left && left < f.right).then_some(left)
    }
}

pub fn find(hwnd: HWND, before: Option<Slot>) -> Option<Slot> {
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as i32;
    let px = |v: i32| v * dpi / 96;
    let f = frame(hwnd);
    let (w, h) = (px(36), px(28));
    if width(&f) < px(200) || height(&f) < px(60) {
        return None;
    }
    let y = f.top + px(14);
    let step = px(4).max(2);
    let far = f.left + px(60);
    let system = system_buttons(hwnd, &f, dpi);

    let mut controls_left = None;
    let mut any_bar = false;
    let mut run = 0;
    let mut found = None;
    let mut x = system.unwrap_or(f.right - px(3));
    while x > far {
        let Some(hit) = ask(hwnd, x, y) else { break };
        any_bar |= is_bar(hit);
        if is_control(hit) {
            controls_left = Some(x);
            run = 0;
        } else if is_bar(hit) && !is_taken(hwnd, x, y) {
            run += step;
            if run >= w + step {
                found = Some(x);
                break;
            }
        } else {
            run = 0;
        }
        x -= step;
    }

    // Some apps say "content" everywhere. Look at the picture of the window instead.
    if controls_left.is_none() && !any_bar {
        let topmost = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST != 0;
        if topmost || width(&f) < px(400) || height(&f) < px(240) {
            return None; // a notification or a splash screen
        }
        let edge = system.unwrap_or(f.right - px(138));
        if let Some(s) = crate::eye::find(hwnd, &f, edge, dpi, before) {
            return Some(s);
        }
    }

    // Middle of the bar where the button goes: match the app's own buttons when it has them.
    let span = |x: i32, good: fn(u32) -> bool| {
        let mut b = y;
        while b < y + px(50) && ask(hwnd, x, b + 2).is_some_and(good) {
            b += 2;
        }
        b - f.top + 1
    };
    let own = controls_left.or(system.map(|s| s + px(20))).map_or(0, |c| span(c, is_control));
    let tall = match found {
        _ if own >= px(28) => own,
        Some(x) => span(x + w / 2, is_bar),
        None => px(30),
    };
    // With no free room, next to the app's own buttons is still better than nothing.
    let left = found.unwrap_or(controls_left.or(system).unwrap_or(f.right - px(138)) - w);
    let h = h.min(tall.max(px(20)));
    Some(Slot { from_right: f.right - left, from_top: ((tall - h) / 2).max(0), w, h, by_eye: false, guess: found.is_none() })
}
