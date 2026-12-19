//! Temporary-file review on the Optimization page. The drawing and pointer
//! targets use the same rectangles; the page owns the only vertical scrollbar.
use crate::{
    draw::*,
    model::*,
    os,
    temporary::{count, Kind, PAGE},
    ui::View,
};

const PANEL: u32 = 0x1b1b1e;
const SECONDARY: u32 = 0xaaaab2;
const SELECT: u32 = 0x3089ff;
const RED: u32 = 0xff505d;

pub fn shorten(name: &str, max: usize) -> String {
    let len = name.chars().count();
    if len <= max {
        return name.to_owned();
    }
    let tail = (max / 3).min(16);
    format!(
        "{}…{}",
        name.chars().take(max - tail - 1).collect::<String>(),
        name.chars().skip(len - tail).collect::<String>()
    )
}
pub(crate) fn fit(c: &Canvas, name: &str, space: f32, fs: f32, bold: bool) -> String {
    let name = shorten(name, 100);
    if c.measure(&name, fs, bold) <= space {
        return name;
    }
    let (mut lo, mut hi) = (5, name.chars().count());
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if c.measure(&shorten(&name, mid), fs, bold) <= space {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    shorten(&name, lo)
}
impl Kind {
    fn colors(self) -> (u32, u32) {
        match self {
            Self::Plain => (0x69bcff, 0x267aff),
            Self::Temp => (0xb497ff, 0x8350ea),
            Self::Logs => (0xffc558, 0xf48a27),
            Self::Media => (0x50d6b2, 0x18aa85),
            Self::Packages => (0xff879a, 0xee4b6d),
            Self::Other => (0x9da5b6, 0x606b80),
        }
    }
}
pub(crate) fn tile(c: &Canvas, x: f32, y: f32, side: f32, rad: f32, colors: (u32, u32)) {
    let b = r(x - side * 0.5, y - side * 0.5, side, side);
    c.angled(b, rad, 82., &[(0., colors.0, 1.), (1., colors.1, 1.)]);
    c.edge(
        b,
        rad,
        1.,
        84.,
        &[
            (0., 0xffffff, 0.38),
            (0.42, 0xffffff, 0.03),
            (1., 0xffffff, 0.15),
        ],
    );
}
fn stack(c: &Canvas, x: f32, y: f32) {
    tile(c, x, y, 50., 14.5, (0x5fc4ff, 0x1960ed));
    // Three offset sheets with a folded top edge.
    c.tint(r(x - 9., y - 15.5, 18., 10.), 3., 0xffffff, 0.42);
    c.tint(r(x - 12., y - 11.5, 24., 12.), 3.5, 0xd7f1ff, 0.76);
    c.tint(r(x - 15., y - 6., 30., 22.), 5., 0x123da5, 0.28);
    c.grad(r(x - 15., y - 7.5, 30., 22.), 5., 0xffffff, 0xd6eaff, true);
    c.rect(r(x - 6., y - 0.6, 12., 2.6), 1.3, 0x4586ec);
    c.rect(r(x - 6., y + 5., 8., 2.3), 1.1, 0x84b5fa);
}
fn badge(c: &Canvas, k: Kind, x: f32, y: f32) {
    tile(c, x, y, 33., 9.5, k.colors());
    let line = |a: f32, b: f32, u: f32, v: f32| c.line(x + a, y + b, x + u, y + v, 0xffffff, 1.65);
    let rim = |a: f32, b: f32, w: f32, h: f32, rad: f32| {
        c.rim(r(x + a, y + b, w, h), rad, 0xffffff, 1., 1.55)
    };
    match k {
        Kind::Plain => {
            rim(-6.5, -8.5, 13., 17., 2.5);
            line(-3., -3., 3., -3.);
            line(-3., 0.5, 3., 0.5);
            line(-3., 4., 0.5, 4.);
        }
        Kind::Temp => {
            rim(-8., -8., 16., 16., 8.);
            line(0., -4.8, 0., 0.);
            line(0., 0., 3.3, 2.1);
        }
        Kind::Logs => {
            for dy in [-5., 0., 5.] {
                c.dot(x - 6.7, y + dy, 1.25, 0xffffff);
                line(-2.6, dy, 7., dy);
            }
        }
        Kind::Media => {
            rim(-9., -7., 18., 14., 2.8);
            c.dot(x - 3.9, y - 2.5, 1.8, 0xffffff);
            line(-8., 4., -3.7, 0.7);
            line(-3.7, 0.7, -1., 3.);
            line(-1., 3., 3.6, -1.9);
            line(3.6, -1.9, 8.5, 3.1);
        }
        Kind::Packages => {
            rim(-7.2, -3.8, 14.4, 11., 1.8);
            rim(-8.6, -7.6, 17.2, 4., 1.35);
            line(-2., 0., 2., 0.);
        }
        Kind::Other => {
            for dx in [-6., 0., 6.] {
                c.dot(x + dx, y, 1.8, 0xffffff)
            }
        }
    }
}
fn marker(c: &Canvas, x: f32, y: f32, state: f32, partial: bool, hot: f32) {
    let radius = 10.2 + hot * 0.4;
    let k = state.clamp(0., 1.);
    let color = mix(0x64646b, 0xa6cbff, hot);
    if k < 1. {
        c.rim(
            r(x - radius, y - radius, 2. * radius, 2. * radius),
            radius,
            color,
            1. - k,
            1.4,
        )
    }
    if k > 0. {
        let t = radius * (0.76 + 0.28 * k + 0.13 * (k * std::f32::consts::PI).sin());
        c.tint(r(x - t, y - t, 2. * t, 2. * t), t, SELECT, k);
        if partial {
            c.line(x - 4.3, y, x + 4.3, y, 0xffffff, 2.);
        } else {
            let l = (k * 2.6).min(1.);
            c.line(x - 4.7, y, x - 4.7 + 3.25 * l, y + 3.4 * l, 0xffffff, 2.);
            let d = ((k - 0.38) * 1.62).max(0.);
            if d > 0. {
                c.line(
                    x - 1.45,
                    y + 3.4,
                    x - 1.45 + 6.25 * d,
                    y + 3.4 - 7.1 * d,
                    0xffffff,
                    2.,
                )
            }
        }
    }
}
impl View<'_> {
    fn text_action(&self, id: A, x: f32, y: f32, title: &str, available: f32) {
        let c = self.c;
        let w = c.measure(title, 14., true) + 20.;
        let b = r(x - 10., y - 18., w.min(available), 36.);
        self.begin(id, b);
        c.label(title, x, y, 14., mix(BLUE, TEXT, self.hot(id) * 0.8), true);
        self.end();
    }
    fn header_control(&self, id: A, x: f32, y: f32, glyph: u32, txt: &str, primary: bool) {
        let c = self.c;
        let w = if txt.is_empty() {
            36.
        } else {
            c.measure(txt, 14., true) + 58.
        };
        let b = r(x - w, y - 18., w, 36.);
        let color = if id == A::None { 0x676770 } else { TEXT };
        let bg = if primary { 0x2368eb } else { 0x303035 };
        c.rect(
            b,
            18.,
            mix(
                mix(bg, 0xffffff, self.hot(id) * 0.07),
                0,
                self.press_color(id) * 0.23,
            ),
        );
        c.edge(
            b,
            18.,
            0.8,
            90.,
            &[(0., 0xffffff, 0.12), (1., 0xffffff, 0.02)],
        );
        self.begin(id, b);
        c.glyph(
            glyph,
            b.left + if txt.is_empty() { 18. } else { 22. },
            y,
            15.,
            color,
        );
        if !txt.is_empty() {
            c.label(txt, b.left + 38., y, 14., color, true);
        }
        self.end()
    }
    fn bin_button(&self, b: R, active: bool) {
        let c = self.c;
        let id = if active { A::Clean } else { A::None };
        let middle = (b.bottom + b.top) * 0.5;
        c.rect(
            b,
            19.,
            if active {
                mix(
                    mix(0xe53950, RED, self.hot(id)),
                    0xaf1932,
                    self.press_color(id),
                )
            } else {
                0x2a2a2f
            },
        );
        self.begin(id, b);
        let color = if active { 0xffffff } else { 0x909097 };
        c.glyph(0xe74d, b.left + 23., middle, 16., color);
        c.label(
            if self.a.store.cleaning {
                "Movendo…"
            } else {
                "Mover para a Lixeira"
            },
            b.left + 40.,
            middle,
            14.,
            color,
            true,
        );
        self.end();
    }
    pub fn temp_card(&self, x: f32, y: f32, w: f32) -> f32 {
        let (c, a) = (self.c, self.a);
        let s = &a.store;
        let review = &s.review;
        let end = x + w;
        let group = review.group();
        let busy = s.temp_busy || s.cleaning;
        let ready = !s.temps.is_empty() && !s.temp_busy;
        let compact = c.h < 706.;
        let now = review.elapsed(a.now);
        let phase = if a.anim() {
            1. - (1. - (now / 0.235).min(1.)).powi(3)
        } else {
            1.
        };
        let group_count = review.groups.len();
        let rows = group.map_or(group_count, |g| {
            g.files.len().saturating_sub(review.page * PAGE).min(PAGE)
        });
        let warning = review.pending();
        let head = if !ready {
            94.
        } else if group.is_some() {
            if compact {
                72.
            } else {
                90.
            }
        } else if compact {
            87.
        } else {
            105.
        };
        let foot_h = if !ready {
            0.
        } else if compact {
            55.
        } else {
            66.
        };
        let extra = if !warning {
            0.
        } else if ready && compact {
            24.
        } else {
            31.
        };
        // Size against the resting position so the rows never resize while scrolling.
        let available = c.h - 98. - (y + a.scroll) - head - extra - foot_h;
        let rh = (available / rows.max(1) as f32).clamp(36., 59.);
        let list_h = rh * rows as f32;
        let height = head + list_h + foot_h + extra;
        if y + height < 0. || y > c.h {
            return y + height;
        }
        let card = r(x, y, w, height);
        panel(c, card);
        let cy = y + if !ready {
            47.
        } else if compact {
            35.
        } else {
            43.
        };
        if let Some(g) = group {
            self.header_control(A::TempBack, x + 58., cy, 0xe72b, "", false);
            c.label(g.kind.name(), x + 74., cy - 11., 19., TEXT, true);
            c.label(
                &format!("{}  ·  {}", count(g.files.len()), size(g.bytes)),
                x + 74.,
                cy + 13.,
                13.,
                SECONDARY,
                false,
            );
            let offset = review.page * PAGE;
            let n = g.files.len();
            if n > PAGE {
                c.right(
                    &format!("{}–{} de {n}", offset + 1, (offset + PAGE).min(n)),
                    end - 120.,
                    cy,
                    14.,
                    SOFT,
                    false,
                );
                let before = if review.page > 0 && !busy {
                    A::TempPage(review.page - 1)
                } else {
                    A::None
                };
                let after = if offset + PAGE < n && !busy {
                    A::TempPage(review.page + 1)
                } else {
                    A::None
                };
                self.header_control(before, end - 66., cy, 0xe76b, "", false);
                self.header_control(after, end - 22., cy, 0xe76c, "", false);
            }
            c.rect(r(x + 22., y + head - 1., w - 44., 1.), 0., 0x34343a);
        } else {
            stack(c, x + 48., cy);
            let title = if s.temp_busy {
                "Verificando temporários…"
            } else {
                "Arquivos temporários"
            };
            let caption = if s.temp_busy {
                "Procurando arquivos com mais de 7 dias".to_owned()
            } else if ready {
                format!("{} com mais de 7 dias", count(s.temps.len()))
            } else if review.checked && review.skipped > 0 {
                "Nenhum arquivo elegível nos locais verificados".to_owned()
            } else if review.checked {
                "Nenhum arquivo com mais de 7 dias".to_owned()
            } else {
                "Revise os arquivos com mais de 7 dias".to_owned()
            };
            c.label(title, x + 89., cy - 11., 19., TEXT, true);
            c.label(&caption, x + 89., cy + 13., 14., SECONDARY, false);
            if busy {
                let t = if a.anim() { a.now * 5.5 } else { 0. };
                for i in 0..10 {
                    let (sin, cos) = (t + i as f32 * std::f32::consts::TAU / 10.).sin_cos();
                    c.tint(
                        r(end - 52. + cos * 10., cy - 1.6 + sin * 10., 3.2, 3.2),
                        1.6,
                        BLUE,
                        0.15 + i as f32 * 0.09,
                    );
                }
            } else if ready {
                self.header_control(A::Temp, end - 23., cy, 0xe72c, "Atualizar", false);
            } else {
                self.header_control(A::Temp, end - 23., cy, 0xe721, "Verificar", true);
            }
            if ready {
                c.right(&size(review.total), end - 163., cy - 1., 24., TEXT, true);
                let mut left = x + 23.;
                let width = w - 46.;
                let mut sum = 0i64;
                for g in &review.groups {
                    sum += g.bytes;
                    let right = x + 23. + width * (sum as f64 / review.total.max(1) as f64) as f32;
                    let dw = ((right - left) * phase - 1.7).max(0.);
                    if dw > 0.4 {
                        let (top, bottom) = g.kind.colors();
                        c.grad(
                            r(
                                x + 23. + (left - x - 23.) * phase,
                                y + if compact { 70. } else { 83. },
                                dw,
                                7.,
                            ),
                            (dw * 0.5).min(3.5),
                            top,
                            bottom,
                            true,
                        );
                    }
                    left = right;
                }
            }
        }
        let mut top = y + head;
        if warning {
            let mut msg = review.notice.clone();
            if review.skipped != 0 {
                if !msg.is_empty() {
                    msg.push_str("  ·  ");
                }
                msg.push_str(&if review.skipped == 1 {
                    "1 local sem acesso".into()
                } else {
                    format!("{} locais sem acesso", review.skipped)
                });
            }
            c.label(
                &fit(c, &msg, w - 52., 13., false),
                x + 24.,
                top + 9.,
                13.,
                if review.skipped > 0 || !review.checked {
                    GOLD
                } else {
                    SOFT
                },
                false,
            );
            top += extra;
        }
        if !ready {
            return y + height;
        }
        let day = crate::os::cutoff() + 7 * 864000000000;
        for n in 0..rows {
            let t = top + n as f32 * rh;
            if t + rh < 0. || t > c.h {
                continue;
            }
            if n != 0 {
                c.rect(r(x + 114., t - 0.5, w - 139., 1.), 0., 0x303035);
            }
            let cy = t + rh * 0.5;
            let (kind, select, action, on, mixed, name, caption, bytes) = if let Some(g) = group {
                let Some(&i) = g.files.get(review.page * PAGE + n) else {
                    continue;
                };
                let file = &s.temps[i];
                let p = os::path(file);
                let name = leaf(&p);
                let age = (day - file.stamp) / 864000000000;
                let parent = p
                    .parent()
                    .and_then(|p| p.file_name())
                    .unwrap_or_default()
                    .to_string_lossy();
                let sub = if age > 36_500 {
                    "Data indisponível".to_owned()
                } else if age <= 7 {
                    "Há mais de 7 dias".to_owned()
                } else {
                    format!("Há {age} dias")
                };
                let hint = if parent.is_empty() || file.direct {
                    sub
                } else {
                    format!("{sub}  ·  {}", shorten(&parent, 43))
                };
                (
                    g.kind,
                    A::ToggleTemp(i),
                    A::RevealTemp(i),
                    s.chosen.contains(&i),
                    false,
                    fit(c, &name, w - 345., 15., true),
                    fit(c, &hint, w - 345., 13., false),
                    file.size,
                )
            } else {
                let g = &review.groups[n];
                let some = g.marked > 0 && g.marked < g.files.len();
                let sub = if some {
                    format!("{} de {} selecionados", g.marked, g.files.len())
                } else {
                    count(g.files.len())
                };
                (
                    g.kind,
                    A::TempGroup(n),
                    A::TempDetail(n),
                    g.marked > 0,
                    some,
                    g.kind.name().to_owned(),
                    sub,
                    g.bytes,
                )
            };
            let detail = group.is_some();
            let enabled = !s.cleaning;
            let sel = if enabled { select } else { A::None };
            let info = if enabled { action } else { A::None };
            let hover = self.hot(sel).max(self.hot(info));
            let pressed = self.press_color(sel).max(self.press_color(info));
            let b = r(x + 10., t + 2., w - 20., rh - 4.);
            let right = end - 38.;
            c.tint(
                b,
                15.,
                if on { SELECT } else { 0xffffff },
                if on {
                    0.085 + 0.055 * hover
                } else {
                    0.045 * hover
                },
            );
            c.tint(b, 15., 0, pressed * 0.22);
            self.hit(r(x + 10., t, if detail { w - 78. } else { 50. }, rh), sel);
            if !detail {
                self.hit(r(x + 60., t, w - 70., rh), info);
            }
            let direct = a.last_action == select
                || matches!(a.last_action,A::TempGroup(i) if review.detail==Some(i));
            let time = if a.anim() && (direct || matches!(a.last_action, A::AllTemp)) {
                smooth((a.now - a.action_at) / 0.155)
            } else {
                1.
            };
            let k = if on {
                time
            } else if direct {
                1. - time
            } else {
                0.
            };
            marker(c, x + 34., cy, k, mixed, self.hot(sel));
            let dx = if review.reverse { -1. } else { 1. } * (1. - phase) * 7.;
            badge(c, kind, x + 82. + dx, cy);
            let tight = rh < 45.;
            c.label(
                &name,
                x + 114. + dx,
                cy - if tight { 0. } else { 10. },
                15.,
                TEXT,
                true,
            );
            c.label(
                &caption,
                x + 114. + dx + if tight { 205. } else { 0. },
                cy + if tight { 0. } else { 10. },
                13.,
                if mixed { BLUE } else { SECONDARY },
                false,
            );
            let amount = if mixed {
                format!("{} de {}", size(review.groups[n].selected), size(bytes))
            } else {
                size(bytes)
            };
            c.right(
                &amount,
                end - 69.,
                cy,
                14.,
                if on { BLUE } else { 0xd6d6da },
                true,
            );
            if detail {
                self.tiny(info, right, cy, 8, BLUE);
            } else {
                c.symbol(
                    9,
                    right + self.arrow(info),
                    cy,
                    17.,
                    mix(0x929298, TEXT, hover),
                    2.2,
                );
            }
        }
        let bottom = top + list_h;
        if phase < 1. {
            c.tint(
                r(x + 3., top, w - 6., list_h),
                0.,
                PANEL,
                (1. - phase) * 0.68,
            );
        }
        c.rect(r(x + 23., bottom, w - 46., 1.), 0., 0x343438);
        let cy = bottom + foot_h * 0.5;
        if s.cleaning {
            c.label(
                "Movendo arquivos para a Lixeira…",
                x + 24.,
                cy,
                14.,
                SOFT,
                false,
            );
        } else if let (Some(g), Some(i)) = (group, review.detail) {
            self.text_action(
                A::TempGroup(i),
                x + 24.,
                cy,
                if g.files.len() == g.marked {
                    "Desmarcar grupo"
                } else {
                    "Selecionar grupo"
                },
                190.,
            );
        } else {
            let all = s.chosen.len() == s.temps.len();
            self.text_action(
                A::AllTemp,
                x + 24.,
                cy,
                if all {
                    "Desmarcar tudo"
                } else {
                    "Selecionar tudo"
                },
                170.,
            );
        }
        if !s.chosen.is_empty() && !busy {
            let marked = match s.chosen.len() {
                1 => "1 selecionado".into(),
                n => format!("{n} selecionados"),
            };
            let caption = format!("{marked}  ·  {}", size(review.selected));
            c.right(&caption, end - 258., cy, 14., TEXT, true);
            if s.chosen.len() != s.temps.len() || group.is_some() {
                let id = A::ClearTemp;
                self.begin(id, r(end - 254., cy - 14., 28., 28.));
                c.dot(end - 240., cy, 9., mix(0x47474e, 0x676771, self.hot(id)));
                c.glyph(0xe711, end - 240., cy, 9., TEXT);
                self.end();
            }
        }
        self.bin_button(
            r(end - 212., cy - 19., 189., 38.),
            !s.chosen.is_empty() && !busy,
        );
        y + height
    }
}

pub(crate) fn panel(c: &Canvas, card: R) {
    // Only the upper 32% contains a gradient.
    let level = card.top + (card.bottom - card.top) * 0.32;
    if card.bottom > level + 25. {
        c.clip(r(
            card.left - 1.,
            level,
            card.right - card.left + 2.,
            card.bottom - level + 1.,
        ));
        c.rect(card, 25., PANEL);
        c.pop();
        c.clip(r(
            card.left - 1.,
            card.top - 1.,
            card.right - card.left + 2.,
            level - card.top + 1.,
        ));
    }
    c.angled(
        card,
        25.,
        90.,
        &[(0., 0x202024, 1.), (0.32, PANEL, 1.), (1., PANEL, 1.)],
    );
    if card.bottom > level + 25. {
        c.pop();
    }
    c.edge(
        card,
        25.,
        0.85,
        90.,
        &[(0., 0xffffff, 0.073), (1., 0xffffff, 0.018)],
    );
}
