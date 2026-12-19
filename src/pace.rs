//! Only compiled with checks. Replay input inside the actual Win32 message loop.
//! Measure submission intervals, not physical scan-out or screen capture speed.
use super::*;
use std::time::Duration;
pub(super) struct Trace {
    rows: Vec<(f64, f64, f64, f64)>,
    picker: bool,
    reads: [u32; 3],
    events: Vec<(f64, f64, f32, f32, bool, [f64; 6])>,
}
impl Trace {
    pub(super) unsafe fn begin(a: &mut App, hwnd: HWND) -> Option<Self> {
        let sweep = std::env::args().any(|s| s == "--sweep");
        let large = std::env::args().any(|s| s == "--large");
        let flow = std::env::args().any(|s| s == "--flow");
        let picker = std::env::args().any(|s| s == "--picker");
        if !sweep && !picker && !flow && !std::env::args().any(|s| s == "--pace") {
            return None;
        }
        let scale = GetDpiForWindow(hwnd) as f32 / 96.;
        let _ = SetWindowPos(
            hwnd,
            None,
            -24000,
            -24000,
            if large { 1920 } else { (1160. * scale) as i32 },
            if large { 1032 } else { (780. * scale) as i32 },
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        a.opaque = false;
        a.motion = true;
        a.system_motion = true;
        if picker {
            a.intro = false;
            a.go(2);
        } else if flow || sweep {
            a.intro = true;
        } else {
            a.intro = false;
            a.go(3);
        }
        let mut area = RECT::default();
        let _ = GetClientRect(hwnd, &mut area);
        let dc = GetDC(hwnd);
        let hz = GetDeviceCaps(dc, VREFRESH);
        let _ = ReleaseDC(hwnd, dc);
        std::fs::write(
            "screen.txt",
            format!(
                "{} {} dpiScale {} hz {}",
                area.right, area.bottom, scale, hz
            ),
        )
        .unwrap();
        let raw = hwnd.0 as usize;
        let start = a.clock;
        std::thread::spawn(move || {
            let hwnd = HWND(raw as _);
            if sweep {
                let post = |ms: u64, op: usize, i: usize| {
                    if let Some(delay) = Duration::from_millis(ms).checked_sub(start.elapsed()) {
                        std::thread::sleep(delay);
                    }
                    let _ = PostMessageW(hwnd, FLOW, WPARAM(op), LPARAM(i as isize));
                };
                // Repeated clicks come before the preceding tab settles.
                for (i, p) in [3, 2, 4, 3, 1, 0, 2, 3, 4, 0, 1, 3, 2, 0, 4, 3]
                    .into_iter()
                    .enumerate()
                {
                    post(1150 + i as u64 * 160, 12, p);
                }
                for i in 0..25 {
                    post(4050 + i * 78, 13, if i < 13 { 0 } else { 1 });
                }
                post(6250, 14, 0);
                for i in 0..10 {
                    post(
                        6600 + i * 160,
                        15,
                        [1, 2, 3, 4, 5, 6, 7, 0, 2, 0][i as usize],
                    );
                }
                post(8450, 0, 2);
                for i in 0..8 {
                    post(8900 + i * 255, 11, 0);
                }
                post(11100, 0, 4);
                post(11500, 16, 0);
                for i in 0..13 {
                    post(11900 + i * 153, 7, [1, 2, 3, 0, 4][i as usize % 5]);
                }
                for i in 0..245 {
                    post(14100 + i * 8, 17, i as usize);
                }
                post(16300, 18, 0);
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                return;
            }
            if picker {
                let event = |ms: u64, op: usize, i: usize| {
                    if let Some(d) = Duration::from_millis(ms).checked_sub(start.elapsed()) {
                        std::thread::sleep(d)
                    }
                    let _ = PostMessageW(hwnd, FLOW, WPARAM(op), LPARAM(i as isize));
                };
                event(850, 10, 0);
                for i in 0..12 {
                    event(1200 + i * 400, 11, i as usize);
                }
                event(6200, 8, 0);
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                return;
            }
            if flow {
                // New events are injected at fixed times, independent of frame rate.
                let post = |t: u64, op: usize, i: usize| {
                    if let Some(d) = Duration::from_millis(t).checked_sub(start.elapsed()) {
                        std::thread::sleep(d);
                    }
                    let _ = PostMessageW(hwnd, FLOW, WPARAM(op), LPARAM(i as isize));
                };
                for (j, page) in [1, 2, 3, 4, 5, 6, 0, 3, 2].into_iter().enumerate() {
                    post(1500 + 400 * j as u64, 0, page);
                }
                for i in 0..15 {
                    post(5200 + i * 125, 1, i as usize % 4);
                }
                for i in 0..6 {
                    post(7300 + i * 300, 2, i as usize);
                }
                post(9250, 3, 0);
                for i in 0..10 {
                    post(9550 + i * 160, 4, i as usize % 5);
                }
                for i in 0..8 {
                    post(11400 + i * 200, 5, i as usize);
                }
                post(13700, 0, 3);
                for i in 0..10 {
                    post(14200 + i * 160, 6, i as usize % 7);
                }
                post(16200, 0, 4);
                for i in 0..9 {
                    post(16700 + i * 200, 7, i as usize % 5);
                }
                post(19000, 0, 0);
                post(20600, 0, 2);
                post(21000, 3, 0);
                for i in 0..8 {
                    post(21400 + i * 220, 9, i as usize);
                }
                post(23500, 8, 0);
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                return;
            }
            let send = |x: f32, y: f32| {
                let bits =
                    ((x * scale).round() as i32 & 65535) | (((y * scale).round() as i32) << 16);
                let _ = PostMessageW(hwnd, WM_MOUSEMOVE, WPARAM(0), LPARAM(bits as isize));
            };
            for (at, x, y, width) in [(1.7, 390., 729., 380.), (5.7, 136., 216., 870.)] {
                for i in 0..360 {
                    let t = i as f64 / 120.;
                    if let Some(d) = Duration::from_secs_f64(at + t).checked_sub(start.elapsed()) {
                        std::thread::sleep(d);
                    }
                    let pos = 0.5 - 0.5 * (std::f64::consts::PI * t).cos();
                    send(x + width * pos as f32, y)
                }
                send(-50., -50.);
            }
            std::thread::sleep(Duration::from_millis(700));
            let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        });
        Some(Self {
            rows: Vec::with_capacity(3000),
            picker: picker || sweep,
            reads: [0; 3],
            events: Vec::new(),
        })
    }
    pub(super) fn submit(&mut self, a: &App, start: f64, c: &Canvas) {
        self.reads = c.optics.borrow().read_counts;
        if self.picker {
            self.events.push((
                start,
                a.clock.elapsed().as_secs_f64(),
                a.action_at,
                a.power.fraction(a.now, a.anim()),
                a.power.open,
                PHASES.with(|f| f.replace([0.; 6])),
            ));
        }
        self.rows.push((
            start,
            a.clock.elapsed().as_secs_f64(),
            a.dock.x.value,
            a.categories.x.value,
        ));
    }
}
impl Drop for Trace {
    fn drop(&mut self) {
        use std::io::Write;
        std::fs::write(
            "optics.txt",
            format!(
                "ok {} errors {} direct {}",
                self.reads[0], self.reads[1], self.reads[2]
            ),
        )
        .unwrap();
        if self.picker {
            let mut csv = std::io::BufWriter::new(std::fs::File::create("picker.csv").unwrap());
            writeln!(
                csv,
                "start,end,action,fraction,open,header,power,windows,read,plate,dock"
            )
            .unwrap();
            for &(start, end, action, f, open, marks) in &self.events {
                write!(csv, "{start:.7},{end:.7},{action:.7},{f:.6},{}", open as u8).unwrap();
                for m in marks {
                    write!(csv, ",{m:.7}").unwrap()
                }
                writeln!(csv).unwrap();
            }
        }
        let mut out = std::io::BufWriter::new(std::fs::File::create("pace.csv").unwrap());
        writeln!(out, "start_s,end_s,dock_dip,categories_dip").unwrap();
        for &(t, e, x, y) in &self.rows {
            writeln!(out, "{t:.7},{e:.7},{x:.4},{y:.4}").unwrap();
        }
    }
}

pub(super) const FLOW: u32 = WM_APP + 59;
pub(super) fn step(a: &mut App, op: usize, i: usize) {
    let hover = |a: &mut App, id: A| {
        if let Some((b, _)) = a.hits.iter().find(|(_, t)| *t == id).copied() {
            a.pointer((b.left + b.right) / 2., (b.top + b.bottom) / 2.);
        }
    };
    match op {
        12 => {
            let x = a.w / 2. - 190. + 95. * i as f32;
            a.pointer(x, a.h - 51.);
            a.press = A::Nav(i);
            a.down_at = a.now;
            a.drag = Some(x);
            a.dragged = false;
            a.feedback(a.press);
            up(a);
        }
        13 => {
            a.pointer(a.w / 2., a.h * 0.49);
            a.wheel(if i == 0 { 144. } else { -144. });
        }
        14 => {
            a.go(3);
            a.pointer(-99., -99.);
        }
        15 => {
            hover(a, A::Cat(i));
            a.launch(A::Cat(i), false);
        }
        16 => {
            use crate::{model::Past, transfer::Job};
            let job = Job {
                url: "https://example.invalid/file.mp4".into(),
                dest: "Downloads".into(),
                mode: 1,
            };
            a.dl.active = Some(job.clone());
            a.dl.title = "Amostra".into();
            a.dl.status = "Conectando…".into();
            a.dl.layout.show(true, a.now, true);
            a.dl.pending.push_back(job.clone());
            for i in 0..7 {
                a.dl.past.push(Past {
                    job: job.clone(),
                    title: "Amostra".into(),
                    size: Some(12345678),
                    result: Ok(format!("Exemplo {i}.mp4").into()),
                });
            }
        }
        17 => {
            let x = a.w * 0.5 - 190. * (i as f32 * 0.045).cos();
            a.pointer(x, a.h - 51.);
        }
        18 => {
            a.dl.active = None;
            a.dl.pending.clear();
        }
        10 => hover(a, A::Plans),
        11 => {
            hover(a, A::Plans);
            if a.hover == A::Plans {
                a.press = A::Plans;
                a.down_at = a.now;
                a.feedback(A::Plans);
                up(a);
            }
        }
        0 => {
            a.pointer(-30., -30.);
            a.go(i);
        }
        1 => hover(a, A::Settings(i)),
        2 => {
            a.pointer(-30., -30.);
            a.launch(A::Plans, false);
        }
        3 => {
            a.pointer(-30., -30.);
            a.scroll = 0.;
            use crate::temporary::{example, Review};
            let rows = (0..180)
                .map(|i| {
                    example(
                        &format!(
                            "C:/Temp/{i}/f.{}",
                            ["log", "tmp", "avi", "zip", "json"][i % 5]
                        ),
                        128 + i as i64,
                        25,
                    )
                })
                .collect::<Vec<_>>();
            let rev = Review::list(&rows, 0);
            a.store.set_temp_results(rows, rev, a.now);
        }
        4 => a.launch(A::TempGroup(i), false),
        5 => {
            if i % 2 == 0 {
                a.launch(A::TempDetail(i / 2), false)
            } else {
                a.launch(A::TempBack, false)
            }
        }
        6 => hover(a, A::Select(i)),
        7 => a.launch(A::Format(i), false),
        9 => a.wheel(if i < 4 { 96. } else { -96. }),
        _ => {}
    }
}

thread_local! {static PHASES:std::cell::Cell<[f64;6]>=const{std::cell::Cell::new([0.;6])};}
pub(crate) fn mark(a: &App, slot: usize) {
    PHASES.with(|f| {
        let mut v = f.get();
        v[slot] = a.clock.elapsed().as_secs_f64();
        f.set(v)
    });
}
