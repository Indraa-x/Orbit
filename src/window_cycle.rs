//! Window state replay for the checks build only. Exercise our own HWND.
//! Do not animate or send input to any other window. Keep the test cloaked.
use super::*;
use std::{cell::RefCell, fmt::Write, time::Duration};
pub(super) const STEP: u32 = WM_APP + 83;
#[derive(Default)]
struct Replay {
    log: String,
    op: u32,
    pending: Option<Instant>,
    clicked: Option<Instant>,
}
thread_local! { static TEST: RefCell<Option<Replay>>= const { RefCell::new(None) }; }
pub(super) unsafe fn begin(a: &mut App, hwnd: HWND) -> Result<()> {
    DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, (&1i32 as *const i32).cast(), 4)?;
    let _ = SetWindowLongW(
        hwnd,
        GWL_EXSTYLE,
        (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW).0 as i32,
    );
    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    a.intro = false;
    a.motion = true;
    a.system_motion = true;
    TEST.with(|t| {
        *t.borrow_mut() = Some(Replay {
            log: format!(
                "style {:08x} compositor {}\n",
                GetWindowLongW(hwnd, GWL_STYLE),
                DwmIsCompositionEnabled().is_ok_and(|r| r.as_bool())
            ),
            ..Default::default()
        })
    });
    let raw = hwnd.0 as usize;
    std::thread::spawn(move || {
        let h = HWND(raw as _);
        std::thread::sleep(Duration::from_millis(1050));
        for i in 0..=20 {
            let _ = PostMessageW(h, STEP, WPARAM(i), LPARAM(0));
            std::thread::sleep(Duration::from_millis(if i == 0 || i == 10 {
                650
            } else {
                440
            }));
        }
    });
    Ok(())
}
pub(super) unsafe fn step(a: &mut App, op: u32) {
    let hwnd = a.hwnd;
    TEST.with(|t| {
        let mut state = t.borrow_mut();
        let test = state.as_mut().unwrap();
        if test.pending.is_some() {
            writeln!(test.log, "missing frame {}", test.op).unwrap();
        }
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let _ = writeln!(
            test.log,
            "state {} {} {} {} {} {}",
            test.op,
            IsIconic(hwnd).as_bool() as u8,
            IsZoomed(hwnd).as_bool() as u8,
            rc.right,
            rc.bottom,
            a.page
        );
        test.op = op;
        test.clicked = Some(Instant::now());
    });
    if matches!(op, 2 | 5 | 8 | 13 | 18 | 20) && std::env::args().any(|x| x == "--capture-chrome") {
        capture_title(hwnd, op);
    }
    match op {
        0 => a.go(2),
        10 => a.go(3),
        1 | 2 | 5 | 8 | 11 | 12 | 15 | 18 => a.launch(A::Max, false),
        3 | 6 | 13 | 16 => a.launch(A::Min, false),
        4 | 7 | 14 | 17 => {
            let _ = PostMessageW(hwnd, WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0));
        }
        9 | 19 => {
            let _ = PostMessageW(
                hwnd,
                WM_NCLBUTTONDBLCLK,
                WPARAM(HTCAPTION as usize),
                LPARAM(0),
            );
        }
        _ => {
            TEST.with(|t| {
                let state = t.borrow_mut().take().unwrap();
                std::fs::write("window.log", state.log).unwrap();
            });
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}
pub(super) fn size(reason: u32) {
    TEST.with(|t| {
        if let Some(test) = t.borrow_mut().as_mut() {
            test.pending = (reason != SIZE_MINIMIZED).then(Instant::now);
        }
    });
}
pub(super) fn submitted(a: &App, c: &Canvas) {
    TEST.with(|t| {
        if let Some(test) = t.borrow_mut().as_mut() {
            if let (Some(s), Some(k)) = (test.pending.take(), test.clicked) {
                let resized = s.elapsed().as_secs_f64() * 1000.;
                let total = k.elapsed().as_secs_f64() * 1000.;
                let _ = writeln!(
                    test.log,
                    "frame {} {:.3} {:.3} {} {} {} {}",
                    test.op,
                    resized,
                    total,
                    a.w,
                    a.h,
                    c.count(),
                    c.optics.borrow().read_counts[1]
                );
            }
        }
    });
}

// Capture only the title area of this test HWND, never the desktop.
unsafe fn capture_title(hwnd: HWND, op: u32) {
    #[link(name = "user32")]
    extern "system" {
        fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> BOOL;
    }
    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect).is_err() {
        return;
    }
    let w = rect.right;
    let h = (68 * GetDpiForWindow(hwnd) as i32 / 96).min(rect.bottom);
    if w <= 0 || h <= 0 {
        return;
    }
    let dc = CreateCompatibleDC(None);
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: 40,
        biWidth: w,
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    if let Ok(bitmap) = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
        let old = SelectObject(dc, bitmap);
        if PrintWindow(hwnd, dc, 3).as_bool() {
            let _ = GdiFlush();
            let rgba = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (4 * w * h) as usize);
            for p in rgba.chunks_exact_mut(4) {
                p.swap(0, 2);
                p[3] = 255;
            }
            let _ = image::save_buffer(
                format!("title-{op}.png"),
                rgba,
                w as u32,
                h as u32,
                image::ColorType::Rgba8,
            );
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap);
    }
    let _ = DeleteDC(dc);
}
