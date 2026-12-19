use crate::{draw::*, model::*, os};
use std::sync::atomic::Ordering::Relaxed;
use windows::Win32::UI::WindowsAndMessaging::*;
impl App {
    pub fn hit(&self, x: f32, y: f32) -> A {
        self.hits
            .iter()
            .rev()
            .find(|(b, _)| inside(*b, x, y))
            .map_or(A::None, |h| h.1)
    }
    pub fn pointer(&mut self, x: f32, y: f32) {
        self.x = x;
        self.y = y;
        let a = self.hit(x, y);
        let ani = self.anim();
        if self.hover != a {
            let old = self.hover;
            self.hover = a;
            self.feedback(old);
            self.feedback(a);
            self.hover_at = self.now
        }
        let dx = x - self.w / 2. + 237.5;
        if let Some(p) = self.drag {
            if (x - p).abs() >= 4. {
                self.dragged = true
            }
            if self.dragged {
                let left = p - self.w / 2. + 237.5;
                let shift = left - ((left / 95.).floor().clamp(0., 4.) + 0.5) * 95.;
                self.dock.follow(
                    dx - shift * (1. - ((x - p) / 95.).abs()).max(0.),
                    95.,
                    5,
                    true,
                    ani,
                )
            }
        } else if self.in_dock() {
            if self.bar_alpha < 0.01 {
                self.dock
                    .target((dx / 95.).floor().clamp(0., 4.) * 95., 0., false)
            }
            self.dock.follow(dx, 95., 5, false, ani)
        } else if self.dock.rise != 0. {
            self.restore_dock()
        }
        if self.page == 3 && !self.installed {
            let b = self.catbar;
            let step = (b.right - b.left - 6.) / 8.;
            if self.popup.is_none() && inside(b, x, y) && step > 0. {
                self.categories.follow(x - b.left - 3., step, 8, false, ani)
            } else if self.categories.rise != 0. {
                self.categories.target(step * self.cat as f32, 0., ani)
            }
        }
    }
    pub fn in_dock(&self) -> bool {
        self.popup.is_none()
            && self.context.is_none()
            && (self.x - self.w / 2.).abs() <= 243.5
            && self.y >= self.h - 85.
            && self.y <= self.h - 16.
    }
    pub fn restore_dock(&mut self) {
        self.drag = None;
        self.dock.target(
            if self.page < 5 {
                95. * self.page as f32
            } else {
                self.dock.x.value as f32
            },
            0.,
            self.anim(),
        );
    }
    pub fn ready_close(&mut self) -> bool {
        if self.dl.active.is_some() || self.installing || self.store.cleaning || self.power.applying
        {
            self.alert("Aguarde a operação atual ou cancele o download antes de sair.");
            false
        } else {
            self.store.cancel.store(true, Relaxed);
            true
        }
    }
    pub fn wheel(&mut self, amount: f32) {
        if let Some(p) = &mut self.popup {
            p.offset = (p.offset + amount).clamp(0., p.limit);
            return;
        }
        if self.anim() && amount.abs() >= 32. && self.max > 0. {
            self.glide = Some(crate::effects::Glide::new(
                self.scroll,
                self.glide,
                amount,
                self.max,
                self.now,
            ));
        } else {
            self.glide = Option::None;
            self.scroll = (self.scroll + amount).clamp(0., self.max);
        }
    }
    pub fn launch(&mut self, a: A, confirmed: bool) {
        use A::*;
        self.context = Option::None;
        self.glide = Option::None;
        self.inputs[self.page].focus = a == Field;
        self.focus = None;
        // Caption controls have their own press feedback. A size change
        // invalidates the viewport, but a plain taskbar round trip leaves
        // the content behind the dock untouched.
        if !matches!(a, Field | Min | Max) {
            self.last_action = a;
            self.action_at = self.now
        }
        let ani = self.anim();
        if self.page == 4 && !matches!(a, Format(1) | Min | Max | Close) {
            self.dl.picker.show(false, self.now, ani);
        }
        match a {
            None => (),
            Field => self.inputs[self.page].focus = true,
            Nav(p) => self.go(p),
            Min | Max => unsafe {
                let cmd = if a == Min {
                    SC_MINIMIZE
                } else if IsZoomed(self.hwnd).as_bool() {
                    SC_RESTORE
                } else {
                    SC_MAXIMIZE
                };
                // Let the same native transition handle title buttons, double
                // clicks, system shortcuts and restoration from the taskbar.
                let _ = PostMessageW(
                    self.hwnd,
                    WM_SYSCOMMAND,
                    windows::Win32::Foundation::WPARAM(cmd as usize),
                    windows::Win32::Foundation::LPARAM(0),
                );
            },
            Close => unsafe {
                let _ = PostMessageW(
                    self.hwnd,
                    WM_CLOSE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            },
            Drive(i) => {
                self.retarget(a, self.disk, i);
                self.disk = i;
                self.save()
            }
            ScanDrive(i) => self.analyze(self.disks[i].path.clone(), 1, false, false),
            Folder(i) => self.analyze(self.folders[i].clone(), 1, false, false),
            Choose => {
                if let Some(p) = os::select(self.hwnd) {
                    self.analyze(p, 1, false, false)
                }
            }
            CancelScan => self.store.cancel.store(true, Relaxed),
            Last => {
                self.store.show_drives = false;
                self.scroll = 0.
            }
            Back => {
                if let Some(p) = self.store.history.pop() {
                    let stack = self.store.history.clone();
                    self.analyze(p, 3, false, false);
                    self.store.history = stack
                } else {
                    self.store.show_drives = true;
                    self.scroll = 0.
                }
            }
            Reload => {
                if let Some(v) = &self.store.current {
                    self.analyze(v.root.clone(), self.store.mode, false, false)
                }
            }
            Info => {
                if let Some(v) = &self.store.current {
                    self.alert(&format!("{} arquivos   ·   {} locais não lidos   ·   {} links ignorados\n\nOs tamanhos são lógicos. A busca considera os itens da pasta atual, arquivos e pastas a partir de 1 MB e até 100 arquivos menores por tipo. A variação compara as duas últimas leituras da mesma pasta.",v.stats.count,v.stats.skipped,v.stats.links))
                }
            }
            Mode(i) => {
                self.retarget(a, self.store.mode, i);
                self.store.mode = i;
                self.store.kind = 0;
                self.store.types = false;
                self.rerank()
            }
            Kind(i) => {
                self.retarget(a, self.store.kind, i);
                self.store.kind = i;
                self.rerank()
            }
            Types => {
                self.store.types = !self.store.types;
                if !self.store.types {
                    self.store.kind = 0;
                    self.rerank()
                }
            }
            More => {
                self.store.more = !self.store.more;
                self.rerank()
            }
            Result(i) | Reveal(i) | Copy(i) | ContextOpen(i) => {
                if let Some(f) = self.store.visible.get(i) {
                    let p = os::path(f);
                    if matches!(a, Copy(_)) {
                        os::clipboard(self.hwnd, Some(&p.to_string_lossy()));
                    } else if !p.exists() {
                        self.alert("O item não está mais acessível. Atualize a análise.")
                    } else if f.dir && matches!(a, Result(_)) {
                        self.analyze(p, 3, true, false)
                    } else {
                        os::reveal(&p)
                    }
                }
            }
            Temp => self.analyze(self.folders[4].join("Temp"), 1, false, true),
            ToggleTemp(i) => self.store.toggle_file(i),
            RevealTemp(i) => {
                if let Some(f) = self.store.temps.get(i) {
                    let path = os::path(f);
                    if path.is_file() {
                        os::reveal(&path)
                    } else {
                        self.alert("Este arquivo já não está disponível. Atualize a lista.");
                    }
                }
            }
            TempGroup(i) => self.store.toggle_group(i),
            TempDetail(i) => {
                if !self.store.cleaning {
                    self.store.review.open(Some(i), 0, self.now);
                    self.scroll = self.scroll.min(72.);
                }
            }
            TempBack => {
                self.store.review.open(Option::None, 0, self.now);
                self.scroll = self.scroll.min(72.);
            }
            TempPage(n) => {
                if !self.store.cleaning && self.store.review.detail.is_some() {
                    self.store
                        .review
                        .open(self.store.review.detail, n, self.now);
                }
            }
            AllTemp => self.store.toggle_all(false),
            ClearTemp => self.store.toggle_all(true),
            Clean => {
                if !self.store.cleaning && !self.store.temp_busy && !self.store.chosen.is_empty() {
                    if confirmed {
                        self.clean()
                    } else {
                        let number = self.store.chosen.len();
                        let total = size(self.store.review.selected);
                        let mut body = format!("{}  ·  {total}", crate::temporary::count(number));
                        if number <= 5 {
                            let mut ids = self.store.chosen.iter().copied().collect::<Vec<_>>();
                            ids.sort_unstable();
                            for &id in &ids {
                                let f = &self.store.temps[id];
                                let path = os::path(f);
                                let name = leaf(&path);
                                let repeated = ids.iter().any(|&j| {
                                    j != id && leaf(&os::path(&self.store.temps[j])) == name
                                });
                                let label = if repeated && !f.direct {
                                    let parent = path
                                        .parent()
                                        .and_then(|dir| dir.file_name())
                                        .unwrap_or_default()
                                        .to_string_lossy();
                                    format!(
                                        "{}  ·  {}",
                                        crate::cleanup::shorten(&name, 19),
                                        crate::cleanup::shorten(&parent, 18)
                                    )
                                } else {
                                    crate::cleanup::shorten(&name, 30)
                                };
                                body.push_str(&format!("\n{label}  ·  {}", size(f.size)));
                            }
                        } else {
                            for group in self.store.review.groups.iter().filter(|g| g.marked > 0) {
                                body.push_str(&format!(
                                    "\n{}  ·  {}  ·  {}",
                                    group.kind.name(),
                                    group.marked,
                                    size(group.selected)
                                ));
                            }
                        }
                        body.push_str("\n\nFeche os aplicativos em uso. O espaço só será liberado depois que você esvaziar a Lixeira.");
                        self.ask_confirm("Mover para a Lixeira?", &body, "Mover", a)
                    }
                }
            }
            Plans => {
                if self.plans.len() > 1 && !self.power.applying {
                    self.power.show(!self.power.open, self.now, self.anim());
                }
            }
            Plan(_) | Undo => self.plan_choice(a, confirmed),
            EnergySettings => os::open("ms-settings:powersleep"),
            Settings(i) => os::open(&format!(
                "ms-settings:{}",
                [
                    "startupapps",
                    "storagesense",
                    "powersleep",
                    "gaming-gamemode"
                ][i]
            )),
            Installed(i) => {
                self.retarget(a, self.installed as usize, i);
                self.installed = i == 1;
                if self.installed {
                    self.load_installed()
                }
                self.scroll = 0.
            }
            Cat(i) => {
                self.cat = i;
                self.categories.target(
                    (self.catbar.right - self.catbar.left - 6.) / 8. * i as f32,
                    if self.hover == a { 1. } else { 0. },
                    ani,
                )
            }
            Select(i) => {
                if !self.installing && !self.selected.insert(i) {
                    self.selected.remove(&i);
                }
            }
            Manage => os::open("ms-settings:appsfeatures"),
            Install => {
                if !self.installing && !self.selected.is_empty() {
                    if confirmed {
                        self.install()
                    } else {
                        let names = self
                            .catalog
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| self.selected.contains(i))
                            .map(|(_, p)| format!("{}   ·   {}", p.name, p.id))
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.ask_confirm("Orbit",&format!("Instalar os pacotes abaixo pelo WinGet e aceitar os termos das fontes e dos pacotes?\n\n{names}\n\nO Windows pode solicitar sua autorização."),"Instalar",a)
                    }
                }
            }
            InstallDetails => self.alert(&self.install_msg.clone()),
            GetWinget => os::open("https://apps.microsoft.com/detail/9nblggh4nns1"),
            Clear => {
                self.inputs[4].set("");
                self.inputs[4].focus = true;
                self.dl.hint.clear()
            }
            Format(i) => {
                let from = [4, 0, 1, 2, 3]
                    .iter()
                    .position(|&n| n == self.dl.format)
                    .unwrap_or(0);
                self.retarget(
                    a,
                    from,
                    [4, 0, 1, 2, 3].iter().position(|&n| n == i).unwrap_or(0),
                );
                self.dl.format = i;
                if i == 1 {
                    self.dl.picker.show(!self.dl.picker.open, self.now, ani);
                }
            }
            Quality(mode) => {
                if crate::media::cap(mode as i32).is_some() {
                    self.dl.cap = mode;
                    self.dl.format = 1;
                }
            }
            ClearHistory => {
                // Session list only. Never touch the downloaded files.
                self.dl.past.clear();
                self.dl.layout.show(
                    self.dl.active.is_some() || !self.dl.pending.is_empty(),
                    self.now,
                    ani,
                );
                self.scroll = 0.;
            }
            Dest => {
                if let Some(p) = os::select(self.hwnd) {
                    self.dest = p;
                    self.dl.hint.clear();
                    self.save()
                }
            }
            Open => {
                if self.dest.is_dir() {
                    os::open(&self.dest.to_string_lossy())
                } else {
                    self.alert("Escolha uma pasta existente.")
                }
            }
            Start => self.start(false),
            Update => {
                self.go(4);
                self.start(true)
            }
            Cancel => self.dl.cancel.store(true, Relaxed),
            Remove(i) => {
                self.dl.pending.remove(i);
            }
            History(i) => {
                if let Some(j) = self.dl.past.get(i) {
                    match &j.result {
                        Ok(p) => os::reveal(p),
                        Err(e) => self.alert(&e.clone()),
                    }
                }
            }
            Retry(i) => {
                if let Some(j) = self.dl.past.get(i) {
                    let mut job = j.job.clone();
                    if job.mode >= 0 {
                        job.dest = self.dest.clone()
                    }
                    if self.dl.pending.len() < 40 {
                        self.dl.pending.push_back(job);
                        self.dl.hint.clear();
                        self.scroll = 0.;
                        self.next_job()
                    } else {
                        self.dl.hint = "Aguarde a conclusão de um item da fila.".into()
                    }
                }
            }
            Example(i) => {
                self.inputs[5].set(QUESTIONS[i]);
                self.ask()
            }
            Ask => self.ask(),
            Motion => {
                self.motion = !self.motion;
                self.save();
                self.restore_dock()
            }
            Opaque => {
                self.opaque = !self.opaque;
                self.save()
            }
            OK => self.popup = Option::None,
            Confirm => {
                if let Some(d) = self.popup.take() {
                    if d.action != None {
                        self.launch(d.action, true)
                    }
                }
            }
        }
    }
    pub fn tick(&mut self) -> bool {
        let dt = self.now - self.last;
        self.last = self.now;
        let mut repaint = self.poll();
        let active = self.anim();
        if let Some(glide) = self.glide {
            let (pos, running) =
                glide.frame(if active { self.now } else { self.now + 1. }, self.max);
            self.scroll = pos;
            if !running {
                self.glide = Option::None;
            }
            repaint = true;
        }
        if self.now - self.sampled >= 1. {
            self.sampled = self.now;
            if self.page == 0 {
                if let Some(d) = os::disk(&self.disks[self.disk].path) {
                    self.disks[self.disk] = d;
                }
            }
            machine_tick(self);
            repaint |= self.page == 0 || self.inputs[self.page].focus;
        }
        if active
            && self.page == 2
            && (self.power.moving(self.now)
                || self.store.review.elapsed(self.now) < 0.26
                || self.store.temp_busy
                || self.store.cleaning)
        {
            repaint = true;
        }
        if self.intro
            || self.now - self.change < 0.31
            || self.now - self.hover_at < 0.18
            || self.now - self.action_at < 0.32
            || self.now - self.up_at < 0.26
            || self.now - self.down_at < 0.11
            || self.dock.running
            || self.categories.running
            || self.store.busy && self.page == 1
        {
            repaint = true
        }
        if self.now >= 0.88 || !active {
            self.intro = false
        }
        self.advance_lenses();
        repaint |= self.fade_lens();
        if self.page == 4 {
            repaint |= active && self.dl.moving(self.now);
            if let (Some(_), Some(ratio)) = (&self.dl.active, self.dl.ratio) {
                let delta = ratio - self.dl.progress;
                if delta != 0. {
                    self.dl.progress = if !active || delta.abs() < 0.001 {
                        ratio
                    } else {
                        self.dl.progress + delta * (1. - (-18. * dt.max(0.)).exp())
                    };
                    repaint = true;
                }
            }
        }
        if active
            && self.page == 0
            && (self.now - self.sampled < 0.48 || self.now - self.change < 1.03 || self.now < 1.03)
        {
            repaint = true
        }
        repaint
    }
}
fn machine_tick(a: &mut App) {
    crate::machine::read(&mut a.stats);
    for (j, v) in [a.stats.cpu, a.stats.mem].iter().enumerate() {
        let q = &mut a.chart[j];
        q.push_back(*v as f32);
        if q.len() > 36 {
            q.pop_front();
        }
    }
}
