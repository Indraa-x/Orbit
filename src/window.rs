#[cfg(feature = "checks")]
#[path = "pace.rs"]
pub(crate) mod pace;
use crate::{
    draw::{self, Canvas},
    model::{App, A},
    render::Render,
};
use std::time::Instant;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, LibraryLoader::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
#[cfg(feature = "checks")]
#[path = "window_cycle.rs"]
mod cycle;
const CLOSE: u32 = WM_APP + 3;
// WM_SIZE is sent synchronously by DefWindowProc (also for taskbar
// restoration). Report it to the outer loop without re-entering the renderer.
thread_local! { static REFIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
unsafe fn window_motion(hwnd: HWND, animate: bool) {
    // DWM owns the actual movement and the taskbar destination. The app
    // may opt out, but does not override Windows accessibility preferences.
    let disable = i32::from(!animate);
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_TRANSITIONS_FORCEDISABLED,
        (&disable as *const i32).cast(),
        4,
    );
}

fn xy(l: LPARAM) -> (f32, f32) {
    (l.0 as i16 as f32, (l.0 >> 16) as i16 as f32)
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Keep the overlapped window contract for DWM while painting Orbit's
        // own chrome, including the initial (RECT-only) size calculation.
        WM_NCCALCSIZE => {
            if IsZoomed(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                let bounds = &mut *(lp.0 as *mut RECT);
                let mut m = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m)
                    .as_bool()
                {
                    *bounds = m.rcWork;
                }
            }
            LRESULT(0)
        }
        WM_NCACTIVATE => DefWindowProcW(hwnd, msg, wp, LPARAM(-1)),
        WM_GETMINMAXINFO => {
            let size = &mut *(lp.0 as *mut MINMAXINFO);
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
            size.ptMinTrackSize = POINT {
                x: (865. * scale) as i32,
                y: (590. * scale) as i32,
            };
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let (sx, sy) = xy(lp);
            let mut pt = POINT {
                x: sx as i32,
                y: sy as i32,
            };
            let _ = ScreenToClient(hwnd, &mut pt);
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
            let (x, y, w, h) = (
                pt.x as f32 / scale,
                pt.y as f32 / scale,
                rc.right as f32 / scale,
                rc.bottom as f32 / scale,
            );
            let hit = if !IsZoomed(hwnd).as_bool() && (x < 6. || y < 6. || x > w - 6. || y > h - 6.)
            {
                match (x < 6., x > w - 6., y < 6., y > h - 6.) {
                    (true, _, true, _) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, _, _, _) => HTLEFT,
                    (_, true, _, _) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    _ => HTBOTTOM,
                }
            } else if y < 46. && x > 130. && x < w - 186. {
                HTCAPTION
            } else {
                HTCLIENT
            };
            LRESULT(hit as isize)
        }
        WM_DPICHANGED => {
            let rc = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                rc.left,
                rc.top,
                rc.right - rc.left,
                rc.bottom - rc.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => {
            let _ = PostMessageW(hwnd, CLOSE, wp, lp);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_SIZE => {
            #[cfg(feature = "checks")]
            cycle::size(wp.0 as u32);
            if wp.0 as u32 != SIZE_MINIMIZED {
                REFIT.set(true);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn modifier(k: VIRTUAL_KEY) -> bool {
    GetKeyState(k.0 as i32) < 0
}
fn target_char(a: &App, c: &Canvas) -> usize {
    let input = &a.inputs[a.page];
    let width = |i: usize| c.measure(&input.s[..i], 15., false);
    let x = a.x - a.field.left + (width(input.caret) - (a.field.right - a.field.left - 3.)).max(0.);
    let points = input
        .s
        .char_indices()
        .map(|(i, _)| i)
        .chain([input.s.len()])
        .collect::<Vec<_>>();
    let i = points.partition_point(|&n| width(n) < x);
    if i >= points.len() {
        input.s.len()
    } else if i > 0 && x < (width(points[i - 1]) + width(points[i])) / 2. {
        points[i - 1]
    } else {
        points[i]
    }
}
unsafe fn input_menu(a: &mut App) {
    let Ok(menu) = CreatePopupMenu() else { return };
    let b = &mut a.inputs[a.page];
    b.focus = true;
    let selection = !b.range().is_empty();
    for (label, key) in [
        ("Desfazer", 90),
        ("Recortar", 88),
        ("Copiar", 67),
        ("Colar", 86),
        ("Selecionar tudo", 65),
    ] {
        let flags = if !selection && (key == 88 || key == 67) {
            MF_GRAYED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, flags, key, PCWSTR(crate::host::wide(label).as_ptr()));
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let key = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        a.hwnd,
        None,
    )
    .0;
    let _ = DestroyMenu(menu);
    if key > 0 {
        b.key(key as u32, true, false, a.hwnd);
        a.changed()
    }
}
pub fn keyboard(a: &mut App, k: u32, ctrl: bool, shift: bool) {
    a.intro = false;
    if a.popup.is_some() {
        match k {
            27 => a.launch(A::OK, false),
            9 => a.focus = if a.focus == A::OK { A::Confirm } else { A::OK },
            13 | 32 => a.launch(a.focus, false),
            _ => {}
        }
        return;
    }
    if a.page == 4 && k == 13 && a.focus == A::None && !a.inputs[4].s.trim().is_empty() {
        a.start(false);
        return;
    }
    if a.page == 4 && ctrl && k == 86 && !a.inputs[4].focus {
        a.inputs[4].select();
        a.inputs[4].key(k, true, false, a.hwnd);
        a.focus = A::Field;
        a.scroll = 0.;
        a.changed();
        return;
    }
    if k == 27 {
        if a.page == 4 && a.dl.picker.open {
            a.dl.picker.show(false, a.now, a.anim());
            return;
        }
        if a.context.take().is_some() {
            return;
        }
        if a.drag.is_some() || a.dock.rise != 0. {
            a.restore_dock();
            a.press = A::None;
            unsafe {
                let _ = ReleaseCapture();
            }
            return;
        }
        if a.page == 2 && a.power.open {
            a.launch(A::Plans, false);
        } else if a.page == 2 && a.store.review.detail.is_some() {
            a.launch(A::TempBack, false);
        } else {
            a.go(0);
        }
        return;
    }
    if a.page == 2 && matches!(k, 35 | 36 | 37 | 39) {
        if let Some(group) = a.store.review.group() {
            let p = a.store.review.page;
            let last = group.files.len().saturating_sub(1) / crate::temporary::PAGE;
            let dest = match k {
                35 => last,
                36 => 0,
                37 => p.saturating_sub(1),
                _ => (p + 1).min(last),
            };
            if dest != p {
                a.launch(A::TempPage(dest), false);
            }
            return;
        }
    }
    if ctrl && k == 75 {
        a.go(5);
        return;
    }
    if ctrl && (49..=53).contains(&k) {
        a.go((k - 49) as usize);
        return;
    }
    if k == 9 {
        let options: Vec<_> = a
            .hits
            .iter()
            .filter(|(b, _)| b.bottom > 54. && b.top < a.h)
            .collect();
        if !options.is_empty() {
            let n = options.len();
            let i = options
                .iter()
                .position(|h| h.1 == a.focus)
                .unwrap_or(if shift { 0 } else { n - 1 });
            a.focus = options[if shift { (i + n - 1) % n } else { (i + 1) % n }].1;
            a.inputs[a.page].focus = a.focus == A::Field;
        }
        return;
    }
    if a.inputs[a.page].focus {
        if k == 45 && (ctrl || shift) {
            a.inputs[a.page].key(if shift { 86 } else { 67 }, true, false, a.hwnd);
            a.changed()
        } else if k == 13 {
            if a.page == 5 {
                a.ask()
            } else if a.page == 4 {
                a.start(false)
            }
        } else {
            a.inputs[a.page].key(k, ctrl, shift, a.hwnd);
            a.changed()
        }
    } else if (k == 13 || k == 32) && a.focus != A::None {
        a.launch(a.focus, false)
    } else {
        match k {
            33 | 38 => a.wheel(if k == 33 { -a.h * 0.8 } else { -60. }),
            34 | 40 => a.wheel(if k == 34 { a.h * 0.8 } else { 60. }),
            36 => {
                a.glide = None;
                a.scroll = 0.
            }
            35 => {
                a.glide = None;
                a.scroll = a.max
            }
            _ => {}
        }
    }
}
pub fn down(a: &mut App, c: &Canvas) {
    if a.intro {
        a.intro = false;
        return;
    }
    if a.context.is_some() && a.hover == A::None {
        a.context = None;
        return;
    }
    a.focus = A::None;
    a.down_at = a.now;
    a.press = a.hover;
    if a.page == 4 && a.dl.picker.open && !matches!(a.press, A::Format(1) | A::Quality(_)) {
        a.dl.picker.show(false, a.now, a.anim());
    }
    a.feedback(a.press);
    if let A::Cat(index) = a.press {
        a.categories.target(
            (a.catbar.right - a.catbar.left - 6.) / 8. * index as f32,
            0.48,
            a.anim(),
        )
    }
    a.inputs[a.page].focus = a.press == A::Field;
    if a.in_dock() {
        a.drag = Some(a.x);
        a.dragged = false;
        let j = ((a.x - a.w / 2. + 237.5) / 95.).floor().clamp(0., 4.);
        a.dock.target(95. * j, 0.48, a.anim())
    }
    if a.press == A::Field {
        let pos = target_char(a, c);
        let input = &mut a.inputs[a.page];
        input.anchor = pos;
        input.caret = pos
    }
}
pub fn up(a: &mut App) {
    let pressed = a.press;
    a.up_at = a.now;
    a.press = A::None;
    a.feedback(pressed);
    if matches!(pressed, A::Cat(_)) {
        a.categories.target(
            (a.catbar.right - a.catbar.left - 6.) / 8. * a.cat as f32,
            if matches!(a.hover, A::Cat(_)) { 1. } else { 0. },
            a.anim(),
        );
    }
    if a.drag.take().is_some() {
        if a.y < a.h - 117. || a.y > a.h + 16. || (a.x - a.w / 2.).abs() > 338. {
            a.restore_dock();
            return;
        }
        let n = (a.dock.aim / 95.).round().clamp(0., 4.) as usize;
        if n == a.page && a.dragged {
            a.restore_dock()
        } else {
            a.go(n)
        }
        return;
    }
    if pressed != A::None && pressed == a.hover {
        a.launch(pressed, false)
    }
}
pub unsafe fn run() -> Result<()> {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    let instance = HINSTANCE(GetModuleHandleW(None)?.0);
    let class = w!("Orbit.Native");
    let icon = LoadIconW(instance, PCWSTR(1usize as *const u16)).unwrap_or_default();
    let wc = WNDCLASSW {
        style: CS_DBLCLKS,
        hInstance: instance,
        lpszClassName: class,
        lpfnWndProc: Some(proc),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hIcon: icon,
        ..Default::default()
    };
    RegisterClassW(&wc);
    let mut r = RECT::default();
    SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        Some((&mut r as *mut RECT).cast()),
        Default::default(),
    )?;
    let dpi = GetDpiForSystem() as f32 / 96.;
    let w = ((1160. * dpi) as i32).min((r.right - r.left) * 95 / 100);
    let h = ((780. * dpi) as i32).min((r.bottom - r.top) * 94 / 100);
    let hwnd = CreateWindowExW(
        WS_EX_APPWINDOW,
        class,
        w!("Orbit"),
        WS_OVERLAPPEDWINDOW,
        (r.left + r.right - w) / 2,
        (r.top + r.bottom - h) / 2,
        w,
        h,
        None,
        None,
        instance,
        None,
    )?;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        (&1i32 as *const i32).cast(),
        4,
    );
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        (&2i32 as *const i32).cast(),
        4,
    );
    let mut a = App::new(hwnd);
    let mut motion = a.anim();
    window_motion(hwnd, motion);
    let mut screen = draw::screen(hwnd, w as u32, h as u32, GetDpiForWindow(hwnd) as f32)?;
    let mut render = Render::default();
    #[cfg(feature = "checks")]
    if std::env::args().any(|s| s == "--check") {
        crate::checks::run(&mut a, &screen.1, &mut render);
        return Ok(());
    }
    let mut last = (w, h, GetDpiForWindow(hwnd));
    // Decode the launch texture once, before starting the intro clock.
    if a.intro && a.anim() {
        screen.1.preload("", 132.);
    }
    screen.1.preload("", 34.);
    let mut warmed = 0usize;
    let mut tracking = false;
    let cursors = [
        LoadCursorW(None, IDC_ARROW)?,
        LoadCursorW(None, IDC_HAND)?,
        LoadCursorW(None, IDC_IBEAM)?,
    ];
    #[cfg(feature = "checks")]
    let cycle_mode = std::env::args().any(|s| s == "--window-cycle");
    #[cfg(not(feature = "checks"))]
    let cycle_mode = false;
    if !cycle_mode {
        let _ = ShowWindow(hwnd, SW_SHOWDEFAULT);
    }
    #[cfg(feature = "checks")]
    if cycle_mode {
        cycle::begin(&mut a, hwnd)?;
    }
    let mut dirty = true;
    let mut scroll_drag = None;
    let mut high = None;
    let mut blink = 0;
    let mut pacer = crate::pacer::Pacer::new();
    pacer.display(hwnd, true);
    let mut animated = false;
    let mut priority = crate::pacer::UiPriority::new();
    a.clock = Instant::now();
    #[cfg(feature = "checks")]
    let mut trace = pace::Trace::begin(&mut a, hwnd);
    'outer: loop {
        let mut msg = MSG::default();
        a.now = a.clock.elapsed().as_secs_f32();
        // Integrate elapsed time against the previous target before accepting
        // input. An idle wait must not advance a new hover by an entire frame.
        let finishing = a.dock.running || a.categories.running;
        a.advance_lenses();
        dirty |= finishing && !a.dock.running && !a.categories.running;
        // Bound work in a single pass even when the input queue never
        // empties. Leave the next message queued and preserve ordering.
        let mut handled = 0;
        while handled < 64 && PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            handled += 1;
            if msg.message == WM_QUIT {
                break 'outer;
            }
            if msg.hwnd != hwnd {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
            if a.anim()
                && matches!(
                    msg.message,
                    WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_KEYDOWN
                )
            {
                priority.frame(true);
            }
            let k = msg.wParam.0 as u32;
            let factor = 96. / GetDpiForWindow(hwnd) as f32;
            let (x, y) = xy(msg.lParam);
            let (x, y) = (x * factor, y * factor);
            let ctrl = matches!(msg.message, WM_KEYDOWN | WM_CHAR) && modifier(VK_CONTROL);
            let shift = msg.message == WM_KEYDOWN && modifier(VK_SHIFT);
            match msg.message {
                #[cfg(feature = "checks")]
                cycle::STEP if cycle_mode => {
                    cycle::step(&mut a, k);
                    dirty = true;
                    continue;
                }
                #[cfg(feature = "checks")]
                pace::FLOW if trace.is_some() => {
                    if k == 11 {
                        priority.frame(true);
                    }
                    pace::step(&mut a, k as usize, msg.lParam.0 as usize);
                    // Match the WM_MOUSEMOVE invalidation policy in the replay.
                    dirty |= !matches!(k, 1 | 6 | 17) || !a.anim();
                    continue;
                }
                WM_SETFOCUS if a.page == 2 => a.request_plans(None),
                WM_DISPLAYCHANGE | WM_WINDOWPOSCHANGED => {
                    pacer.display(hwnd, msg.message == WM_DISPLAYCHANGE);
                }
                CLOSE => {
                    if a.ready_close() {
                        DestroyWindow(hwnd)?
                    } else {
                        dirty = true
                    }
                    continue;
                }
                WM_PAINT => {
                    let _ = ValidateRect(hwnd, None);
                    dirty = true;
                    continue;
                }
                WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONUP => {
                    if !tracking {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        tracking = TrackMouseEvent(&mut track).is_ok();
                    }
                    a.pointer(x, y);
                    let plain_move = msg.message == WM_MOUSEMOVE
                        && scroll_drag.is_none()
                        && a.press == A::None
                        && a.drag.is_none();
                    // Animated hover already schedules a frame via hover_at.
                    // Mark only discrete actions as a full invalidation.
                    if !plain_move || !a.anim() {
                        dirty = true;
                    }
                    if msg.message == WM_MOUSEMOVE {
                        if let Some((oy, os)) = scroll_drag {
                            a.scroll = f32::clamp(os + (y - oy) * (a.max + a.h) / a.h, 0., a.max)
                        }
                        if a.press == A::Field && k & 1 != 0 {
                            a.inputs[a.page].caret = target_char(&a, &screen.1)
                        }
                        let _ = SetCursor(
                            cursors[match a.hover {
                                A::Field => 2,
                                A::None => 0,
                                _ => 1,
                            }],
                        );
                    } else if msg.message == WM_LBUTTONDOWN || msg.message == WM_LBUTTONDBLCLK {
                        SetCapture(hwnd);
                        if a.popup.is_none() && a.max > 0. && x > a.w - 17. {
                            a.glide = None;
                            scroll_drag = Some((y, a.scroll))
                        } else {
                            down(&mut a, &screen.1)
                        }
                        if msg.message == WM_LBUTTONDBLCLK && a.hover == A::Field {
                            a.inputs[a.page].select()
                        }
                    } else if msg.message == WM_LBUTTONUP {
                        let _ = ReleaseCapture();
                        if scroll_drag.take().is_none() {
                            up(&mut a)
                        }
                    } else if a.hover == A::Field {
                        input_menu(&mut a)
                    } else if let A::Result(i) | A::Reveal(i) = a.hover {
                        a.context = Some((i, x, y))
                    }
                    continue;
                }
                0x02a3 => {
                    tracking = false;
                    // During the off-screen replay the injected negative
                    // coordinates, not the user's pointer, signal an exit.
                    #[cfg(feature = "checks")]
                    if trace.is_some() {
                        continue;
                    }
                    a.pointer(-999., -999.);
                    dirty = true;
                    continue;
                }
                WM_MOUSEWHEEL => {
                    a.wheel(-(k as i32 >> 16) as f32 * 0.8);
                    dirty = true;
                    continue;
                }
                WM_KEYDOWN => {
                    keyboard(&mut a, k, ctrl, shift);
                    dirty = true;
                    if !ctrl && k >= 32 && a.inputs[a.page].focus {
                        let _ = TranslateMessage(&msg);
                    }
                    continue;
                }
                WM_CHAR if k >= 32 && k != 127 && a.inputs[a.page].focus && !ctrl => {
                    if (0xd800..=0xdbff).contains(&k) {
                        high = Some(k as u16);
                        continue;
                    }
                    let ch = if let Some(h) = high.take() {
                        String::from_utf16_lossy(&[h, k as u16])
                    } else {
                        String::from_utf16_lossy(&[k as u16])
                    };
                    a.inputs[a.page].replace(&ch);
                    a.changed();
                    dirty = true;
                    continue;
                }
                _ => {}
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if a.anim() != motion {
            motion = a.anim();
            window_motion(hwnd, motion);
        }
        if IsIconic(hwnd).as_bool() {
            priority.frame(false);
            pacer.idle();
            render.trim(a.now);
            dirty |= a.poll();
            if handled < 64 {
                let _ = MsgWaitForMultipleObjects(None, false, 300, QS_ALLINPUT);
            }
            continue;
        }
        let refit = REFIT.replace(false);
        if refit {
            // The first visible frame has a new size or follows an iconic
            // interval. Its deadline belongs to the new window, not the old one.
            dirty = true;
            pacer.idle();
            pacer.display(hwnd, false);
            priority.frame(motion);
        }
        if handled == 64 && pacer.early() {
            continue;
        }
        if pacer.wait() {
            continue;
        }
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc)?;
        let size = (rc.right.max(1), rc.bottom.max(1), GetDpiForWindow(hwnd));
        if size != last {
            render = Render::default();
            // DPI changes invalidate pixel-sized icon thumbnails. On device
            // loss, rebuild the complete surface just as after EndDraw errors.
            if size.2 != last.2 || draw::resize(&mut screen, size.0 as u32, size.1 as u32).is_err()
            {
                warmed = 0;
                screen = draw::screen(hwnd, size.0 as u32, size.1 as u32, size.2 as f32)?;
            }
            a.intro = false;
            dirty = true;
            last = size;
        }
        if animated {
            pacer.display(hwnd, false);
        }
        // The message loop may have waited for CPU after sampling its
        // input timestamp. Render against the latest clock reading.
        let frame_start = Instant::now();
        a.now = a.clock.elapsed().as_secs_f32();
        if a.page == 2 && a.anim() {
            a.power.advance_frame(a.now, pacer.period_seconds());
        }
        let scrolled = a.glide.is_some();
        let moving = a.tick();
        priority.frame(moving || animated || (refit && motion));
        if a.inputs[a.page].focus && blink != (a.now * 2.) as i32 {
            blink = (a.now * 2.) as i32;
            dirty = true
        }
        if dirty || moving || animated {
            render.timer = !dirty;
            #[cfg(feature = "checks")]
            let started = a.clock.elapsed().as_secs_f64();
            if render.frame(&mut a, &screen.1).is_err() {
                warmed = 0;
                screen = draw::screen(hwnd, size.0 as u32, size.1 as u32, size.2 as f32)?;
                render = Render::default();
                dirty = true;
            } else {
                #[cfg(feature = "checks")]
                if cycle_mode {
                    cycle::submitted(&a, &screen.1);
                }
                #[cfg(feature = "checks")]
                if let Some(t) = trace.as_mut() {
                    t.submit(&a, started, &screen.1);
                }
                dirty = false;
                if refit && a.press == A::None && a.drag.is_none() {
                    let old_hover = a.hover;
                    // A stationary pointer may no longer cover the caption
                    // button. Resolve it against the new hit boxes only.
                    let mut pt = POINT::default();
                    if GetCursorPos(&mut pt).is_ok()
                        && WindowFromPoint(pt) == hwnd
                        && ScreenToClient(hwnd, &mut pt).as_bool()
                    {
                        let k = 96. / size.2 as f32;
                        a.pointer(pt.x as f32 * k, pt.y as f32 * k);
                    } else {
                        a.pointer(-999., -999.);
                    }
                    dirty = old_hover != a.hover || a.dock.running || a.categories.running;
                } else if scrolled && a.press == A::None && a.drag.is_none() {
                    a.pointer(a.x, a.y);
                }
            }
        }
        // Only spend spare time in the frame budget. Populate the whole
        // catalogue progressively, including badges outside the first rows.
        if warmed < a.catalog.len()
            && a.anim()
            && frame_start.elapsed().as_secs_f32() < pacer.period_seconds() * 0.40
        {
            let n = if a.intro && a.now < 0.58 { 3 } else { 1 };
            let stop = (warmed + n).min(a.catalog.len());
            if screen.1.bake_icons(&a.catalog, warmed, stop).is_ok() {
                warmed = stop;
            } else {
                warmed = a.catalog.len();
            }
        }
        if a.page == 3
            && a.anim()
            && !a.installed
            && a.popup.is_none()
            && a.context.is_none()
            && (a.glide.is_some()
                || a.categories.running
                || a.now - a.change < 0.295
                || (matches!(a.last_action, A::Cat(_) | A::Installed(_))
                    && a.now - a.action_at < 0.235))
        {
            let used = frame_start.elapsed().as_secs_f32() / pacer.period_seconds();
            if used < 0.72 {
                let _ = screen.1.align_visible(&a, if used < 0.54 { 4 } else { 2 });
            }
        }
        animated = moving;
        if moving || dirty {
            pacer.submitted(frame_start);
            continue;
        }
        priority.frame(false);
        pacer.idle();
        render.trim(a.now);
        let pending = a.dl.active.is_some()
            || a.store.busy
            || a.power.pending
            || a.store.temp_busy
            || a.installing
            || a.store.cleaning
            || a.installed && a.inventory.is_none();
        let wait = if pending {
            55
        } else if a.inputs[a.page].focus {
            180
        } else {
            ((1. - (a.now - a.sampled)).clamp(0.01, 1.) * 1000.) as u32
        };
        if handled < 64 {
            let _ = MsgWaitForMultipleObjects(None, false, wait, QS_ALLINPUT);
        }
    }
    Ok(())
}
