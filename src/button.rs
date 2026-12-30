//! One small see-through window that carries the mark and sits on a title bar.

use crate::glyph::glyph_pixel;
use crate::win::*;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "ScreenHopButton";

/// Where the button goes, measured from the window's visible top right corner.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Slot {
    pub from_right: i32,
    pub from_top: i32,
    pub w: i32,
    pub h: i32,
    /// Found by looking at the window, not by asking it.
    pub by_eye: bool,
    /// Nothing certain was found (yet); this is just the usual place.
    pub guess: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Look {
    w: i32,
    h: i32,
    dpi: i32,
    light_bar: bool,
    hover: bool,
    down: bool,
}

pub struct Button {
    pub hwnd: HWND,
    pub slot: Option<Slot>,
    /// Size of the window (and maximized or not) the slot was worked out for.
    pub fits: (i32, i32, bool),
    pub light_bar: bool,
    pub hover: bool,
    pub down: bool,
    pub shown: bool,
    pub tries: u8,
    drawn: Option<Look>,
}

impl Button {
    pub fn new(target: HWND) -> Button {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                wide(CLASS).as_ptr(),
                null(),
                WS_POPUP,
                0, 0, 1, 1,
                null_mut(), null_mut(), null_mut(), null(),
            );
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, target as isize);
            Button {
                hwnd,
                slot: None,
                fits: (0, 0, false),
                light_bar: false,
                hover: false,
                down: false,
                shown: false,
                tries: 0,
                drawn: None,
            }
        }
    }

    pub fn hide(&mut self) {
        if self.shown {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
            self.hover = false;
            self.down = false;
        }
    }

    /// Puts the button on its title bar, right in front of `target` and behind whatever covers it.
    pub fn follow(&mut self, target: HWND) {
        let Some(s) = self.slot else { return self.hide() };
        self.draw(unsafe { GetDpiForWindow(target) } as i32);
        let f = frame(target);
        let (x, y) = (f.right - s.from_right, f.top + s.from_top);
        unsafe {
            let mut now: RECT = std::mem::zeroed();
            GetWindowRect(self.hwnd, &mut now);
            let moved = now.left != x || now.top != y;
            let restack = !self.shown || !self.is_stacked(target);
            if !moved && !restack && self.shown {
                return;
            }
            let base = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOOWNERZORDER;
            if !restack {
                SetWindowPos(self.hwnd, null_mut(), x, y, 0, 0, base | SWP_NOZORDER);
                return;
            }
            let on_top = |h: HWND| GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            if on_top(target) != on_top(self.hwnd) {
                let layer = if on_top(target) { HWND_TOPMOST } else { HWND_NOTOPMOST };
                SetWindowPos(self.hwnd, layer, 0, 0, 0, 0, base | SWP_NOMOVE);
            }
            let above = GetWindow(target, GW_HWNDPREV);
            let after = if above.is_null() || (on_top(above) && !on_top(target)) { HWND_TOP } else { above };
            let keep = if above == self.hwnd { SWP_NOZORDER } else { 0 };
            SetWindowPos(self.hwnd, after, x, y, 0, 0, base | keep | SWP_SHOWWINDOW);
            self.shown = true;
        }
    }

    /// In front of the target with nothing visible squeezed between them.
    fn is_stacked(&self, target: HWND) -> bool {
        unsafe {
            let (mut mine, mut r, mut both): (RECT, RECT, RECT) = std::mem::zeroed();
            GetWindowRect(self.hwnd, &mut mine);
            let mut h = GetWindow(target, GW_HWNDPREV);
            for _ in 0..400 {
                if h.is_null() {
                    return false;
                }
                if h == self.hwnd {
                    return true;
                }
                if IsWindowVisible(h) != 0 && !is_cloaked(h) {
                    GetWindowRect(h, &mut r);
                    if IntersectRect(&mut both, &mine, &r) != 0 {
                        return false;
                    }
                }
                h = GetWindow(h, GW_HWNDPREV);
            }
            false
        }
    }

    fn draw(&mut self, dpi: i32) {
        let Some(s) = self.slot else { return };
        let look = Look { w: s.w, h: s.h, dpi, light_bar: self.light_bar, hover: self.hover, down: self.down };
        if self.drawn == Some(look) {
            return;
        }
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = s.w;
            info.bmiHeader.biHeight = -s.h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !bmp.is_null() {
                let px = std::slice::from_raw_parts_mut(bits as *mut u32, (s.w * s.h) as usize);
                let mark = (16 * dpi / 96).max(16).min(s.h);
                let (ox, oy) = ((s.w - mark) / 2, (s.h - mark) / 2);
                let ink = if self.light_bar { 0x20 as f32 } else { 0xFF as f32 };
                // Never fully clear: clear pixels let the click fall through.
                let back = match (self.hover, self.down) {
                    (true, true) => 0.28,
                    (true, false) => 0.18,
                    _ => 1.0 / 255.0,
                };
                for y in 0..s.h {
                    for x in 0..s.w {
                        let (gx, gy) = (x - ox, y - oy);
                        let g = if gx >= 0 && gy >= 0 && gx < mark && gy < mark { glyph_pixel(gx, gy, mark) } else { 0.0 };
                        let a = g + back * (1.0 - g);
                        let c = (ink * a).round() as u32;
                        px[(y * s.w + x) as usize] = ((a * 255.0).round() as u32) << 24 | c << 16 | c << 8 | c;
                    }
                }
                let old = SelectObject(dc, bmp);
                let size = SIZE { cx: s.w, cy: s.h };
                let zero = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                if UpdateLayeredWindow(self.hwnd, screen, null(), &size, dc, &zero, 0, &blend, ULW_ALPHA) != 0 {
                    self.drawn = Some(look);
                }
                SelectObject(dc, old);
                DeleteObject(bmp);
            }
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
}

/// Mouse events are only passed on to the main window; nothing is decided here.
pub unsafe extern "system" fn button_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let tell = |what: usize| {
        let target = GetWindowLongPtrW(h, GWLP_USERDATA);
        PostMessageW(crate::main_window(), crate::MSG_MOUSE, what, target);
    };
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut t);
            tell(crate::MOUSE_OVER);
        }
        WM_MOUSELEAVE => tell(crate::MOUSE_AWAY),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => tell(crate::MOUSE_DOWN),
        WM_LBUTTONUP => tell(crate::MOUSE_UP),
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}
