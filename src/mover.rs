//! Sends a window to the next screen without changing how it looks:
//! maximized stays maximized, snapped stays snapped, normal keeps its size and place.

use crate::win::*;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy)]
struct Screen {
    handle: HMONITOR,
    work: RECT,
    dpi: i32,
}

fn screens() -> Vec<Screen> {
    let mut all: Vec<Screen> = monitors()
        .into_iter()
        .map(|handle| {
            let (mut dx, mut dy) = (96, 96);
            unsafe { GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            Screen { handle, work: monitor_info(handle).rcWork, dpi: dx as i32 }
        })
        .collect();
    all.sort_by_key(|s| (s.work.left, s.work.top));
    all
}

/// Same distance from the edges when both screens match, same proportion when they do not.
fn map_axis(pos: i32, len: i32, a0: i32, a_len: i32, b0: i32, b_len: i32) -> i32 {
    if a_len == b_len {
        return b0 + pos - a0;
    }
    let (free_a, free_b) = (a_len - len, b_len - len);
    if free_a <= 0 || free_b <= 0 {
        return b0;
    }
    b0 + ((pos - a0).clamp(0, free_a) as i64 * free_b as i64 / free_a as i64) as i32
}

fn map_normal(r: RECT, from: &Screen, to: &Screen) -> RECT {
    let (a, b) = (from.work, to.work);
    let mut w = r.right - r.left;
    let mut h = r.bottom - r.top;
    if from.dpi != to.dpi {
        w = w * to.dpi / from.dpi;
        h = h * to.dpi / from.dpi;
    }
    // Only shrink when it fitted before and would not fit now.
    if width(&r) <= width(&a) {
        w = w.min(width(&b));
    }
    if height(&r) <= height(&a) {
        h = h.min(height(&b));
    }
    let x = map_axis(r.left, w, a.left, width(&a), b.left, width(&b));
    let y = map_axis(r.top, h, a.top, height(&a), b.top, height(&b));
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

/// Snapped windows are mapped edge by edge, so a left half stays a left half.
fn map_snapped(hwnd: HWND, r: RECT, from: &Screen, to: &Screen) -> RECT {
    let f = frame(hwnd);
    let (a, b) = (from.work, to.work);
    let sx = |v: i32| b.left + ((v - a.left) as f64 * width(&b) as f64 / width(&a) as f64).round() as i32;
    let sy = |v: i32| b.top + ((v - a.top) as f64 * height(&b) as f64 / height(&a) as f64).round() as i32;
    let inset = |v: i32| v * to.dpi / from.dpi;
    RECT {
        left: sx(f.left) - inset(f.left - r.left),
        top: sy(f.top) - inset(f.top - r.top),
        right: sx(f.right) + inset(r.right - f.right),
        bottom: sy(f.bottom) + inset(r.bottom - f.bottom),
    }
}

fn place(hwnd: HWND, r: RECT, twice: bool) {
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
    unsafe {
        SetWindowPos(hwnd, null_mut(), r.left, r.top, width(&r), height(&r), flags);
        if twice {
            // The first move changes the window's scale and some apps resize themselves then.
            SetWindowPos(hwnd, null_mut(), r.left, r.top, width(&r), height(&r), flags);
        }
    }
}

fn move_maximized(hwnd: HWND, from: &Screen, to: &Screen) {
    unsafe {
        let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
        wp.length = size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd, &mut wp) == 0 {
            return;
        }
        // The saved "normal" rectangle is relative to the main screen's work area.
        let main = monitor_info(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY));
        let (ox, oy) = (main.rcWork.left - main.rcMonitor.left, main.rcWork.top - main.rcMonitor.top);
        let mut normal = wp.rcNormalPosition;
        OffsetRect(&mut normal, ox, oy);
        // It can already belong to another screen; map it from wherever it is.
        let home = MonitorFromRect(&normal, MONITOR_DEFAULTTONEAREST);
        let all = screens();
        let home = all.iter().find(|s| s.handle == home).copied().unwrap_or(*from);
        let mut target = map_normal(normal, &home, to);
        OffsetRect(&mut target, -ox, -oy);

        // WinForms programs remember the restore position themselves and ignore the one set below,
        // so those are restored, moved and maximized again.
        let remembers = class_name(hwnd).starts_with("WindowsForms");

        // Slide the maximized window over as it is, so nothing flashes.
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let (a, b) = (from.work, to.work);
        let slid = RECT {
            left: b.left + (r.left - a.left),
            top: b.top + (r.top - a.top),
            right: b.right + (r.right - a.right),
            bottom: b.bottom + (r.bottom - a.bottom),
        };
        if !remembers {
            place(hwnd, slid, from.dpi != to.dpi);
            wp.rcNormalPosition = target;
            wp.showCmd = SW_SHOWMAXIMIZED as u32;
            wp.flags = 0;
            SetWindowPlacement(hwnd, &wp);
        }

        let landed = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) == to.handle;
        if !landed || IsZoomed(hwnd) == 0 {
            ShowWindow(hwnd, SW_RESTORE);
            OffsetRect(&mut target, ox, oy);
            place(hwnd, target, from.dpi != to.dpi);
            ShowWindow(hwnd, SW_MAXIMIZE);
        }
    }
}

fn move_one(hwnd: HWND, from: &Screen, to: &Screen) {
    unsafe {
        if IsZoomed(hwnd) != 0 {
            return move_maximized(hwnd, from, to);
        }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let r = if is_snapped(hwnd) { map_snapped(hwnd, r, from, to) } else { map_normal(r, from, to) };
        place(hwnd, r, from.dpi != to.dpi);
    }
}

/// Dialogs and floating panels that belong to the window and sit on the same screen.
fn companions(hwnd: HWND, screen: HMONITOR) -> Vec<HWND> {
    top_windows()
        .into_iter()
        .filter(|&w| unsafe {
            if w == hwnd || IsWindowVisible(w) == 0 || IsIconic(w) != 0 || is_cloaked(w) {
                return false;
            }
            let mut owner = GetWindow(w, GW_OWNER);
            let mut depth = 0;
            while !owner.is_null() && owner != hwnd && depth < 8 {
                owner = GetWindow(owner, GW_OWNER);
                depth += 1;
            }
            owner == hwnd && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == screen
        })
        .collect()
}

pub fn send_to_next_screen(hwnd: HWND) {
    unsafe {
        if IsWindow(hwnd) == 0 || IsHungAppWindow(hwnd) != 0 {
            return;
        }
        let all = screens();
        let here = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let Some(i) = all.iter().position(|s| s.handle == here) else { return };
        if all.len() < 2 {
            return;
        }
        let (from, to) = (all[i], all[(i + 1) % all.len()]);
        let with = companions(hwnd, here);
        move_one(hwnd, &from, &to);
        for w in with {
            // Some panels follow their owner by themselves.
            if IsHungAppWindow(w) == 0 && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == here {
                move_one(w, &from, &to);
            }
        }
        let front = GetLastActivePopup(hwnd);
        SetForegroundWindow(if front.is_null() { hwnd } else { front });
    }
}
