use crate::{draw::*, model::*, os, ui::View};
impl View<'_> {
    fn bubble(&self, x: f32, y: f32, id: u32, color: u32, small: bool) {
        let n = if small { 17. } else { 20. };
        self.c
            .tint(r(x - n, y - n, n * 2., n * 2.), n * 0.76, color, 30. / 255.);
        self.c.glyph(id, x, y, n.floor(), color)
    }
    fn tile(&self, x: f32, y: f32, title: &str, sub: &str, id: u32, color: u32) {
        self.bubble(x + 41., y, id, color, false);
        self.c.label(title, x + 74., y - 10.6, 15., TEXT, true);
        self.c
            .text(sub, r(x + 74., y, self.w - 247., 24.), 13., SOFT, 0, 0)
    }
    pub fn storage(&self) -> f32 {
        let a = self.a;
        let s = &a.store;
        let c = self.c;
        let (x, w, y) = (self.x, self.w, self.y);
        let end = x + w;
        if s.busy {
            c.label("Analisando", x, y + 24., 35., TEXT, true);
            self.button(
                r(end - 106., y + 3., 106., 40.),
                "Cancelar",
                A::CancelScan,
                false,
                0,
            );
            c.rect(r(x, y + 72., w, 132.), 24., BG);
            c.label("Lendo arquivos…", x + 20., y + 102., 20., TEXT, true);
            c.rect(r(x + 20., y + 137., w - 40., 4.), 2., DIM);
            c.rect(
                r(
                    x + 20. + (w - 190.) * (0.5 + 0.5 * (a.now * 3.).sin()),
                    y + 137.,
                    150.,
                    4.,
                ),
                2.,
                BLUE,
            );
            c.label(
                &format!(
                    "{} arquivos",
                    s.counter.load(std::sync::atomic::Ordering::Relaxed)
                ),
                x + 20.,
                y + 169.,
                14.,
                SOFT,
                false,
            );
            return y + 205.;
        }
        self.button(
            r(end - 139., y + 4., 139., 39.),
            "Escolher pasta",
            A::Choose,
            false,
            0xe8b7,
        );
        let shift = if s.notice.is_empty() {
            0.
        } else {
            c.label(&s.notice, x, y + 60., 13., GOLD, false);
            26.
        };
        let mut t = y + 68.65 + shift;
        if s.current.is_none() || s.show_drives {
            c.label("Espaço", x, y + 24., 35., TEXT, true);
            if s.current.is_some() {
                self.button(
                    r(end - 282., y + 4., 132., 39.),
                    "Última análise",
                    A::Last,
                    false,
                    0,
                )
            }
            for (i, d) in a.disks.iter().enumerate() {
                c.rect(r(x, t, w, 100.), 25., BG);
                let badge = r(x + 23., t + 23., 54., 54.);
                c.angled(badge, 16., 82., &[(0., 0x57bdff, 1.), (1., 0x2060df, 1.)]);
                c.edge(
                    badge,
                    16.,
                    1.,
                    90.,
                    &[(0., 0xffffff, 68. / 255.), (1., 0xffffff, 68. / 255.)],
                );
                c.symbol(1, x + 50., t + 50., 31., TEXT, 1.8);
                c.label(&leaf(&d.path), x + 96., t + 39., 19., TEXT, true);
                c.right(
                    &format!("{} livres de {}", size(d.free as i64), size(d.total as i64)),
                    end - 173.,
                    t + 39.,
                    14.,
                    SOFT,
                    false,
                );
                c.rect(r(x + 96., t + 65., w - 269., 7.), 4., 0x38383e);
                c.grad(
                    r(
                        x + 96.,
                        t + 65.,
                        (w - 269.) * (1. - d.free as f32 / d.total.max(1) as f32),
                        7.,
                    ),
                    4.,
                    0x3787ff,
                    0x72ccff,
                    false,
                );
                self.button(
                    r(end - 138., t + 29., 115., 42.),
                    "Analisar",
                    A::ScanDrive(i),
                    true,
                    0,
                );
                t += 110.;
            }
            c.label("Pastas", x, t + 35.5, 21., TEXT, true);
            t += 63.;
            let visible = a.folders.each_ref().map(|p| p.is_dir());
            let n = visible.iter().filter(|v| **v).count();
            let mut remaining = n;
            c.rect(r(x, t, w, n as f32 * 65. + 7.), 24., BG);
            t += 4.;
            for (i, exists) in visible.into_iter().enumerate() {
                if !exists {
                    continue;
                }
                let id = A::Folder(i);
                let b = r(x + 4., t, w - 8., 64.);
                self.begin(id, b);
                c.tint(b, 16., TEXT, self.hot(id) * 0.04);
                self.folder(x + 22., t + 14., 0.72, i);
                c.label(
                    [
                        "Downloads",
                        "Documentos",
                        "Vídeos",
                        "Codex",
                        "Dados dos apps",
                    ][i],
                    x + 75.,
                    t + 31.5,
                    16.,
                    TEXT,
                    true,
                );
                c.symbol(9, end - 30. + self.arrow(id), t + 32., 17., 0x95959c, 2.1);
                self.end();
                t += 65.;
                remaining -= 1;
                if remaining > 0 {
                    c.rect(r(x + 75., t - 1., w - 91., 1.), 0., EDGE)
                }
            }
            return t + 3.;
        }
        let v = s.current.as_ref().unwrap();
        self.tiny(A::Back, x + 19., y + 21., 0xe72b, SOFT);
        c.text(
            &leaf(&v.root),
            r(x + 46., y, w - 290., 43.),
            32.,
            TEXT,
            1,
            0,
        );
        self.tiny(A::Info, end - 210., y + 21., 0xe946, SOFT);
        self.tiny(A::Reload, end - 170., y + 21., 0xe72c, SOFT);
        let tools = if s.mode == 1 { 38. } else { 0. };
        let bw = (w - 14. - tools) * 2.25 / 3.25;
        t -= 4.;
        self.segments(
            r(x, t, bw, 43.),
            &["Maiores itens", "Arquivos", "Pastas", "Nesta pasta"],
            s.mode,
            A::Mode,
        );
        self.field(r(x + bw + 14., t - 1., w - bw - 14. - tools, 45.), "Buscar");
        if s.mode == 1 {
            self.tiny(
                A::Types,
                end - 19.,
                t + 21.,
                0xe71c,
                if s.types { BLUE } else { SOFT },
            )
        }
        t += 62.;
        if s.types && s.mode == 1 {
            self.segments(
                r(x, t, w, 37.),
                &[
                    "Todos", "Vídeos", "Pacotes", "Imagens", "Sistema", "Áudio", "Outros",
                ],
                s.kind,
                A::Kind,
            );
            t += 50.
        }
        let n = if s.more { 100 } else { 20 };
        if s.visible.is_empty() {
            c.label("Nenhum item encontrado.", x, t + 12., 14., SOFT, false);
            return t + 24.;
        }
        let height = s.visible.len().min(n) as f32 * 57. + 9.;
        c.rect(r(x, t, w, height), 22., BG);
        for (i, item) in s.visible.iter().take(n).enumerate() {
            let l = t + 5. + 57. * i as f32;
            if l < -58. || l > self.h {
                continue;
            }
            if i > 0 {
                c.rect(r(x + 67., l, w - 83., 1.), 0., EDGE)
            }
            let id = A::Result(i);
            let b = r(x + 8., l, w - 60., 56.);
            self.begin(id, b);
            c.tint(b, 15., TEXT, 0.04 * self.hot(id));
            let (sym, tint) = if item.dir {
                (0xe8b7, BLUE)
            } else {
                [
                    (0xe714, 0xff768f),
                    (0xe7b8, 0xb893ff),
                    (0xeb9f, 0xffbc5c),
                    (0xe71d, 0x66b2ff),
                    (0xe8d6, 0x4adeb2),
                    (0xe8a5, 0xa7aab6),
                ][item.category as usize]
            };
            self.bubble(x + 36., l + 28., sym, tint, true);
            let delta = item.prior >= 0 && item.prior != item.size;
            c.text(
                &leaf(&os::path(item)),
                r(x + 67., l, w - if delta { 310. } else { 235. }, 56.),
                15.,
                TEXT,
                1,
                0,
            );
            if delta {
                let z = item.size - item.prior;
                c.right(
                    &format!("{}{}", if z < 0 { "−" } else { "+" }, size(z.abs())),
                    end - 170.,
                    l + 28.,
                    12.,
                    if z > 0 { GOLD } else { GREEN },
                    false,
                )
            }
            c.right(&size(item.size), end - 63., l + 28., 15., SOFT, true);
            self.end();
            self.tiny(A::Reveal(i), end - 30., l + 28., 8, BLUE)
        }
        t += height;
        if s.visible.len() > n || s.more {
            self.button(
                r(x, t + 12., w, 40.),
                if s.more { "Mostrar menos" } else { "Ver mais" },
                A::More,
                false,
                0,
            );
            t += 52.
        }
        t
    }
    pub fn optimize(&self) -> f32 {
        let c = self.c;
        let (x, w, y) = (self.x, self.w, self.y);
        let compact = c.h < 706.;
        c.label(
            "Otimização",
            x,
            y + if compact { 13. } else { 24. },
            if compact { 29. } else { 35. },
            TEXT,
            true,
        );
        let mut t = self.temp_card(x, y + if compact { 42. } else { 68. }, w);
        #[cfg(feature = "checks")]
        crate::window::pace::mark(self.a, 0);
        t = self.energy_card(x, t + 16., w);
        #[cfg(feature = "checks")]
        crate::window::pace::mark(self.a, 1);
        self.windows_card(x, t + 16., w)
    }
    pub fn assistant(&self) -> f32 {
        let a = self.a;
        let c = self.c;
        let (x, y, w) = (self.x, self.y, self.w);
        c.label("Assistente", x, y + 24., 35., TEXT, true);
        c.label(
            "Comandos locais para consultar seu PC e abrir ferramentas.",
            x,
            y + 62.,
            14.,
            SOFT,
            false,
        );
        let extra = if a.answer.is_empty() { 0. } else { 44. };
        let b = r(x, y + 93.6, w, 150. + extra);
        c.rect(b, 22., 0x1b1b1f);
        c.edge(b, 22., 1., 90., &[(0., 0x333338, 1.), (1., 0x333338, 1.)]);
        self.tile(
            x + 2.,
            y + 137.,
            "Como posso ajudar?",
            "Digite um comando ou cole um link de download.",
            0xe9d9,
            LILAC,
        );
        self.field(r(x + 23., y + 176., w - 147., 45.), "Digite uma pergunta");
        self.button(
            r(x + w - 114., y + 179., 91., 39.),
            "Enviar",
            A::Ask,
            true,
            0xe724,
        );
        if extra > 0. {
            c.text(
                &a.answer,
                r(x + 23., y + 226., w - 46., 40.),
                15.,
                TEXT,
                0,
                0,
            )
        }
        let mut t = y + extra + 244.;
        c.label("Sugestões", x, t + 36., 21., TEXT, true);
        t += 63.;
        for (i, q) in QUESTIONS.iter().enumerate() {
            self.card(A::Example(i), r(x, t, w, 46.), 14., BG);
            c.label(q, x + 14., t + 23., 14., TEXT, false);
            c.symbol(9, x + w - 20., t + 23., 15., SOFT, 1.5);
            self.end();
            t += 52.
        }
        c.label(
            "O assistente usa regras locais. Nenhuma pergunta é enviada a um serviço de IA.",
            x,
            t + 19.,
            12.,
            SOFT,
            false,
        );
        t + 28.
    }
    pub fn settings(&self) -> f32 {
        let a = self.a;
        let c = self.c;
        let (x, y, w) = (self.x, self.y, self.w);
        let end = x + w;
        c.label("Preferências", x, y + 24., 35., TEXT, true);
        c.label(
            "Orbit para Windows    ·    versão 2.0.0",
            x,
            y + 61.,
            14.,
            SOFT,
            false,
        );
        let extra = if a.disks.len() > 1 { 20. } else { 0. };
        c.rect(r(x, y + 93.25, w, 376.75 + extra), 24., BG);
        c.label("Disco do painel", x + 21., y + 124., 16., TEXT, true);
        if a.disks.len() == 1 {
            c.label(&leaf(&a.disks[0].path), x + 21., y + 157., 14., SOFT, false)
        } else {
            let drives = a.disks.iter().map(|d| leaf(&d.path)).collect::<Vec<_>>();
            self.segments(
                r(
                    x + 21.,
                    y + 148.,
                    (104. * drives.len() as f32).min(w - 42.),
                    40.,
                ),
                &drives.iter().map(String::as_str).collect::<Vec<_>>(),
                a.disk,
                A::Drive,
            )
        }
        let dir = leaf(&a.dest);
        for (i, (title, sub, g, tone, id)) in [
            (
                "Animações",
                "Movimento suave da barra e transições entre telas.",
                0xe7ad,
                LILAC,
                A::Motion,
            ),
            (
                "Reduzir transparência",
                "Use um fundo sólido na barra de navegação.",
                0xe7f4,
                BLUE,
                A::Opaque,
            ),
            ("Pasta de downloads", dir.as_str(), 0xe8b7, GOLD, A::Dest),
            (
                "Componentes de mídia",
                "Baixar as versões atuais de yt-dlp, FFmpeg e Deno.",
                0xe72c,
                BLUE,
                A::Update,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let cy = y + 217.75 + i as f32 * 70.22 + extra;
            c.rect(r(x + 21., cy - 35., w - 42., 1.), 0., EDGE);
            self.tile(x, cy, title, sub, g, tone);
            if i < 2 {
                let on = if i == 0 { a.motion } else { a.opaque };
                let t = if a.last_action == id && a.anim() {
                    1. - (1. - ((a.now - a.action_at) / 0.216).min(1.)).powi(3)
                } else {
                    1.
                };
                let v = if on { t } else { 1. - t };
                let b = r(end - 74., cy - 15.5, 53., 31.);
                self.hit(b, id);
                c.rect(b, 16., mix(0x515157, 0x30d158, v));
                c.dot(b.left + 15.5 + 22. * v, cy, 12.5, TEXT)
            } else {
                let label = if i == 2 { "Alterar" } else { "Atualizar" };
                let width = c.measure(label, 13., true) + 32.;
                self.button(
                    r(end - 21. - width, cy - 19.5, width, 39.),
                    label,
                    id,
                    false,
                    0,
                )
            }
        }
        let mut t = y + 506. + extra;
        c.label("Atividade desta sessão", x, t, 21., TEXT, true);
        t += 36.;
        if a.log.is_empty() {
            c.label(
                "Suas análises, instalações e transferências aparecerão aqui.",
                x,
                t,
                14.,
                SOFT,
                false,
            );
            t += 41.
        } else {
            for line in &a.log {
                c.text(line, r(x, t - 11., w, 23.), 13., SOFT, 0, 0);
                t += 23.
            }
        }
        t += 4.;
        c.label("Privacidade", x, t, 21., TEXT, true);
        let text="Análises e comandos são locais. O Orbit guarda preferências e componentes de mídia na pasta local do app. Use Ctrl + K para abrir o assistente, Ctrl + 1 a 5 para trocar de seção e Esc para voltar ao painel.";
        t += 36.;
        let mut line = String::new();
        for word in text.split_whitespace() {
            if c.measure(&format!("{line} {word}"), 14., false) > w {
                c.label(&line, x, t, 14., SOFT, false);
                line.clear();
                t += 19.
            }
            if !line.is_empty() {
                line.push(' ')
            }
            line.push_str(word)
        }
        c.label(&line, x, t, 14., SOFT, false);
        t + 12.
    }
}
