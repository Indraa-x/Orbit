//! Native Downloads view. Keep input, format, destination and transfer state
//! together. The title and link travel upward once when the first job starts.
use crate::{
    cleanup::{fit, panel, tile},
    draw::*,
    media,
    model::*,
    ui::View,
};
const ORDER: [usize; 5] = [4, 0, 1, 2, 3];
const GRAY: u32 = 0xb6b6bf;
const ACCENT: u32 = 0x88c3ff;
const LINE: u32 = 0x323236;

fn icon(c: &Canvas, id: usize, x: f32, y: f32, col: u32) {
    let ln = |a: f32, b: f32, d: f32, e: f32| c.line(x + a, y + b, x + d, y + e, col, 1.65);
    match id {
        4 => c.symbol(4, x, y, 19., col, 2.2),
        0 => c.symbol(12, x, y, 21., col, 1.85),
        1 => {
            c.rim(r(x - 8.4, y - 6.7, 16.8, 11.6), 2.5, col, 1., 1.55);
            ln(-3., 7.5, 3., 7.5);
        }
        2 => {
            ln(-3.4, -5., -3.4, 5.);
            ln(6.1, -7., 6.1, 3.);
            ln(-3.4, -4.8, 6.1, -7.);
            ln(-3.4, -3.2, 6.1, -5.4);
            c.dot(x - 5.4, y + 5.1, 2.8, col);
            c.dot(x + 4.1, y + 3.2, 2.8, col);
        }
        _ => {
            c.rim(r(x - 6.2, y - 8., 12.4, 16.), 2.4, col, 1., 1.55);
            ln(-3., -2.2, 3., -2.2);
            ln(-3., 1.2, 3., 1.2);
            ln(-3., 4.5, 0., 4.5);
        }
    }
}
fn chevron(c: &Canvas, x: f32, y: f32, f: f32, col: u32) {
    let k = 2.1 - 4.2 * f;
    c.line(x - 4.3, y - k, x, y + k, col, 1.65);
    c.line(x, y + k, x + 4.3, y - k, col, 1.65);
}
fn badge(c: &Canvas, x: f32, y: f32, mode: i32) {
    let id = if media::cap(mode).is_some() {
        1
    } else {
        mode as usize
    };
    let colors = match id {
        2 => (0xff8199, 0xe9315a),
        3 => (0xffca65, 0xec8824),
        0 | 1 => (0x76bfff, 0x2665ee),
        _ => (0x6adcc4, 0x18a485),
    };
    tile(c, x, y, 38., 11., colors);
    icon(
        c,
        if id == 1 {
            0
        } else if mode < 0 {
            4
        } else {
            id
        },
        x,
        y,
        0xffffff,
    )
}
impl View<'_> {
    fn save_to(&self, end: f32, cy: f32) {
        let c = self.c;
        let name = fit(c, &leaf(&self.a.dest), 210., 14., true);
        let w = c.measure(&name, 14., true) + 78.;
        let x = end - w - 48.;
        let b = r(x, cy - 20., w, 40.);
        self.begin(A::Dest, b);
        c.rect(
            b,
            20.,
            mix(
                mix(0x202023, 0x323238, self.hot(A::Dest)),
                BG,
                self.press_color(A::Dest),
            ),
        );
        c.glyph(0xe8b7, x + 23., cy, 17., ACCENT);
        c.label(&name, x + 41., cy, 14., TEXT, true);
        chevron(c, x + w - 21., cy + 0.5, 0., GRAY);
        self.end();
        let right = end - 20.;
        self.begin(A::Open, r(end - 40., cy - 20., 40., 40.));
        c.dot(right, cy, 20., mix(0x202023, 0x313741, self.hot(A::Open)));
        let pad = self.arrow(A::Open) * 0.6;
        c.symbol(8, right + pad, cy - pad, 22., ACCENT, 2.1);
        self.end();
    }
    fn download_link(&self, x: f32, y: f32, w: f32) {
        let a = self.a;
        let c = self.c;
        self.field(r(x, y, w, 62.), "Cole o link do vídeo");
        let title = match (a.inputs[4].s.trim().is_empty(), a.dl.active.is_some()) {
            (true, true) => "Colar na fila",
            (true, false) => "Colar e baixar",
            (false, true) => "Adicionar à fila",
            _ => "Baixar",
        };
        let b = r(x + w - 172., y + 7., 165., 48.);
        self.begin(A::Start, b);
        let hot = self.hot(A::Start);
        let press = self.press_color(A::Start);
        c.angled(
            b,
            24.,
            89.,
            &[
                (0., mix(mix(0x3389ff, 0x469dff, hot), 0x1f56bd, press), 1.),
                (1., mix(mix(0x2467ee, 0x2876ff, hot), 0x1744ae, press), 1.),
            ],
        );
        c.edge(
            b,
            24.,
            0.9,
            89.,
            &[
                (0., 0xffffff, 0.27),
                (0.6, 0xffffff, 0.04),
                (1., 0xffffff, 0.10),
            ],
        );
        let start = b.left + (165. - c.measure(title, 15., true) - 26.) / 2.;
        if a.dl.active.is_some() {
            c.line(start + 2., y + 31., start + 15., y + 31., TEXT, 1.8);
            c.line(start + 8.5, y + 24.5, start + 8.5, y + 37.5, TEXT, 1.8);
        } else {
            c.symbol(
                4,
                start + 8.,
                y + 31. + self.arrow(A::Start) * 0.72,
                19.,
                TEXT,
                2.2,
            );
        }
        c.label(title, start + 26., y + 31., 15., TEXT, true);
        self.end();
    }
    fn format_strip(&self, x: f32, y: f32, w: f32, open: f32) {
        let (a, c) = (self.a, self.c);
        let sel = ORDER.iter().position(|&m| m == a.dl.format).unwrap_or(0);
        let slide = a.slide(A::Format(a.dl.format), sel);
        let step = (w - 8.) / 5.;
        let thumb = r(x + 4. + step * slide, y + 4., step, 42.);
        c.rect(r(x, y, w, 50.), 25., 0x1e1e21);
        c.edge(
            r(x, y, w, 50.),
            25.,
            0.9,
            90.,
            &[(0., 0xffffff, 0.066), (1., 0xffffff, 0.015)],
        );
        let tint = self.hot(A::Format(a.dl.format));
        c.angled(
            thumb,
            21.,
            90.,
            &[
                (0., mix(0x43454c, 0x434e5e, tint), 1.),
                (1., mix(0x303137, 0x313e4d, tint), 1.),
            ],
        );
        c.edge(
            thumb,
            21.,
            0.95,
            63.,
            &[
                (0., 0xffffff, 0.36),
                (0.4, 0xffffff, 0.06),
                (1., 0xffffff, 0.21),
            ],
        );
        for (i, id) in ORDER.iter().copied().enumerate() {
            let action = A::Format(id);
            let b = r(x + 4. + step * i as f32, y, step, 50.);
            let hot = self.hot(action);
            let proximity = smooth(1. - (i as f32 - slide).abs());
            let ink = mix(mix(GRAY, ACCENT, hot), TEXT, proximity);
            let label = media::label(if id == 1 { a.dl.cap as i32 } else { id as i32 });
            let left = b.left
                + (step - c.measure(&label, 14., true) - 26. - if id == 1 { 18. } else { 0. }) / 2.;
            self.begin(action, b);
            icon(
                c,
                id,
                left + 9.,
                y + 25.,
                mix(0xa5a6af, ACCENT, hot.max(proximity)),
            );
            c.label(&label, left + 26., y + 25., 14., ink, true);
            if id == 1 {
                chevron(c, b.right - (left - b.left) - 4., y + 26., open, ink)
            }
            self.end();
        }
        if open <= 0. {
            return;
        }
        let top = y + 54.;
        c.clip(r(x, top, w, 56. * open));
        let cy = top + 26. - 8. * (1. - open);
        let gap = 8.;
        let step = (w - 4. * gap) / 5.;
        for (i, (mode, h)) in media::CAPS.into_iter().enumerate() {
            let id = A::Quality(mode as usize);
            let active = a.dl.cap == mode as usize;
            let b = r(x + (step + gap) * i as f32, cy - 19., step, 38.);
            self.begin(
                if open > 0.84 && a.dl.picker.open {
                    id
                } else {
                    A::None
                },
                b,
            );
            let bg = if active { 0x193762 } else { 0x1b1b1e };
            c.rect(b, 19., mix(bg, 0x344156, self.hot(id) * 0.68));
            let s = if h == 2160 {
                "4K · 2160p".into()
            } else {
                format!("{h}p")
            };
            if active {
                c.glyph(
                    0xe73e,
                    b.left + (step - c.measure(&s, 14., true) - 21.) * 0.5 + 6.,
                    cy,
                    13.,
                    ACCENT,
                )
            }
            let mut t = b;
            if active {
                t.left += 21.
            }
            c.center(&s, t, 14., if active { ACCENT } else { GRAY });
            self.end()
        }
        c.pop();
    }
    fn live_job(&self, x: f32, y: f32, w: f32, mode: i32) {
        use std::sync::atomic::Ordering::Relaxed;
        let (a, c) = (self.a, self.c);
        let d = &a.dl;
        let stop = d.cancel.load(Relaxed);
        panel(c, r(x, y, w, 97.));
        badge(c, x + 40., y + 38., mode);
        let end = x + w;
        let status = if stop {
            "Cancelando…"
        } else {
            d.status.as_str()
        };
        let desc = if mode < 0 {
            status.to_string()
        } else {
            format!("{}   ·   {status}", media::label(mode))
        };
        c.label(
            &fit(c, &d.title, w - 270., 16., true),
            x + 74.,
            y + 26.,
            16.,
            TEXT,
            true,
        );
        c.label(
            &fit(c, &desc, w - 167., 13., false),
            x + 74.,
            y + 50.,
            13.,
            SOFT,
            false,
        );
        if !stop {
            if let Some(ratio) = d.ratio {
                c.right(
                    &format!("{:.0}%", (100. * ratio).floor()),
                    end - 71.,
                    y + 26.,
                    16.,
                    ACCENT,
                    true,
                );
            }
            let b = r(end - 54., y + 20., 36., 36.);
            self.begin(A::Cancel, b);
            let hover = self.hot(A::Cancel);
            c.dot(end - 36., y + 38., 18., mix(0x303035, 0x4e292d, hover));
            c.glyph(0xe711, end - 36., y + 38., 13., mix(TEXT, 0xff808a, hover));
            self.end();
        }
        let length = w - 44.;
        c.rect(r(x + 22., y + 73., length, 5.), 2.5, 0x37373e);
        let (start, n) = if d.ratio.is_some() {
            (0., length * d.progress.clamp(0., 1.))
        } else if stop || !a.anim() {
            (0., 0.)
        } else {
            let k = 0.5 - 0.5 * (a.now * 4.1).cos();
            (length * 0.76 * k, length * 0.24)
        };
        if n > 0.1 {
            c.angled(
                r(x + 22. + start, y + 73., n, 5.),
                (n * 0.5).min(2.5),
                0.,
                &[(0., 0x297aff, 1.), (1., 0x59bbff, 1.)],
            );
        }
    }
    fn download_list(&self, x: f32, mut t: f32, w: f32) -> f32 {
        let (a, c) = (self.a, self.c);
        let d = &a.dl;
        let end = x + w;
        if let Some(job) = &d.active {
            if t < self.h && t + 97. > 0. {
                self.live_job(x, t, w, job.mode)
            }
            t += 110.;
        }
        let n = d.pending.len();
        if n > 0 {
            let h = 58. * n as f32 + 8.;
            if t < self.h && t + h > 0. {
                panel(c, r(x, t, w, h));
            }
            for (i, job) in d.pending.iter().enumerate() {
                let cy = t + 33. + 58. * i as f32;
                if cy < -30. || cy > self.h + 30. {
                    continue;
                }
                if i > 0 {
                    c.rect(r(x + 61., cy - 29., w - 83., 1.), 0., LINE)
                }
                c.glyph(0xe823, x + 35., cy, 18., SOFT);
                c.label(
                    &fit(c, &job.title(), w - 288., 14., true),
                    x + 61.,
                    cy,
                    14.,
                    TEXT,
                    true,
                );
                c.right(
                    &format!("Na fila   ·   {}", media::label(job.mode)),
                    end - 71.,
                    cy,
                    13.,
                    SOFT,
                    false,
                );
                self.tiny(A::Remove(i), end - 36., cy, 0xe711, SOFT)
            }
            t += h + 13.;
        }
        let n = d.past.len();
        if n == 0 {
            return t - 13.;
        }
        let k = if a.anim() {
            1. - smooth((a.now - d.row_at) / 0.21)
        } else {
            0.
        };
        t += 1.;
        c.label("Recentes", x + 3., t + 17., 20., TEXT, true);
        self.begin(A::ClearHistory, r(end - 106., t, 106., 35.));
        c.right(
            "Limpar lista",
            end - 4.,
            t + 17.,
            14.,
            mix(ACCENT, TEXT, self.hot(A::ClearHistory)),
            true,
        );
        self.end();
        t += 43.;
        let h = 68. * n as f32 + 8.;
        if t < self.h && t + h > 0. {
            panel(c, r(x, t, w, h));
        }
        for (i, entry) in d.past.iter().enumerate() {
            let cy = t + 38. + 68. * i as f32;
            if cy < -34. || cy > self.h + 34. {
                continue;
            }
            if i > 0 {
                c.rect(r(x + 72., cy - 34., w - 94., 1.), 0., LINE);
            }
            let offset = if i == 0 { k * 5. } else { 0. };
            let cy = cy + offset;
            let mode = entry.job.mode;
            let good = entry.result.is_ok();
            let has_file = entry
                .result
                .as_ref()
                .is_ok_and(|p| !p.as_os_str().is_empty());
            let title = if let Ok(p) = &entry.result {
                if has_file {
                    leaf(p)
                } else {
                    "Componentes atualizados".into()
                }
            } else {
                entry.title.clone()
            };
            let (status, color) = match &entry.result {
                Ok(_) => (
                    match entry.size {
                        Some(bytes) => {
                            format!("{}   ·   {}", media::label(mode), size(bytes as i64))
                        }
                        None => media::label(mode),
                    },
                    SOFT,
                ),
                Err(e) if e.starts_with("Cancelado") => ("Cancelado".into(), SOFT),
                Err(_) => ("Não foi possível baixar".into(), GOLD),
            };
            let id = A::History(i);
            let hot = self.hot(id);
            if has_file || !good {
                self.hit(
                    r(x + 10., cy - 29., w - if good { 20. } else { 75. }, 58.),
                    id,
                );
            }
            badge(c, x + 40., cy, mode);
            c.label(
                &fit(c, &title, w - if good { 170. } else { 284. }, 15., true),
                x + 73.,
                cy - 11.,
                15.,
                mix(TEXT, ACCENT, hot),
                true,
            );
            c.label(&status, x + 73., cy + 11., 13., color, false);
            if has_file {
                let offset = self.arrow(id) * 0.8;
                c.symbol(
                    8,
                    end - 36. + offset,
                    cy - offset,
                    22.,
                    mix(ACCENT, TEXT, hot),
                    2.1,
                )
            } else if !good {
                c.right("Detalhes", end - 117., cy, 13., mix(SOFT, TEXT, hot), true);
                self.button(
                    r(end - 103., cy - 17., 84., 34.),
                    "Repetir",
                    A::Retry(i),
                    false,
                    0xe72c,
                );
            }
        }
        t + h
    }
    pub fn downloads(&self) -> f32 {
        let (a, c) = (self.a, self.c);
        let d = &a.dl;
        let w = self.w.min(800.);
        let x = (c.w - w) * 0.5;
        let raised = d.layout.fraction(a.now);
        let y = self.y + ((self.h - 434.) * 0.43).clamp(0., 235.) * (1. - raised);
        let open = d.picker.fraction(a.now);
        let center = y + 29.;
        c.download_art(x - 1., center - 28., 0.70);
        c.label("Downloads", x + 72., center, 34., TEXT, true);
        self.save_to(x + w, center);
        self.download_link(x, y + 83., w);
        self.format_strip(x, y + 159., w, open);
        let mut t = y + 209. + 56. * open;
        if !d.hint.is_empty() {
            c.label(&d.hint, x + 13., t + 20., 14., GOLD, false);
            t += 32.;
        }
        if d.active.is_none() && d.pending.is_empty() && d.past.is_empty() {
            return t;
        }
        self.download_list(x, t + 21. + (1. - raised) * 13., w)
    }
}
