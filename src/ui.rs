use crate::{draw::*, model::*};
use std::cell::{Cell, RefCell};
pub struct View<'a> {
    pub a: &'a App,
    pub c: &'a Canvas,
    pub hits: RefCell<Vec<(R, A)>>,
    pub field: Cell<R>,
    pub cat: Cell<R>,
    pub x: f32,
    pub w: f32,
    pub y: f32,
    pub h: f32,
}
impl<'a> View<'a> {
    pub(crate) fn bounds(width: f32, scrollbar: bool) -> (f32, f32) {
        let avail = width - if scrollbar { 17. } else { 0. };
        let w = (avail - 92.).min(1000.);
        ((avail - w) / 2., w)
    }
    pub fn new(a: &'a App, c: &'a Canvas) -> Self {
        let (x, w) = Self::bounds(c.w, a.max > 0. && !matches!(a.page, 2 | 4));
        Self {
            a,
            c,
            hits: RefCell::default(),
            field: Cell::default(),
            cat: Cell::default(),
            x,
            w,
            y: if matches!(a.page, 3 | 5) { 69.6 } else { 70. } - a.scroll,
            h: c.h,
        }
    }
    pub fn hit(&self, b: R, what: A) {
        if b.bottom > 0. && b.top < self.h && what != A::None {
            self.hits.borrow_mut().push((b, what));
            if self.a.focus == what {
                self.c.rim(b, 16., BLUE, 0.95, 1.6)
            }
        }
    }
    pub fn press_color(&self, id: A) -> f32 {
        self.a.response(id).ink
    }
    pub fn arrow(&self, id: A) -> f32 {
        self.a.response(id).arrow
    }
    pub fn hot(&self, id: A) -> f32 {
        self.a.response(id).hover
    }
    pub fn begin(&self, id: A, b: R) {
        self.hit(b, id);
        let v = self.a.response(id);
        if self.a.anim() && v.scale != 0. {
            let width = b.right - b.left;
            let k = if width > 175. {
                0.006
            } else if width > 45. {
                0.035
            } else {
                0.13
            };
            self.c.transform(
                (b.left + b.right) * k * v.scale / 2.,
                (b.top + b.bottom) * k * v.scale / 2. + v.y,
                1. - v.scale * k,
            );
        }
    }
    pub fn end(&self) {
        self.c.transform(0., 0., 1.)
    }
    pub fn card(&self, id: A, b: R, rad: f32, base: u32) {
        let col = mix(
            mix(base, 0xf0f2ff, self.hot(id) * 0.047),
            0,
            self.press_color(id) * 0.27,
        );
        self.c.rect(b, rad, col);
        self.begin(id, b);
    }
    pub fn button(&self, b: R, title: &str, what: A, primary: bool, sym: u32) {
        let c = self.c;
        let rad = (b.bottom - b.top) / 2.;
        let hot = self.hot(what);
        let down = self.press_color(what);
        let color = if what == A::None { 0x798699 } else { TEXT };
        if what == A::None {
            c.rect(b, rad, 0x163675)
        } else if what == A::Confirm && self.a.popup.as_ref().is_some_and(|p| p.action == A::Clean)
        {
            c.rect(b, rad, mix(mix(0xe53950, 0xff505d, hot), 0xaf1932, down))
        } else if primary {
            c.rect(b, rad, mix(mix(0x266bef, 0x367bfa, hot), 0x1d56c6, down))
        } else {
            c.rect(b, rad, mix(mix(DIM, 0xf0f2ff, 0.047 * hot), 0, 0.27 * down))
        }
        self.begin(what, b);
        let size = if what == A::Start || b.bottom - b.top == 43. && self.a.page == 3 {
            14.
        } else {
            13.
        };
        let mut text = b;
        if sym > 0 {
            let x = ((b.left + b.right - c.measure(title, size, true) - 24.) / 2. + 8.)
                .max(b.left + 11.);
            if sym < 14 {
                c.symbol(sym as usize, x, b.top + rad, 18., color, 2.1)
            } else {
                c.glyph(sym, x, b.top + rad, 15., color)
            }
            text.left += if what == A::Start { 27. } else { 23. };
        }
        c.center(title, text, size, color);
        self.end()
    }
    pub fn tiny(&self, id: A, x: f32, y: f32, sym: u32, tone: u32) {
        let c = self.c;
        self.begin(id, r(x - 18., y - 18., 36., 36.));
        let col = mix(mix(tone, TEXT, self.hot(id)), BLUE, self.press_color(id));
        if sym < 14 {
            c.symbol(sym as usize, x + self.hot(id) * 1.8, y, 20., col, 2.1)
        } else {
            c.glyph(sym, x, y, 16., col)
        }
        self.end()
    }
    pub fn segments(&self, b: R, titles: &[&str], value: usize, f: fn(usize) -> A) {
        let a = self.a;
        let c = self.c;
        let h = b.bottom - b.top;
        c.rect(b, h / 2., 0x202023);
        if matches!(f(0), A::Cat(_))
            && a.categories.running
            && a.transition().0 == (0., 1.)
            && b.top >= 64.
        {
            c.remember(1, b);
        }
        self.segment_content(b, titles, value, f)
    }
    pub fn segment_content(&self, b: R, titles: &[&str], value: usize, f: fn(usize) -> A) {
        let (a, c) = (self.a, self.c);
        let step = (b.right - b.left - 6.) / titles.len() as f32;
        let h = b.bottom - b.top;
        let i = a.slide(f(value), value);
        let main = matches!(f(0), A::Cat(_));
        let mut x = i * step;
        if main {
            self.cat.set(b);
            let l = &a.categories;
            x = if l.running || l.rise > 0. {
                (l.x.value as f32).clamp(0., step * (titles.len() - 1) as f32)
            } else {
                value as f32 * step
            };
            self.lens(l, b, 3., step, x, false)
        } else {
            let thumb = r(b.left + 3. + x, b.top + 3., step, h - 6.);
            c.edge(
                thumb,
                h * 0.5 - 3.,
                1.,
                90.,
                &[(0., 0xffffff, 0.15), (1., 0xffffff, 0.12)],
            );
            c.grad(
                r(b.left + 4. + x, b.top + 4., step - 2., h - 8.),
                h * 0.5 - 3.,
                0x48484e,
                0x37373d,
                true,
            )
        }
        for (j, s) in titles.iter().enumerate() {
            let cell = r(b.left + 3. + step * j as f32, b.top, step, h);
            self.hit(cell, f(j));
            let active = if main {
                mix(TEXT, 0x98ccff, a.categories.lift.value as f32)
            } else {
                TEXT
            };
            c.center(
                s,
                if matches!(f(0), A::Installed(_)) {
                    r(cell.left, cell.top + 1., step, h)
                } else {
                    cell
                },
                13.,
                mix(0xb5b5be, active, smooth(1. - (j as f32 - x / step).abs())),
            )
        }
    }
    fn lens(&self, l: &Lens, b: R, inset: f32, step: f32, x: f32, main: bool) {
        let c = self.c;
        let raised = if self.a.anim() {
            (l.lift.value as f32).clamp(-0.06, 1.12)
        } else {
            0.
        };
        let stretch = (l.stretch.value as f32).clamp(if main { -0.085 } else { -0.07 }, 0.247);
        let room = x.min(b.right - b.left - 2. * inset - step - x);
        let sx = (1. + 0.043 * raised + stretch)
            .min(1. + 2. * (room + if main { 3.4 } else { 1.8 }) / step);
        let sy = 1. + if main { 0.067 } else { 0.057 } * raised - 0.49 * stretch;
        let h = (b.bottom - b.top - inset * 2.) * sy;
        let w = step * sx;
        let rect = r(
            b.left + inset + x + (step - w) / 2.,
            (b.top + b.bottom - h) / 2. - raised * if main { 1.05 } else { 0.58 },
            w,
            h,
        );
        let a = if main { self.a.bar_alpha } else { 1. };
        if self.a.opaque {
            c.tint(rect, h / 2., 0x494a51, a)
        } else {
            c.lens(rect, a, main, step, x)
        }
        c.edge(
            rect,
            h / 2.,
            0.9,
            61.,
            &[
                (0., 0xffffff, 137. * a / 255.),
                (0.34, 0xffffff, 24. * a / 255.),
                (0.67, 0xffffff, 13. * a / 255.),
                (1., 0xffffff, 96. * a / 255.),
            ],
        );
    }
    pub fn field(&self, b: R, hint: &str) {
        let a = self.a;
        let c = self.c;
        let input = &a.inputs[a.page];
        let middle = (b.top + b.bottom) / 2.;
        let t = (b.bottom - b.top) / 2.;
        self.hit(b, A::Field);
        let frame = if a.page == 4 {
            r(
                b.left,
                b.top - 0.75,
                b.right - b.left,
                b.bottom - b.top + 1.,
            )
        } else if a.page == 3 {
            r(b.left, b.top, b.right - b.left, b.bottom - b.top + 0.95)
        } else {
            b
        };
        c.rect(
            r(
                frame.left + 0.9,
                frame.top + 0.9,
                frame.right - frame.left - 1.8,
                frame.bottom - frame.top - 1.8,
            ),
            t - 0.9,
            if a.page == 4 {
                mix(0x222226, 0x292930, self.hot(A::Field))
            } else {
                DIM
            },
        );
        let stroke = if a.page == 4 {
            mix(
                0x3b3b40,
                0x518fef,
                if input.focus {
                    1.
                } else {
                    0.20 * self.hot(A::Field)
                },
            )
        } else {
            0x3a3a40
        };
        c.edge(frame, t, 1., 90., &[(0., stroke, 1.), (1., stroke, 1.)]);
        if a.page == 4 {
            c.glyph(0xe71b, b.left + 28., middle, 16., SOFT)
        } else {
            c.symbol(5, b.left + 24., middle, 16., SOFT, 1.6)
        }
        let x = b.left + if a.page == 4 { 48. } else { 44. };
        let end = if a.page == 4 {
            b.right - if input.s.is_empty() { 186. } else { 216. }
        } else {
            b.right - 17.
        };
        let field = r(x, b.top, end - x, b.bottom - b.top);
        self.field.set(field);
        c.clip(field);
        let pos = |i: usize| c.measure(&input.s[..i], 15., false);
        let caret = pos(input.caret);
        let start = x - (caret - (end - x - 3.)).max(0.);
        if input.focus && input.caret != input.anchor {
            let p = pos(input.anchor);
            c.rect(
                r(start + p.min(caret), middle - 10., (p - caret).abs(), 20.),
                2.,
                0x26538f,
            )
        }
        if input.s.is_empty() && !input.focus {
            c.label(
                hint,
                x,
                middle + if a.page == 4 { 0. } else { 1. },
                14.,
                0xa0a6bc,
                false,
            )
        } else {
            c.text(
                &input.s,
                r(start, b.top, (end - start).max(40000.), b.bottom - b.top),
                15.,
                TEXT,
                0,
                0,
            )
        }
        if input.focus && input.caret == input.anchor && (a.now * 2.) as u32 % 2 == 0 {
            c.line(
                start + caret + 1.,
                middle - 10.,
                start + caret + 1.,
                middle + 10.,
                TEXT,
                1.,
            )
        }
        c.pop();
        if a.page == 4 && !input.s.is_empty() {
            self.tiny(A::Clear, b.right - 195., middle, 0xe711, SOFT)
        }
    }
    pub fn folder(&self, x: f32, y: f32, scale: f32, i: usize) {
        let c = self.c;
        let (up, low, id) = [
            (0x71d7ff, 0x2689fe, 4),
            (0xffc86b, 0xff8139, 11),
            (0xc4a3ff, 0x8753ef, 12),
            (0x6adcc4, 0x13a987, 10),
            (0xff92aa, 0xf8416a, 3),
        ][i];
        c.folder_art(x, y, scale, up, low, id);
    }
    pub fn check(&self, id: A, x: f32, y: f32, enabled: bool) {
        let c = self.c;
        let a = self.a;
        let t = if a.anim() && a.last_action == id {
            smooth((a.now - a.action_at) / 0.19)
        } else {
            1.
        };
        let k = if enabled { t } else { 1. - t };
        let u = if a.anim() && a.last_action == id {
            1. - ((a.now - a.action_at) / 0.255).clamp(0., 1.)
        } else {
            0.
        };
        let rad = 9.825
            * (1.
                - (if enabled { 0.22 } else { 0.10 })
                    * (u * u * u - 1.12 * u * (u * std::f32::consts::PI).sin()));
        c.dot(x, y, rad, mix(BG, 0x2674f6, k));
        c.rim(
            r(x - rad, y - rad, 2. * rad, 2. * rad),
            rad,
            mix(mix(0x73757d, 0x9bc9ff, self.hot(id)), 0x3684ff, k),
            1.,
            1.35,
        );
        if k > 0. {
            let u = (k * 3.).min(1.);
            c.line(x - 4.6, y, x - 4.6 + 3.3 * u, y + 3.3 * u, TEXT, 1.8);
            let u = ((k - 0.33) * 1.5).max(0.);
            c.line(
                x - 1.3,
                y + 3.3,
                x - 1.3 + 6. * u,
                y + 3.3 - 7. * u,
                TEXT,
                1.8,
            )
        }
    }
    pub fn shell(
        &self,
        layer: Option<&windows::Win32::Graphics::Direct2D::ID2D1BitmapRenderTarget>,
    ) {
        let a = self.a;
        let c = self.c;
        let h = c.h;
        let w = c.w;
        #[cfg(feature = "checks")]
        crate::window::pace::mark(a, 2);
        c.prepare_plate(a, layer);
        #[cfg(feature = "checks")]
        crate::window::pace::mark(a, 4);
        c.fade(r(0., h - 115., w, 115.), 0., (INK, 0.), (INK, 0.9), true);
        c.rect(r(0., 0., w, 44.), 0., INK);
        c.fade(r(0., 44., w, 17.), 0., (INK, 1.), (INK, 0.), true);
        self.begin(A::Nav(0), r(26., 9., 98., 40.));
        if !a.intro {
            c.icon("", r(29., 13., 34., 34.), 1.)
        }
        c.label("Orbit", 71., 30., 20., TEXT, true);
        self.end();

        c.rect(
            r(w - 176., 13., 38., 34.),
            17.,
            mix(0x212124, 0x34343a, self.hot(A::Nav(6))),
        );
        self.begin(A::Nav(6), r(w - 176., 13., 38., 34.));
        c.symbol(
            6,
            w - 157.,
            30.,
            20.,
            if a.page == 6 { 0xff6683 } else { TEXT },
            1.85,
        );
        self.end();
        for (i, id) in [A::Min, A::Max, A::Close].iter().enumerate() {
            self.tiny(
                *id,
                w - 106.5 + 37. * i as f32,
                30.,
                [0xe921, 0xe922, 0xe8bb][i],
                SOFT,
            )
        }
        self.dock();
        #[cfg(feature = "checks")]
        crate::window::pace::mark(a, 5);
        if a.intro {
            self.launch_logo();
        }
    }
    pub fn launch_logo(&self) {
        let (a, c) = (self.a, self.c);
        let (w, h) = (c.w, c.h);
        {
            let t = a.now * 1000.;
            let u = cubic(t / 340., 0.19, 0.76, 0.25, 1.);
            let s = (h * 0.17).clamp(108., 136.);
            let side = if t <= 340. {
                s * (0.84 + 0.16 * u)
            } else {
                s + (34. - s) * cubic((t - 340.) / 540., 0.4, 0., 0.17, 1.)
            };
            let x = w / 2. + (46. - w / 2.) * cubic((t - 315.) / 435., 0.34, 0., 0.17, 1.);
            let y = h / 2.
                + 5. * (1. - u)
                + (30. - h / 2.) * cubic((t - 340.) / 540., 0.4, 0., 0.23, 1.);
            c.tint(
                r(0., 0., w, h),
                0.,
                INK,
                1. - cubic((t - 610.) / 270., 0.38, 0., 0.25, 1.),
            );
            c.icon(
                "",
                r(x - side / 2., y - side / 2., side, side),
                0.12 + 0.88 * cubic(t / 220., 0.22, 0.48, 0.26, 1.),
            );
        }
    }
    pub fn dock(&self) {
        let (a, c, w, h) = (self.a, self.c, self.c.w, self.c.h);
        let x = w / 2. - 243.5;
        let y = h - 85.;
        let b = r(x, y, 487., 69.);
        c.shadow(b);
        c.plate(b);
        c.rim_light(b, 34.5, 1.1);
        if a.dock.running && a.transition().0 == (0., 1.) {
            c.remember(0, b);
        }
        self.dock_content()
    }
    pub fn dock_content(&self) {
        let (a, c) = (self.a, self.c);
        let (x, y) = (c.w / 2. - 243.5, c.h - 85.);
        let b = r(x, y, 487., 69.);
        let shift = (a.dock.x.value as f32).clamp(0., 380.);
        self.lens(&a.dock, b, 6., 95., shift, true);
        for (i, name) in ["Início", "Espaço", "Otimizar", "Apps", "Downloads"]
            .iter()
            .enumerate()
        {
            let left = x + 6. + 95. * i as f32;
            let k = if a.page >= 5 && !a.in_dock() && a.drag.is_none() {
                0.
            } else {
                smooth(1. - (i as f32 - shift / 95.).abs())
            };
            let emphasis = if a.anim() {
                k * (a.dock.lift.value as f32).clamp(-0.06, 1.12)
            } else {
                0.
            };
            let color = mix(0xe6e6ea, COLORS[i], k);
            c.symbol(
                i,
                left + 47.5,
                y + 25.5 - emphasis * 1.85,
                23. * (1. + 0.098 * emphasis),
                color,
                2.05,
            );
            c.center(
                name,
                r(left, y + if c.dpi > 144. { 38.92 } else { 38.42 }, 95., 18.),
                11.5,
                color,
            );
            self.hit(r(left, y, 95., 69.), A::Nav(i));
        }
    }
    pub fn popup(&self) -> f32 {
        let c = self.c;
        let a = self.a;
        if let Some((i, x, y)) = a.context {
            self.hits.borrow_mut().clear();
            let x = x.min(c.w - 212.);
            let y = y.min(c.h - 94.);
            c.rect(r(x, y, 205., 88.), 18., 0x29292e);
            c.rim(r(x, y, 205., 88.), 18., TEXT, 0.28, 1.);
            for (j, (label, id)) in [
                ("Copiar caminho", A::Copy(i)),
                ("Mostrar no Explorador", A::ContextOpen(i)),
            ]
            .iter()
            .enumerate()
            {
                let b = r(x + 6., y + 6. + 38. * j as f32, 193., 37.);
                self.hit(b, *id);
                c.tint(b, 12., TEXT, self.hot(*id) * 0.08);
                c.center(label, b, 14., TEXT)
            }
        }
        let Some(p) = &a.popup else { return 0. };
        self.hits.borrow_mut().clear();
        c.tint(r(0., 0., c.w, c.h), 0., 0, 0.35);
        let mut lines = vec![];
        for line in p.body.lines() {
            let mut s = String::new();
            for word in line.split_whitespace() {
                if !s.is_empty() && c.measure(&format!("{s} {word}"), 15., false) > 409. {
                    lines.push(s);
                    s = String::new()
                }
                if !s.is_empty() {
                    s.push(' ')
                }
                s.push_str(word)
            }
            lines.push(s)
        }
        let height = lines.len() as f32 * 21.;
        let vh = height.min((c.h * 0.48).min(340.));
        let y = (c.h - vh - 158.) / 2.;
        let x = c.w / 2. - 233.;
        let b = r(x, y, 466., vh + 158.);
        c.rect(b, 29., DIM);
        c.rim(b, 29., TEXT, 0.28, 1.);
        c.label(&p.title, x + 26., y + 40., 23., TEXT, true);
        c.clip(r(x + 22., y + 65., 422., vh));
        for (i, s) in lines.iter().enumerate() {
            c.label(
                s,
                x + 26.,
                y + 75. + i as f32 * 21. - p.offset,
                15.,
                0xd5d5db,
                false,
            )
        }
        c.pop();
        if p.action == A::None {
            self.button(r(x + 26., y + 89. + vh, 414., 43.), "OK", A::OK, true, 0)
        } else {
            self.button(
                r(x + 26., y + 89. + vh, 202., 43.),
                "Cancelar",
                A::OK,
                false,
                0,
            );
            self.button(
                r(x + 238., y + 89. + vh, 202., 43.),
                &p.button,
                A::Confirm,
                true,
                0,
            )
        }
        height - vh
    }
}
