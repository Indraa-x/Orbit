use crate::{draw::*, model::*, os, ui::View};
impl View<'_> {
    pub fn page(&self) -> f32 {
        let y = match self.a.page {
            0 => self.home(),
            1 => self.storage(),
            2 => self.optimize(),
            3 => self.catalog(),
            4 => self.downloads(),
            5 => self.assistant(),
            _ => self.settings(),
        };
        (y + self.a.scroll
            + if matches!(self.a.page, 0 | 2 | 4) {
                101.
            } else {
                123.
            }
            - self.h)
            .max(0.)
    }
    fn chart(&self, j: usize, b: R) {
        let a = self.a;
        let c = self.c;
        let y = (b.bottom + b.top) / 2.;
        let pad = if self.h < 730. { 12. } else { 20. };
        let x = b.left + pad;
        let color = [GREEN, 0x83baff][j];
        let small = self.h < 730.;
        c.rect(b, 26., 0x19191c);
        c.glyph([0xe950, 0xe964][j], x + 8., y - 32., 16., color);
        c.label(
            ["Processador", "Memória"][j],
            x + 24.,
            y - 31.,
            15.,
            TEXT,
            true,
        );
        let st = &a.stats;
        c.label(
            &format!("{:0.0}%", [st.cpu, st.mem][j]),
            x,
            y + 3.,
            if small { 26. } else { 32. },
            TEXT,
            true,
        );
        let sub = if j == 0 {
            "Uso atual".into()
        } else {
            format!(
                "{} de {}",
                size((st.ram - st.free) as i64),
                size(st.ram as i64)
            )
        };
        c.label(&sub, x, y + 33., 12.5, SOFT, false);
        let q = &a.chart[j];
        if q.is_empty() {
            return;
        }
        let end = b.right - pad - 5.;
        let w = end - x - 136.;
        let height = if small { 37. } else { 56. };
        let base = y + height / 2. + 5.;
        let step = w / (q.len() - 1).max(6) as f32;
        let mn = if j == 0 {
            0.
        } else {
            (q.iter().copied().fold(100., f32::min) - 8.).max(0.)
        };
        let mx = q.iter().copied().fold(0., f32::max);
        let mx = if j == 0 {
            (mx + 6.).max(30.)
        } else {
            (mx + 8.).min(100.)
        };
        let get = |v: f32| base - (v - mn) * height / (mx - mn);
        let mid = get(q.iter().sum::<f32>() / q.len() as f32);
        for i in 0..(w / 8.) as i32 {
            c.rect(r(end - w + i as f32 * 8., mid - 0.5, 3., 1.), 0., 0x363639)
        }
        let mut points = [pt(0., 0.); 36];
        let phase = if a.anim() {
            (((a.now - a.sampled) / 0.46).clamp(0., 1.) * std::f32::consts::FRAC_PI_2).sin()
        } else {
            1.
        };
        let n = q.len().min(points.len());
        for i in 0..n {
            let prev = q[i.saturating_sub(1)];
            points[i] = pt(
                end - (n - 1 - i) as f32 * step,
                get(prev + (q[i] - prev) * phase),
            );
        }
        let _ = c.series(&points[..n], base + 7., color);
        let py = points[n - 1].y;
        c.tint(r(end - 6., py - 6., 12., 12.), 6., color, 48. / 255.);
        c.dot(end, py, 3.4, color)
    }
    pub fn refresh_charts(&self) {
        let small = self.h < 730.;
        let y = self.y + if small { 56. } else { 89. };
        let tx = self.x + (self.w - 17.) * 1.65 / 2.65 + 17.;
        let half = if small { 105. } else { 139.5 };
        let cw = self.w + self.x - tx;
        let b = r(tx - 2., y - 2., cw + 4., half * 2. + 20.);
        self.c.clip(b);
        self.c.rect(b, 0., INK);
        for j in 0..2 {
            self.chart(j, r(tx, y + j as f32 * (half + 16.), cw, half))
        }
        self.c.pop();
    }
    fn home(&self) -> f32 {
        let c = self.c;
        let a = self.a;
        let (x, w) = (self.x, self.w);
        let small = self.h < 730.;
        let y = self.y - if small { 14. } else { 0. };
        c.label(&os::date(), x, y + 10., 15., SOFT, true);
        c.label(
            "Visão geral",
            x,
            y + if small { 40. } else { 45. },
            if small { 31. } else { 37. },
            TEXT,
            true,
        );
        c.dot(x + w - 59., y + 53.5, 3.5, GREEN);
        c.right("Ao vivo", x + w - 3., y + 54., 13., SOFT, true);
        let y = y + if small { 70. } else { 89. };
        let h = if small { 226. } else { 295. };
        let width = (w - 17.) * 1.65 / 2.65;
        c.angled(
            r(x, y, width, h),
            30.,
            20.,
            &[(0., 0x251b1d, 1.), (0.57, 0x1c191c, 1.), (1., 0x19191c, 1.)],
        );
        let tx = x + width + 17.;
        let half = (h - 16.) / 2.;
        for j in 0..2 {
            self.chart(j, r(tx, y + j as f32 * (half + 16.), w - width - 17., half))
        }
        let disk = &a.disks[a.disk];
        let used = disk.total.saturating_sub(disk.free);
        let frac = used as f32 / disk.total.max(1) as f32;
        let k = ((h - 28.) / 276.).min(((width - 28.) * 1.3 / 2.3 - 14.) / 276.);
        let cx = x + 14. + ((width - 28.) * 1.3 / 2.3 - 14.) / 2.;
        let cy = y + h / 2.;
        let pos = |t: f32, d: f32| {
            let angle = (125. + 290. * t).to_radians();
            (cx + angle.cos() * d * k, cy + angle.sin() * d * k)
        };
        let f = if a.anim() {
            frac * (1. - (1. - ((a.now - a.change.max(0.)) / 1.03).clamp(0., 1.)).powi(3))
        } else {
            frac
        };
        let _ = c.gauge(cx, cy, k, f);
        for i in 0..=60 {
            let t = i as f32 / 60.;
            let major = i % 5 == 0;
            let (u, v) = pos(t, 103.);
            let (p, q) = pos(t, if major { 94. } else { 99. });
            c.rule(
                u,
                v,
                p,
                q,
                if major { 0xaba5ab } else { 0x59545c },
                if major { 1.9 * k } else { 1.35 * k },
            )
        }
        let (u, v) = pos(f, 122.);
        if f > 0.02 {
            c.dot(u, v, 3.5 * k, 0xffe7ea)
        }
        c.symbol(1, cx, cy - 50. * k, 24. * k, 0xf6ab91, 1.9);
        c.center(
            &format!("{:0.0}%", frac * 100.),
            r(cx - 99., cy - 32. * k, 198., 62. * k),
            52. * k,
            TEXT,
        );
        c.center(
            "em uso",
            r(cx - 65., cy + 30. * k, 130., 24. * k),
            15. * k,
            SOFT,
        );
        let b = r(cx - 46. * k, cy + 96. * k, 92. * k, 31. * k);
        self.card(A::Nav(6), b, 16. * k, 0x3a3638);
        c.center(
            &format!(
                "Disco {}",
                disk.path.display().to_string().trim_end_matches('\\')
            ),
            r(b.left, b.top, 75. * k, 31. * k),
            14. * k,
            TEXT,
        );
        c.glyph(0xe70d, cx + 29. * k, cy + 111. * k, 10. * k, SOFT);
        self.end();
        let left = x + 14. + (width - 28.) * 1.3 / 2.3 + 8.;
        let right = x + width - 27.;
        let len = (right - left).min(218.);
        let left = (left + right - len) / 2.;
        let end = left + len;
        let s = if small { 0.82 } else { 1. };
        c.label("Espaço livre", left, cy - 88. * s, 15., SOFT, true);
        c.label(
            &size(disk.free as i64),
            left,
            cy - 53. * s,
            if small { 30. } else { 36. },
            TEXT,
            true,
        );
        for (i, (name, amt)) in [("Usado", used), ("Total", disk.total)].iter().enumerate() {
            let sy = cy + (i as f32 * 27. - 5.) * s;
            c.label(name, left, sy, 14., SOFT, false);
            c.right(&size(*amt as i64), end, sy, 15., TEXT, true)
        }
        let b = r(left, cy + 55. * s, len, 43.);
        let id = A::ScanDrive(a.disk);
        let hover = self.hot(id);
        let down = self.press_color(id);
        c.angled(
            b,
            22.,
            80.,
            &[
                (0., mix(mix(0x398aff, 0x4896ff, hover), 0x2366d9, down), 1.),
                (1., mix(mix(0x205ce3, 0x2868f2, hover), 0x1946b8, down), 1.),
            ],
        );
        self.begin(id, b);
        c.label(
            if a.store.busy {
                "Ver análise"
            } else {
                "Analisar disco"
            },
            left + 18.,
            b.top + 22.,
            14.,
            TEXT,
            true,
        );
        c.symbol(7, end - 27. + self.arrow(id), b.top + 21., 18., TEXT, 2.1);
        self.end();
        let t = y + h + if small { 27. } else { 39. };
        c.label("Explorar pastas", x, t, 22., TEXT, true);
        self.begin(A::Choose, r(x + w - 134., t - 16., 134., 33.));
        c.right("Escolher pasta", x + w - 21., t - 1., 14., BLUE, true);
        c.symbol(9, x + w - 9., t - 1., 14., BLUE, 1.9);
        self.end();
        let t = t + if small { 22. } else { 26. };
        let len = (w - 28.) / 3.;
        let ht = if small { 68. } else { 87. };
        for i in 0..3 {
            let l = x + i as f32 * (len + 14.);
            let id = A::Folder(i);
            self.card(
                id,
                r(l, t, len, ht),
                if small { 19. } else { 24. },
                0x1a1a1d,
            );
            let k = if small { 0.76 } else { 46. / 49. };
            self.folder(
                l + if small { 14. } else { 19. },
                t + ht * 0.5 - 24.5 * k,
                k,
                i,
            );
            c.label(
                ["Downloads", "Documentos", "Vídeos"][i],
                l + if small { 68. } else { 83. },
                t + ht * 0.5,
                15.,
                TEXT,
                true,
            );
            c.symbol(
                9,
                l + len - 27. + self.arrow(id),
                t + ht * 0.5,
                17.,
                0x90909b,
                2.1,
            );
            self.end()
        }
        t + ht
    }
    pub(crate) fn catalog_shift(a: &App) -> f32 {
        if a.anim() && matches!(a.last_action, A::Cat(_) | A::Installed(_)) {
            5. * (1. - ((a.now - a.action_at) / 0.235).clamp(0., 1.)).powi(3)
        } else {
            0.
        }
    }
    pub(crate) fn columns(w: f32) -> (usize, f32) {
        let cols: usize = if w + 10. < 827. { 2 } else { 3 };
        (cols, (w + 10.) / cols as f32)
    }
    pub fn app_tile(&self, i: usize, b: R) {
        let a = self.a;
        let c = self.c;
        let (l, y, cw) = (b.left, b.top, b.right - b.left + 10.);
        let p = &a.catalog[i];
        let id = A::Select(i);
        self.card(id, b, 20., BG);
        let moving = a.anim()
            && (a.glide.is_some()
                || a.now - a.change < 0.295
                || (matches!(a.last_action, A::Cat(_) | A::Installed(_))
                    && a.now - a.action_at < 0.235));
        if a.response(id).scale != 0. {
            c.app_icon(p.id, l + 15., y + 15., p.side, p.top, p.bottom);
        } else {
            c.grid_icon(p, i, l + 15., y + 15., moving);
        }
        c.text(p.name, r(l + 67., y, cw - 126., 70.), 15., TEXT, 1, 0);
        self.check(id, b.right - 25.5, y + 35., a.selected.contains(&i));
        self.end()
    }
    fn catalog(&self) -> f32 {
        let a = self.a;
        let c = self.c;
        let (x, y, w) = (self.x, self.y, self.w);
        let end = x + w;
        c.label("Aplicativos", x, y + 24., 35., TEXT, true);
        self.segments(
            r(end - 244., y + 3., 244., 40.),
            &["Catálogo", "Instalados"],
            a.installed as usize,
            A::Installed,
        );
        self.field(r(x, y + 68., w - 134., 44.), "Buscar apps");
        if a.installed {
            self.button(
                r(end - 122., y + 69., 122., 43.),
                "Gerenciar",
                A::Manage,
                false,
                0xe8a7,
            )
        } else {
            let title = if a.selected.is_empty() {
                "Instalar".into()
            } else {
                format!("Instalar ({})", a.selected.len())
            };
            self.button(
                r(end - 122., y + 69., 122., 43.),
                &title,
                if a.selected.is_empty() || a.installing {
                    A::None
                } else {
                    A::Install
                },
                true,
                0,
            );
            self.segments(r(x, y + 126., w, 40.), &CATS, a.cat, A::Cat)
        }
        let q = a.inputs[3].s.trim().to_lowercase();
        let mut t = y + if a.installed { 129. } else { 182. };
        if !a.install_msg.is_empty() {
            c.text(&a.install_msg, r(x, t, w - 212., 30.), 13., GOLD, 0, 0);
            if !a.installing {
                self.button(
                    r(end - 90., t, 90., 31.),
                    "Detalhes",
                    A::InstallDetails,
                    false,
                    0,
                )
            }
            if a.install_msg.contains("indisponível") {
                self.button(
                    r(end - 204., t, 108., 31.),
                    "Obter WinGet",
                    A::GetWinget,
                    false,
                    0,
                )
            }
            t += 43.;
        }
        let settle = a.anim() && matches!(a.last_action, A::Cat(_) | A::Installed(_));
        t += Self::catalog_shift(a);
        let begin = t;
        if a.installed {
            let Some(all) = &a.inventory else {
                c.label(
                    "Consultando o registro do Windows…",
                    x,
                    t + 12.,
                    14.,
                    TEXT,
                    false,
                );
                return t + 24.;
            };
            let list: Vec<_> = all
                .iter()
                .filter(|(s, _)| s.to_lowercase().contains(&q))
                .collect();
            if list.is_empty() {
                c.label(
                    "Nenhum aplicativo encontrado.",
                    x,
                    t + 12.,
                    14.,
                    SOFT,
                    false,
                )
            }
            let height = list.len() as f32 * 49.;
            c.rect(r(x, t, w, height), 20., BG);
            for (i, (name, bytes)) in list.iter().enumerate() {
                let y = t + i as f32 * 49.;
                if y > self.h {
                    break;
                }
                if y < -50. {
                    continue;
                }
                c.text(name, r(x + 18., y, w - 159., 49.), 14., TEXT, 1, 0);
                c.right(
                    &if *bytes > 0 {
                        size(*bytes)
                    } else {
                        "—".into()
                    },
                    end - 18.,
                    y + 24.,
                    14.,
                    SOFT,
                    false,
                );
                if i > 0 {
                    c.rect(r(x + 18., y, w - 36., 1.), 0., EDGE)
                }
            }
            if settle && a.now - a.action_at < 0.165 {
                c.tint(
                    r(x, begin, w, height),
                    0.,
                    INK,
                    0.44 * (1. - ((a.now - a.action_at) / 0.165).clamp(0., 1.)).powi(3),
                )
            }
            return t + height;
        }
        let (cols, cw) = Self::columns(w);
        let mut n = 0;
        for (i, p) in a.catalog.iter().enumerate() {
            if a.cat != 0 && p.group != CATS[a.cat]
                || !q.is_empty() && !format!("{} {}", p.name, p.id).to_lowercase().contains(&q)
            {
                continue;
            }
            let l = x + (n % cols) as f32 * cw;
            let y = t + (n / cols) as f32 * 80.;
            n += 1;
            if y < -140. || y > self.h + 80. {
                continue;
            }
            let b = r(l, y, cw - 10., 70.);
            self.app_tile(i, b);
        }
        if n == 0 {
            c.label(
                "Nenhum aplicativo encontrado.",
                x,
                t + 12.,
                14.,
                SOFT,
                false,
            )
        }
        let height = n.div_ceil(cols) as f32 * 80.;
        if settle && a.now - a.action_at < 0.165 {
            c.tint(
                r(x - 1., begin - 1., w + 2., height),
                0.,
                INK,
                0.44 * (1. - ((a.now - a.action_at) / 0.165).clamp(0., 1.)).powi(3),
            )
        }
        t + height
    }
}
