//! ScreenHop: a button on every title bar that if b.shown && !b.hover && b.slot.is_some_and(|s| !s.guess && !slot::still_freeends the window to the other screen.
//!
//! Nothing is injected into other programs. The buttons are ScreenHop's own small windows that
//! follow the title bars from outside, which keeps game anti-cheat systems out of the picture.

#![windows_subsystem = "windows"]

mod admin;
mod button;
mod eye;
#[allow(dead_code)]
mod glyph;
mod mover;
mod slot;
mod tray;
mod win;

use button::Button;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};
use win::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Accessibility::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "ScreenHopMain";
pub const MSG_MOUSE: u32 = WM_APP + 1;
pub const MSG_TRAY: u32 = WM_APP + 2;
const MSG_CHANGED: u32 = WM_APP + 3;
pub const MOUSE_OVER: usize = 1;
pub const MOUSE_AWAY: usize = 2;
pub const MOUSE_DOWN: usize = 3;
pub const MOUSE_UP: usize = 4;

const TIMER_SYNC: usize = 1;
const TIMER_LAYOUT: usize = 2;
const TIMER_COLOR: usize = 3;
const TIMER_SLOW: usize = 4;

static MAIN: AtomicIsize = AtomicIsize::new(0);
pub fn main_window() -> HWND {
    MAIN.load(Ordering::Relaxed) as HWND
}

#[derive(Default)]
struct Inbox {
    moved: HashSet<isize>,
    sync: bool,
    posted: bool,
}

thread_local! {
    static INBOX: RefCell<Inbox> = RefCell::default();
    static APP: RefCell<App> = RefCell::default();
}

/// Windows tells us here about every window that moves, opens, closes or changes order.
unsafe extern "system" fn on_event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    // Reordering is reported on the parent, which is the desktop for top level windows.
    let desktop = hwnd == GetDesktopWindow();
    if hwnd.is_null() || child != 0 || (object != OBJID_WINDOW && !(desktop && event == EVENT_OBJECT_REORDER)) {
        return;
    }
    if !desktop && GetAncestor(hwnd, GA_PARENT) != GetDesktopWindow() && event != EVENT_OBJECT_DESTROY {
        return;
    }
    INBOX.with_borrow_mut(|i| {
        if event == EVENT_OBJECT_LOCATIONCHANGE {
            i.moved.insert(hwnd as isize);
        } else {
            i.sync = true;
        }
        if !i.posted {
            i.posted = true;
            PostMessageW(main_window(), MSG_CHANGED, 0, 0);
        }
    });
}

#[derive(Default)]
struct App {
    buttons: HashMap<isize, Button>,
    /// Windows whose title bar has to be looked at again.
    layout: HashSet<isize>,
    front: isize,
    reach: HashMap<isize, bool>,
}

impl App {
    /// Should this window carry a button right now?
    fn wants_button(&mut self, h: HWND) -> bool {
        unsafe {
            if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || is_cloaked(h) {
                return false;
            }
            let style = GetWindowLongW(h, GWL_STYLE) as u32;
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            let has_bar = style & WS_CAPTION == WS_CAPTION || style & (WS_MINIMIZEBOX | WS_THICKFRAME) != 0;
            if !has_bar || ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) != 0 {
                return false;
            }
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            if width(&r) < 200 || height(&r) < 60 {
                return false;
            }
            // Full screen games and videos have no title bar.
            let m = monitor_info(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)).rcMonitor;
            let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
            if covers && !(IsZoomed(h) != 0 && style & WS_CAPTION == WS_CAPTION) {
                return false;
            }
            if matches!(class_name(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return false;
            }
        }
        !*self.reach.entry(h as isize).or_insert_with(|| is_out_of_reach(h))
    }

    /// Brings all buttons in line with the windows that are open now.
    fn sync(&mut self) {
        let two = unsafe { GetSystemMetrics(SM_CMONITORS) } > 1;
        let all = top_windows();
        let mut alive = HashSet::new();
        for &h in &all {
            alive.insert(h as isize);
            let show = two && tray::buttons_on() && self.wants_button(h);
            if show {
                if !self.buttons.contains_key(&(h as isize)) {
                    self.buttons.insert(h as isize, Button::new(h));
                    self.layout.insert(h as isize);
                }
                self.refresh(h);
            } else if let Some(b) = self.buttons.get_mut(&(h as isize)) {
                b.hide();
            }
        }
        self.reach.retain(|h, _| alive.contains(h));
        self.layout.retain(|h| alive.contains(h));
        self.buttons.retain(|h, b| {
            let keep = alive.contains(h);
            if !keep {
                unsafe { DestroyWindow(b.hwnd) };
            }
            keep
        });
        let front = unsafe { GetForegroundWindow() } as isize;
        if front != self.front {
            self.front = front;
            if self.buttons.contains_key(&front) {
                self.layout.insert(front);
            }
            self.later(TIMER_COLOR, 150);
        }
        if !self.layout.is_empty() {
            self.later(TIMER_LAYOUT, 60);
        }
    }

    fn later(&self, timer: usize, ms: u32) {
        unsafe { SetTimer(main_window(), timer, ms, None) };
    }

    /// Moves the button with its window; asks for a new look at the title bar if the size changed.
    fn refresh(&mut self, h: HWND) {
        let Some(b) = self.buttons.get_mut(&(h as isize)) else { return };
        let f = frame(h);
        let size = (width(&f), height(&f), unsafe { IsZoomed(h) } != 0);
        if b.slot.is_some() && b.fits != size {
            self.layout.insert(h as isize);
            unsafe { SetTimer(main_window(), TIMER_LAYOUT, 60, None) };
        }
        b.follow(h);
    }

    fn moved(&mut self, h: HWND) {
        if !self.buttons.contains_key(&(h as isize)) {
            return;
        }
        if tray::buttons_on() && self.wants_button(h) {
            self.refresh(h);
        } else if let Some(b) = self.buttons.get_mut(&(h as isize)) {
            b.hide();
        }
    }

    fn do_layout(&mut self) {
        for h in std::mem::take(&mut self.layout) {
            let hwnd = h as HWND;
            if !self.wants_button(hwnd) {
                continue;
            }
            let slot = slot::find(hwnd, self.buttons.get(&h).and_then(|b| b.slot));
            let Some(b) = self.buttons.get_mut(&h) else { continue };
            let f = frame(hwnd);
            b.slot = slot;
            b.fits = (width(&f), height(&f), unsafe { IsZoomed(hwnd) } != 0);
            b.follow(hwnd);
        }
        self.later(TIMER_COLOR, 120);
    }

    /// Reads the title bar's colour next to the button and picks a white or a dark mark.
    fn colors(&mut self, only_front: bool) {
        unsafe {
            let screen = GetDC(null_mut());
            for (&h, b) in self.buttons.iter_mut() {
                if !b.shown || b.hover || (only_front && h != self.front) {
                    continue;
                }
                let mut r: RECT = std::mem::zeroed();
                GetWindowRect(b.hwnd, &mut r);
                let p = POINT { x: r.left - 2, y: (r.top + r.bottom) / 2 };
                if GetAncestor(WindowFromPoint(p), GA_ROOT) as isize != h {
                    continue;
                }
                let c = GetPixel(screen, p.x, p.y);
                if c == CLR_INVALID {
                    continue;
                }
                let light = (c & 255) * 299 + (c >> 8 & 255) * 587 + (c >> 16 & 255) * 114 > 150_000;
                if light != b.light_bar {
                    b.light_bar = light;
                    b.follow(h as HWND);
                }
            }
            ReleaseDC(null_mut(), screen);
        }
    }

    /// Once a second: catches what no event announced, such as a browser tab growing into the button.
    fn slow(&mut self) {
        self.sync();
        // A window that just opened may not have drawn its title bar at the first look.
        for (&h, b) in self.buttons.iter_mut() {
            if b.shown && !b.hover && b.tries < 5 && b.slot.is_some_and(|s| s.guess) {
                b.tries += 1;
                self.layout.insert(h);
            }
        }
        if !self.layout.is_empty() {
            self.later(TIMER_LAYOUT, 10);
        }
        if let Some(b) = self.buttons.get(&self.front) {
            if b.shown && !b.hover && b.slot.is_some_and(|s| !slot::still_free(self.front as HWND, s)) {
                self.layout.insert(self.front);
                self.later(TIMER_LAYOUT, 10);
            }
        }
        self.colors(true);
    }

    fn mouse(&mut self, what: usize, h: HWND) {
        let Some(b) = self.buttons.get_mut(&(h as isize)) else { return };
        let clicked = what == MOUSE_UP && b.down;
        match what {
            MOUSE_OVER => b.hover = true,
            MOUSE_DOWN => b.down = true,
            _ => {
                b.down = false;
                b.hover = what == MOUSE_UP && !clicked;
            }
        }
        b.follow(h);
        if clicked {
            // On its own thread, so a slow program cannot freeze the other buttons.
            let h = h as isize;
            std::thread::spawn(move || mover::send_to_next_screen(h as HWND));
        }
    }
}

unsafe extern "system" fn main_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // A call that lands while another one is still running is dropped; the slow timer catches up.
    let app = |f: &mut dyn FnMut(&mut App)| {
        APP.with(|a| match a.try_borrow_mut() {
            Ok(mut a) => f(&mut a),
            Err(_) => {}
        })
    };
    match msg {
        MSG_CHANGED => {
            let (moved, sync) = INBOX.with_borrow_mut(|i| {
                i.posted = false;
                (std::mem::take(&mut i.moved), std::mem::take(&mut i.sync))
            });
            app(&mut |a| moved.iter().for_each(|&m| a.moved(m as HWND)));
            if sync {
                SetTimer(h, TIMER_SYNC, 15, None);
            }
        }
        WM_TIMER => match wp {
            TIMER_SLOW => app(&mut |a| a.slow()),
            once => {
                KillTimer(h, once);
                app(&mut |a| match once {
                    TIMER_SYNC => a.sync(),
                    TIMER_LAYOUT => a.do_layout(),
                    _ => a.colors(false),
                });
            }
        },
        MSG_MOUSE => app(&mut |a| a.mouse(wp, lp as HWND)),
        MSG_TRAY => {
            if lp as u32 == WM_RBUTTONUP || lp as u32 == WM_LBUTTONUP {
                tray::menu(h);
                SetTimer(h, TIMER_SYNC, 10, None);
            }
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            SetTimer(h, TIMER_SYNC, 300, None);
        }
        WM_DESTROY => {
            tray::remove(h);
            PostQuitMessage(0);
        }
        _ if msg == tray::taskbar_created() => tray::add(h),
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}

fn main() {
    unsafe {
        let running = FindWindowW(wide(CLASS).as_ptr(), null());
        match std::env::args().nth(1).as_deref() {
            Some("--quit") => {
                if !running.is_null() {
                    PostMessageW(running, WM_CLOSE, 0, 0);
                }
                return;
            }
            Some("--startup-on") => return tray::set_startup(true),
            Some("--startup-off") => return tray::set_startup(false),
            Some("--admin-on") => return admin::turn_on(std::env::args().nth(2)),
            Some("--admin-off") => return admin::turn_off_from_outside(),
            _ => {}
        }
        if admin::hand_over() {
            return;
        }
        // One copy at a time. When modes are switched, the old one may need a moment to leave.
        let mut tries = 0;
        loop {
            let m = CreateMutexW(null(), 0, wide("Local\\ScreenHop").as_ptr());
            if !m.is_null() && GetLastError() != ERROR_ALREADY_EXISTS {
                break;
            }
            if !m.is_null() {
                CloseHandle(m);
            }
            tries += 1;
            if tries > 15 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let register = |name: &str, f: WNDPROC| {
            let name = wide(name);
            let mut c: WNDCLASSW = std::mem::zeroed();
            c.lpfnWndProc = f;
            c.lpszClassName = name.as_ptr();
            c.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            RegisterClassW(&c);
        };
        register(CLASS, Some(main_proc));
        register(button::CLASS, Some(button::button_proc));

        // Never shown; a real top level window so it hears about display and taskbar changes.
        let main = CreateWindowExW(
            WS_EX_TOOLWINDOW, wide(CLASS).as_ptr(), wide("ScreenHop").as_ptr(), WS_POPUP,
            0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null(),
        );
        MAIN.store(main as isize, Ordering::Relaxed);
        tray::add(main);

        for (first, last) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            SetWinEventHook(first, last, null_mut(), Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        SetTimer(main, TIMER_SYNC, 10, None);
        SetTimer(main, TIMER_SLOW, 1000, None);

        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
