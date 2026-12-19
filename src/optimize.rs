//! Energy and Windows shortcuts share the materials used in temporary review.
use crate::{
    cleanup::{fit, panel, tile},
    draw::*,
    model::A,
    ui::View,
};

const SECOND: u32 = 0xaaaab2;
const LINE: u32 = 0x333338;
const LINKS: [(&str, &str, (u32, u32)); 4] = [
    (
        "Inicialização",
        "Apps que abrem ao entrar no Windows",
        (0xbf9aff, 0x8351ed),
    ),
    (
        "Sensor de armazenamento",
        "Configure a limpeza automática do disco",
        (0x6bcaff, 0x206ff7),
    ),
    (
        "Energia e bateria",
        "Defina quando a tela apaga e o PC entra em suspensão",
        (0xffcc59, 0xf8801b),
    ),
    (
        "Modo de Jogo",
        "Ative ou desative o Modo de Jogo",
        (0x5addb8, 0x0caa80),
    ),
];

fn setting_icon(c: &Canvas, i: usize, x: f32, y: f32) {
    tile(c, x, y, 35., 10., LINKS[i].2);
    let line = |u: f32, v: f32, p: f32, q: f32| c.line(x + u, y + v, x + p, y + q, 0xffffff, 1.9);
    let rim = |dx: f32, dy: f32, w: f32, h: f32, rad: f32| {
        c.rim(r(x + dx, y + dy, w, h), rad, 0xffffff, 1., 1.65)
    };
    match i {
        0 => {
            let point = |i: f32| {
                let (s, t) = (0.59 + i * (std::f32::consts::TAU - 1.18) / 24.).sin_cos();
                (8.4 * s, 1. - 8.4 * t)
            };
            for j in 0..24 {
                let (a, b) = point(j as f32);
                let (u, v) = point(j as f32 + 1.);
                line(a, b, u, v)
            }
            line(0., -9., 0., 0.3);
        }
        1 => {
            rim(-9., -8., 18., 16., 3.);
            line(-8.5, 1., 8.5, 1.);
            c.dot(x + 5.2, y + 4.4, 1.25, 0xffffff);
            line(-5., 4.4, -2.3, 4.4);
        }
        2 => {
            rim(-10., -5.9, 18., 11.8, 2.4);
            c.rect(r(x - 7.5, y - 3.4, 10.2, 6.8), 1.25, 0xffffff);
            line(10.6, -1.55, 10.6, 1.55);
        }
        _ => {
            rim(-10.3, -6.9, 20.6, 13.8, 5.);
            line(-7.5, 0., -2.6, 0.);
            line(-5., -2.5, -5., 2.5);
            c.dot(x + 3.6, y + 1.7, 1.4, 0xffffff);
            c.dot(x + 6.5, y - 1.7, 1.4, 0xffffff);
        }
    }
}
impl View<'_> {
    fn power_button(&self, id: A, b: R, title: &str, expansion: Option<f32>) {
        let c = self.c;
        let cy = (b.top + b.bottom) * 0.5;
        self.begin(id, b);
        let hot = self.hot(id);
        c.rect(
            b,
            18.,
            mix(mix(0x303035, 0x45454b, hot), 0x19191d, self.press_color(id)),
        );
        c.edge(
            b,
            18.,
            0.8,
            90.,
            &[(0., 0xffffff, 0.11), (1., 0xffffff, 0.02)],
        );
        if let Some(k) = expansion {
            let mid = b.right - 24.;
            let dy = 2.4 - 4.8 * k;
            let col = mix(0xcbcbd3, TEXT, hot);
            c.line(mid - 5.3, cy - dy, mid, cy + dy, col, 1.85);
            c.line(mid, cy + dy, mid + 5.3, cy - dy, col, 1.85);
            c.center(
                title,
                r(b.left + 7., cy - 18., b.right - b.left - 36., 36.),
                14.,
                TEXT,
            );
        } else {
            c.center(title, b, 14., BLUE);
        }
        self.end();
    }
    pub fn energy_card(&self, x: f32, y: f32, w: f32) -> f32 {
        let (a, c) = (self.a, self.c);
        let state = &a.power;
        let f = state.fraction(a.now, a.anim());
        let end = x + w;
        let head = if c.h < 706. { 82. } else { 94. };
        let row = if c.h < 706. { 43. } else { 49. };
        let count = a.plans.len();
        let inner = if count > 1 {
            (row * count as f32 + 12.) * f
        } else {
            0.
        };
        let bottom = y + head + inner;
        if bottom < 0. || y > c.h {
            return bottom;
        }
        panel(c, r(x, y, w, head + inner));
        let cy = y + head * 0.5;
        let undo = a.undo.is_some() && a.plans.iter().skip(1).any(|p| Some(p.0) == a.undo);
        let can_change = count > 1 && !state.applying;
        let id = if can_change { A::Plans } else { A::None };
        let hot = self.hot(id);

        tile(c, x + 48., cy, 50., 14.5, (0xffce52, 0xf57c11));
        c.symbol(2, x + 48., cy, 31. + hot * 1., 0xffffff, 2.75);
        c.label("Plano de energia", x + 89., cy - 11., 19., TEXT, true);
        let available = w - if undo { 382. } else { 265. };
        if let Some((_, active)) = a.plans.first() {
            if state.applying {
                c.label("Alterando plano…", x + 89., cy + 13., 14., SECOND, false);
            } else {
                c.dot(x + 94., cy + 13., 4., 0x46d990);
                let name = if active.trim().is_empty() {
                    "Plano atual"
                } else {
                    active
                };
                c.label(
                    &fit(c, name, available, 14., false),
                    x + 106.,
                    cy + 13.,
                    14.,
                    0xc1c1c8,
                    false,
                );
            }
        } else {
            c.label(
                if state.pending {
                    "Consultando o Windows…"
                } else {
                    "Nenhum plano disponível"
                },
                x + 89.,
                cy + 13.,
                14.,
                SECOND,
                false,
            );
        }
        if can_change {
            let active = !state.pending;
            self.power_button(
                if active { id } else { A::None },
                r(end - 138., cy - 18., 115., 36.),
                if state.open { "Fechar" } else { "Alterar" },
                Some(f),
            );
            if undo {
                self.power_button(
                    if active { A::Undo } else { A::None },
                    r(end - 249., cy - 18., 102., 36.),
                    "Desfazer",
                    None,
                );
            }
        } else if !state.applying && !state.pending {
            self.power_button(
                A::EnergySettings,
                r(end - 153., cy - 18., 130., 36.),
                "Abrir ajustes",
                None,
            );
        }
        if inner > 0. {
            let top = y + head - 1.;
            c.clip(r(x + 10., top, w - 20., inner));
            c.rect(r(x + 23., top, w - 46., 1.), 0., LINE);
            for (i, (_, name)) in a.plans.iter().enumerate() {
                let t = top + 3. + row * i as f32;
                if t >= bottom || t >= c.h {
                    break;
                }
                if t + row < 0. {
                    continue;
                }
                let center = t + row * 0.5;
                let active = i == 0;
                let id = if active || !state.open || state.pending || t + row > bottom {
                    A::None
                } else {
                    A::Plan(i)
                };
                let b = r(x + 11., t + 2., w - 22., row - 4.);
                self.begin(id, b);
                if active {
                    c.tint(b, 14., 0x3089ff, 0.10);
                } else {
                    c.tint(b, 14., 0xffffff, 0.053 * self.hot(id));
                    c.tint(b, 14., 0, self.press_color(id) * 0.24);
                }
                let dx = if a.anim() { self.hot(id) * 2. } else { 0. };
                let name = if name.trim().is_empty() {
                    format!("Plano {}", i + 1)
                } else {
                    fit(c, name, w - 196., 15., true)
                };
                if active {
                    c.dot(x + 44., center, 10., 0x3089ff);
                    c.line(x + 39.5, center, x + 42.7, center + 3.2, 0xffffff, 1.9);
                    c.line(
                        x + 42.7,
                        center + 3.2,
                        x + 48.7,
                        center - 3.6,
                        0xffffff,
                        1.9,
                    );
                    c.right("Ativo", end - 29., center, 14., BLUE, true);
                } else {
                    c.rim(
                        r(x + 34.5, center - 9.5, 19., 19.),
                        9.5,
                        mix(0x65656d, BLUE, self.hot(id)),
                        1.,
                        1.4,
                    );
                }
                c.label(&name, x + 68. + dx, center, 15., TEXT, true);
                self.end();
            }
            c.pop();
        }
        bottom
    }
    pub fn windows_card(&self, x: f32, y: f32, w: f32) -> f32 {
        let (a, c) = (self.a, self.c);
        let dense = c.h < 747.;
        let cols = if dense { 2 } else { 1 };
        let head = if dense { 47. } else { 51. };
        let row = if dense {
            55.
        } else {
            ((c.h - 531.) / 4.).clamp(53., 58.)
        };
        let h = head + (4 / cols) as f32 * row + 12.;
        let cw = w / cols as f32;
        if y > c.h || y + h < 0. {
            return y + h;
        }
        panel(c, r(x, y, w, h));
        c.label(
            "Ajustes do Windows",
            x + 24.,
            y + head * 0.57,
            19.,
            TEXT,
            true,
        );
        for (i, (title, hint, _)) in LINKS.iter().enumerate() {
            let t = y + head + row * (i / cols) as f32;
            let x = x + (i % cols) as f32 * cw;
            let hint = if dense {
                [
                    "Apps que iniciam com o Windows",
                    "Limpeza automática do disco",
                    "Tela e suspensão",
                    "Prioridade para jogos",
                ][i]
            } else {
                *hint
            };
            if t + row < 0. || t > c.h {
                continue;
            }
            let id = A::Settings(i);
            let v = a.response(id);
            let b = r(x + 10., t + 2., cw - 20., row - 4.);
            if i >= cols {
                c.rect(r(x + 78., t - 0.5, cw - 103., 1.), 0., LINE)
            }
            self.begin(id, b);
            c.tint(b, 15., 0xffffff, v.hover * 0.052);
            c.tint(b, 15., 0, v.ink * 0.215);
            let cy = t + row * 0.5;
            let dx = if a.anim() { v.hover * 1.6 } else { 0. };
            setting_icon(c, i, x + 43. + dx, cy);
            c.label(title, x + 78. + dx, cy - 10., 15., TEXT, true);
            c.label(
                hint,
                x + 78. + dx,
                cy + 10.,
                13.,
                mix(SECOND, 0xccccd5, v.hover),
                false,
            );
            c.symbol(
                8,
                x + cw - 38. + v.arrow * 0.86,
                cy - v.arrow * 0.86,
                19.,
                mix(0x96969f, BLUE, v.hover),
                2.1,
            );
            self.end();
        }
        y + h
    }
}
