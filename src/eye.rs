//! For apps that do not tell Windows where their title bar is: takes a picture of the top of the
//! window (only its own content, in memory, thrown away at once) and finds an empty patch.

use crate::button::Slot;
use crate::win::*;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const PW_RENDERFULLCONTENT: u32 = 2;

/// Counts of colour changes, summed so that any rectangle can be checked at once.
struct Edges {
    w: i32,
    h: i32,
    sum: Vec<u32>,
}

impl Edges {
    fn new(px: &[u32], w: i32, h: i32) -> Edges {
        let far = |a: u32, b: u32| (0..3).any(|i| ((a >> (i * 8) & 255) as i32 - (b >> (i * 8) & 255) as i32).abs() > 5);
        let mut sum = vec![0; ((w + 1) * (h + 1)) as usize];
        for y in 0..h {
            let mut row = 0;
            for x in 0..w {
                let i = (y * w + x) as usize;
                row += (x > 0 && far(px[i], px[i - 1]) || y > 0 && far(px[i], px[i - w as usize])) as u32;
                sum[((y + 1) * (w + 1) + x + 1) as usize] = sum[(y * (w + 1) + x + 1) as usize] + row;
            }
        }
        Edges { w, h, sum }
    }
    fn count(&self, l: i32, t: i32, r: i32, b: i32) -> u32 {
        let (l, r) = (l.clamp(0, self.w), r.clamp(0, self.w));
        let (t, b) = (t.clamp(0, self.h), b.clamp(0, self.h));
        if r <= l || b <= t {
            return 0;
        }
        let at = |x: i32, y: i32| self.sum[(y * (self.w + 1) + x) as usize];
        at(r, b) + at(l, t) - at(l, b) - at(r, t)
    }
}

fn picture(hwnd: HWND, w: i32, h: i32) -> Option<Vec<u32>> {
    unsafe {
        if IsHungAppWindow(hwnd) != 0 {
            return None;
        }
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut out = None;
        if !bmp.is_null() {
            let old = SelectObject(dc, bmp);
            if PrintWindow(hwnd, dc, PW_RENDERFULLCONTENT) != 0 {
                GdiFlush();
                out = Some(std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).to_vec());
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
        }
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        out
    }
}

pub fn find(hwnd: HWND, f: &RECT, buttons: i32, dpi: i32, before: Option<Slot>) -> Option<Slot> {
    let px = |v: i32| v * dpi / 96;
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(hwnd, &mut r) };
    let (dx, dy) = (f.left - r.left, f.top - r.top); // picture is of the whole window
    let bar = px(64);
    let e = Edges::new(&picture(hwnd, width(&r), dy + bar)?, width(&r), dy + bar);
    let right = dx + width(f);
    let edge = buttons - r.left;

    // The app's own buttons show how high the title bar is: use their middle.
    let rows: Vec<i32> = (dy + px(3)..dy + bar).filter(|&y| e.count(edge + px(12), y, right - px(8), y + 1) > 0).collect();
    let top = *rows.first()?;
    let bottom = rows.iter().zip(top..).take_while(|(&y, _)| y < top + px(20)).last().map(|(&y, _)| y)?;
    let mid = (top + bottom) / 2;

    let empty = |x: i32, w: i32, h: i32| e.count(x + 1, mid - h / 2 + 1, x + w, mid - h / 2 + h) == 0;
    if let Some(s) = before.filter(|s| s.by_eye) {
        if s.from_top == mid - s.h / 2 - dy && empty(right - s.from_right, s.w, s.h) {
            return Some(s);
        }
    }
    let search = |w: i32, h: i32| (dx + px(60)..=edge - w).rev().find(|&x| empty(x, w, h)).map(|x| (x, w, h));
    let roomy = search(px(36), px(28));
    let tight = search(px(24), px(22));
    let (x, w, h) = match (roomy, tight) {
        (Some(a), Some(b)) if b.0 > a.0 + px(60) => b,
        (Some(a), _) => a,
        (None, b) => b?,
    };
    Some(Slot { from_right: right - x, from_top: (mid - h / 2 - dy).max(0), w, h, by_eye: true, guess: false })
}
