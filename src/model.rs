use crate::{
    apps,
    draw::*,
    index::{self, Index, Item, Summary},
    machine, media, motion,
    os::{self, Disk},
    system,
    transfer::{self, Job},
};
use std::{
    collections::{HashSet, VecDeque},
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::*},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::Instant,
};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use windows::Win32::Foundation::HWND;
pub const CATS: [&str; 8] = [
    "Todos",
    "Internet",
    "Jogos",
    "Social",
    "Mídia",
    "Utilitários",
    "Trabalho",
    "Dev",
];
pub const COLORS: [u32; 5] = [0x98ccff, 0xffadc3, 0xffdc91, 0xceb6ff, 0x92e8c6];
pub const QUESTIONS: [&str; 7] = [
    "Quais são os arquivos mais pesados?",
    "Quanto espaço livre eu tenho?",
    "Quais pastas do Codex ocupam mais espaço?",
    "Como está o uso de RAM e CPU?",
    "Quero instalar o Steam",
    "Revisar arquivos temporários",
    "Baixar um vídeo do YouTube",
];
pub fn size(bytes: i64) -> String {
    let mut n = bytes as f64;
    let mut i = 0;
    while n >= 1024. && i < 5 {
        n /= 1024.;
        i += 1
    }
    let digits = if i == 0 {
        0
    } else if n < 10. {
        2
    } else {
        1
    };
    format!("{n:.digits$} {}", ["B", "KB", "MB", "GB", "TB", "PB"][i]).replace('.', ",")
}
pub fn leaf(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| {
            format!(
                "Disco {}",
                p.display().to_string().trim_end_matches(['\\', ':'])
            )
        })
}
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub fn cubic(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    if t <= 0. {
        return 0.;
    }
    if t >= 1. {
        return 1.;
    }
    let calc = |t: f32, p: f32, q: f32| {
        3. * p * t * (1. - t) * (1. - t) + 3. * q * t * t * (1. - t) + t * t * t
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..16 {
        let mid = (lo + hi) / 2.;
        if calc(mid, a, c) < t {
            lo = mid
        } else {
            hi = mid
        }
    }
    calc((lo + hi) / 2., b, d)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum A {
    #[default]
    None,
    Nav(usize),
    Min,
    Max,
    Close,
    Drive(usize),
    ScanDrive(usize),
    Folder(usize),
    Choose,
    CancelScan,
    Back,
    Reload,
    Info,
    Last,
    Mode(usize),
    Types,
    Kind(usize),
    More,
    Result(usize),
    Reveal(usize),
    Copy(usize),
    ContextOpen(usize),
    Temp,
    ToggleTemp(usize),
    RevealTemp(usize),
    AllTemp,
    ClearTemp,
    TempGroup(usize),
    TempDetail(usize),
    TempBack,
    TempPage(usize),
    Clean,
    EnergySettings,
    Plans,
    Plan(usize),
    Undo,
    Settings(usize),
    Field,
    Clear,
    Installed(usize),
    Cat(usize),
    Select(usize),
    Install,
    Manage,
    InstallDetails,
    GetWinget,
    Format(usize),
    Quality(usize),
    ClearHistory,
    Dest,
    Open,
    Start,
    Cancel,
    Remove(usize),
    Retry(usize),
    History(usize),
    Update,
    Ask,
    Example(usize),
    Motion,
    Opaque,
    OK,
    Confirm,
}
#[derive(Default, Clone, Copy)]
pub struct Lens {
    pub x: motion::Spring,
    pub lift: motion::Spring,
    pub stretch: motion::Spring,
    pub aim: f64,
    pub rise: f64,
    pub running: bool,
}
impl Lens {
    pub fn target(&mut self, x: f32, l: f32, animate: bool) {
        if animate && self.aim == x as f64 && self.rise == l as f64 {
            return;
        }
        self.aim = x as f64;
        self.rise = l as f64;
        if animate {
            self.running = true
        } else {
            self.reset()
        }
    }
    fn reset(&mut self) {
        self.x = motion::Spring {
            value: self.aim,
            speed: 0.,
        };
        self.lift = motion::Spring {
            value: self.rise,
            speed: 0.,
        };
        self.stretch = Default::default();
        self.running = false
    }
    pub fn step(&mut self, dt: f32, holding: bool) {
        if self.running
            && motion::advance(
                &mut self.x,
                &mut self.lift,
                &mut self.stretch,
                self.aim,
                self.rise,
                dt.clamp(0., 0.065) as f64,
                holding as i32,
            ) != 0
        {
            self.reset()
        }
    }
    pub fn follow(&mut self, t: f32, step: f32, count: usize, drag: bool, animate: bool) {
        let p = (t / step - 0.5).clamp(0., (count - 1) as f32);
        let q = if drag {
            p
        } else {
            p - 0.72 * (std::f32::consts::TAU * p).sin() / std::f32::consts::TAU
        };
        self.target(q * step, 1., animate)
    }
}
#[derive(Default)]
pub struct Input {
    pub s: String,
    pub anchor: usize,
    pub caret: usize,
    pub focus: bool,
    undo: VecDeque<(String, usize, usize)>,
    redo: Vec<(String, usize, usize)>,
}
impl Input {
    pub fn select(&mut self) {
        self.anchor = 0;
        self.caret = self.s.len();
        self.focus = true
    }
    pub fn range(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    pub fn replace(&mut self, s: &str) {
        let range = self.range();
        let available = 32768usize.saturating_sub(self.s.len() - range.len());
        let mut text = String::new();
        for ch in s.chars().filter(|c| !c.is_control()) {
            if text.len() + ch.len_utf8() > available {
                break;
            }
            text.push(ch)
        }
        if text.is_empty() && range.is_empty() {
            return;
        }
        self.redo.clear();
        if self.undo.len() == 32 {
            self.undo.pop_front();
        }
        self.undo
            .push_back((self.s.clone(), self.anchor, self.caret));
        self.caret = range.start + text.len();
        self.anchor = self.caret;
        self.s.replace_range(range, &text);
    }
    pub fn set(&mut self, s: &str) {
        self.s = s.into();
        self.anchor = s.len();
        self.caret = s.len();
        self.undo.clear();
        self.redo.clear()
    }
    pub fn key(&mut self, key: u32, ctrl: bool, shift: bool, hwnd: HWND) {
        let a = self.caret;
        let left = if ctrl {
            self.s[..a]
                .trim_end()
                .rfind(char::is_whitespace)
                .map(|i| i + self.s[i..].chars().next().unwrap().len_utf8())
                .unwrap_or(0)
        } else {
            self.s[..a].char_indices().next_back().map_or(0, |p| p.0)
        };
        let right = if ctrl {
            let s = &self.s[a..];
            a + s.len()
                - s[s.find(char::is_whitespace).unwrap_or(s.len())..]
                    .trim_start()
                    .len()
        } else {
            a + self.s[a..].chars().next().map_or(0, |c| c.len_utf8())
        };
        match key {
            65 if ctrl => {
                self.select();
                return;
            }
            90 | 89 if ctrl => {
                let redo = shift || key == 89;
                let backup = if redo {
                    self.redo.pop()
                } else {
                    self.undo.pop_back()
                };
                if let Some(state) = backup {
                    let prev = (std::mem::take(&mut self.s), self.anchor, self.caret);
                    if redo {
                        self.undo.push_back(prev)
                    } else {
                        self.redo.push(prev)
                    }
                    (self.s, self.anchor, self.caret) = state;
                }
                return;
            }
            67 | 88 if ctrl => {
                if !self.range().is_empty() {
                    os::clipboard(hwnd, Some(&self.s[self.range()]));
                    if key == 88 {
                        self.replace("")
                    }
                }
                return;
            }
            86 if ctrl => {
                let s = os::clipboard(hwnd, None);
                if !s.is_empty() {
                    self.replace(&s)
                }
                return;
            }
            8 | 46 => {
                if self.anchor == self.caret {
                    self.anchor = if key == 8 { left } else { right }
                }
                self.replace("");
                return;
            }
            37 => {
                self.caret = if !shift && !self.range().is_empty() {
                    self.range().start
                } else {
                    left
                }
            }
            39 => {
                self.caret = if !shift && !self.range().is_empty() {
                    self.range().end
                } else {
                    right
                }
            }
            36 => self.caret = 0,
            35 => self.caret = self.s.len(),
            _ => return,
        }
        if !shift {
            self.anchor = self.caret
        }
    }
}
pub enum Event {
    Power(crate::power::Reply),
    Scan(Option<Index>, Summary, PathBuf),
    Temporary(Option<(Vec<Item>, crate::temporary::Review)>),
    Progress(crate::progress::Update),
    Done(Result<PathBuf, String>, Option<u64>),
    Install(String, Vec<usize>),
    Inventory(Vec<(String, i64)>),
    Clean(Vec<usize>, i64),
    Status(String),
}
pub struct Past {
    pub size: Option<u64>,
    pub title: String,
    pub job: Job,
    pub result: Result<PathBuf, String>,
}
pub struct Popup {
    pub limit: f32,
    pub body: String,
    pub action: A,
    pub title: String,
    pub button: String,
    pub offset: f32,
}
pub struct Scan {
    pub root: PathBuf,
    pub idx: Arc<Index>,
    pub stats: Summary,
}
#[derive(Default)]
pub struct Storage {
    pub current: Option<Scan>,
    pub show_drives: bool,
    pub history: Vec<PathBuf>,
    pub busy: bool,
    pub counter: Arc<AtomicU64>,
    pub cancel: Arc<AtomicBool>,
    pub notice: String,
    pub mode: usize,
    pub types: bool,
    pub kind: usize,
    pub more: bool,
    pub visible: Vec<Item>,
    pub temp_busy: bool,
    pub temps: Vec<Item>,
    pub chosen: HashSet<usize>,
    pub review: crate::temporary::Review,
    pub cleaning: bool,
}
// Both the quality picker and the first queue entry may be interrupted.
#[derive(Default)]
pub struct Reveal {
    pub open: bool,
    at: f32,
    from: f32,
    duration: f32,
}
impl Reveal {
    pub fn fraction(&self, now: f32) -> f32 {
        let to = self.open as u8 as f32;
        if self.duration <= 0. {
            return to;
        }
        let t = ((now - self.at) / self.duration).clamp(0., 1.);
        to + (self.from - to) * (1. - t).powi(3)
    }
    pub fn show(&mut self, open: bool, now: f32, animate: bool) {
        if self.open == open && animate {
            return;
        }
        self.from = self.fraction(now);
        self.open = open;
        self.at = now;
        self.duration = if animate {
            (if open { 0.27 } else { 0.21 }) * ((open as u8 as f32 - self.from).abs()).sqrt()
        } else {
            0.
        };
    }
    fn moving(&self, now: f32) -> bool {
        now - self.at < self.duration
    }
}
#[derive(Default)]
pub struct Downloads {
    pub cap: usize,
    pub picker: Reveal,
    pub layout: Reveal,
    pub title: String,
    pub ratio: Option<f32>,
    pub stream: &'static str,
    pub row_at: f32,

    pub format: usize,
    pub pending: VecDeque<Job>,
    pub active: Option<Job>,
    pub past: Vec<Past>,
    pub status: String,
    pub hint: String,
    pub cancel: Arc<AtomicBool>,
    pub progress: f32,
}
impl Downloads {
    pub fn selected(&self) -> usize {
        if self.format == 1 {
            self.cap
        } else {
            self.format
        }
    }
    pub fn rearranging(&self, now: f32) -> bool {
        self.picker.moving(now)
            || self.layout.moving(now)
            || (!self.past.is_empty() && now - self.row_at < 0.22)
    }
    pub fn moving(&self, now: f32) -> bool {
        self.rearranging(now) || (self.active.is_some() && self.ratio.is_none())
    }
    pub fn receive(&mut self, event: crate::progress::Update) {
        use crate::progress::Update;
        match event {
            Update::Title(s) => self.title = s,
            Update::Status(s) => {
                self.status = s;
                self.ratio = None;
                self.progress = 0.;
            }
            Update::Bytes(b) => {
                self.status = b.detail();
                let ratio = b.ratio();
                if self.stream != b.stream
                    || matches!((self.ratio,ratio),(Some(x),Some(y)) if y+0.25<x)
                {
                    self.progress = 0.;
                }
                self.stream = b.stream;
                self.ratio = ratio;
            }
        }
    }
}
pub struct Program {
    pub name: &'static str,
    pub id: &'static str,
    pub group: &'static str,
    pub side: f32,
    pub top: u32,
    pub bottom: u32,
}
pub struct App {
    pub hwnd: HWND,
    pub page: usize,
    pub prev: usize,
    pub nav: u64,
    pub change: f32,
    pub reverse: bool,
    pub transition_start: (f32, f32),
    pub outgoing_start: (f32, f32),
    pub now: f32,
    pub clock: Instant,
    pub last: f32,
    pub intro: bool,
    pub motion: bool,
    pub system_motion: bool,
    pub opaque: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub scroll: f32,
    pub glide: Option<crate::effects::Glide>,
    pub max: f32,
    pub hits: Vec<(R, A)>,
    pub hover: A,
    pub press: A,
    pub hover_at: f32,
    pub down_at: f32,
    pub up_at: f32,
    pub focus: A,
    pub last_action: A,
    pub action_at: f32,
    pub responses: std::collections::HashMap<A, crate::effects::Feedback>,
    pub slides: [crate::effects::Slide; 5],
    pub last_lens: f32,
    pub bar_from: f32,
    pub bar_to: f32,
    pub bar_start: f32,
    pub bar_duration: f32,
    pub dock: Lens,
    pub categories: Lens,
    pub catbar: R,
    pub drag: Option<f32>,
    pub dragged: bool,
    pub bar_alpha: f32,
    pub field: R,
    pub context: Option<(usize, f32, f32)>,
    pub data: PathBuf,
    pub folders: [PathBuf; 5],
    pub dest: PathBuf,
    pub disk: usize,
    pub disks: Vec<Disk>,
    pub stats: machine::Stats,
    pub chart: [VecDeque<f32>; 2],
    pub sampled: f32,
    pub data_version: u64,
    pub store: Storage,
    pub plans: crate::power::Plans,
    pub power: crate::power::Picker,
    pub undo: Option<system::Guid>,
    pub catalog: Vec<Program>,
    pub cat: usize,
    pub installed: bool,
    pub inventory: Option<Vec<(String, i64)>>,
    pub selected: HashSet<usize>,
    pub installing: bool,
    pub install_msg: String,
    pub dl: Downloads,
    pub inputs: [Input; 7],
    pub answer: String,
    pub log: Vec<String>,
    pub popup: Option<Popup>,
    pub(crate) tx: Sender<Event>,
    rx: Receiver<Event>,
}
impl App {
    pub fn new(hwnd: HWND) -> Self {
        let (tx, rx) = mpsc::channel();
        let folders = os::folders();
        let data = folders[4].join("Orbit-PC");
        let prefs = fs::read_to_string(data.join("prefs.txt")).unwrap_or_default();
        let pref: Vec<_> = prefs.trim_start_matches('\u{feff}').lines().collect();
        let dest = pref
            .first()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| folders[0].clone());
        let motion = pref.get(1) != Some(&"0");
        let opaque = pref.get(3) == Some(&"1");
        let system_motion = unsafe {
            use windows::Win32::UI::WindowsAndMessaging::*;
            let mut a = 1u32;
            let _ = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&mut a as *mut u32).cast()),
                Default::default(),
            );
            a != 0
        };
        let mut disks = os::drives();
        if disks.is_empty() {
            disks.push(Disk {
                path: PathBuf::from("C:\\"),
                ..Default::default()
            })
        }
        let disk = disks
            .iter()
            .position(|d| Some(&d.path.to_str().unwrap_or("")) == pref.get(2))
            .unwrap_or(0);
        let catalog = apps::CATALOG
            .lines()
            .map(|line| {
                let f: Vec<_> = line.split('|').collect();
                let g: Vec<_> = include_str!("../assets/IconLayout.txt")
                    .lines()
                    .find(|l| l.split('|').next() == Some(f[2]))
                    .unwrap()
                    .split('|')
                    .collect();
                Program {
                    group: f[0],
                    name: f[1],
                    id: f[2],
                    side: g[1].parse().unwrap(),
                    top: u32::from_str_radix(g[2], 16).unwrap(),
                    bottom: u32::from_str_radix(g[3], 16).unwrap(),
                }
            })
            .collect();
        let mut stats = machine::Stats::default();
        machine::read(&mut stats);
        Self {
            hwnd,
            page: 0,
            prev: 0,
            nav: 0,
            change: -1.,
            reverse: false,
            transition_start: (0., 1.),
            outgoing_start: (0., 1.),
            now: 0.,
            clock: Instant::now(),
            last: 0.,
            intro: motion && system_motion,
            motion,
            system_motion,
            opaque,
            x: -1.,
            y: -1.,
            w: 1160.,
            h: 780.,
            scroll: 0.,
            glide: None,
            max: 0.,
            hits: vec![],
            hover: A::None,
            press: A::None,
            hover_at: -1.,
            down_at: -1.,
            up_at: -1.,
            focus: A::None,
            last_action: A::None,
            action_at: -1.,
            responses: Default::default(),
            slides: Default::default(),
            last_lens: 0.,
            bar_from: 1.,
            bar_to: 1.,
            bar_start: 0.,
            bar_duration: 0.14,
            dock: Lens::default(),
            categories: Lens::default(),
            catbar: R::default(),
            drag: None,
            dragged: false,
            bar_alpha: 1.,
            field: R::default(),
            context: None,
            data,
            folders,
            dest,
            disk,
            disks,
            stats,
            chart: Default::default(),
            sampled: -1.,
            data_version: 0,
            store: Default::default(),
            plans: vec![],
            power: Default::default(),
            undo: None,
            catalog,
            cat: 0,
            installed: false,
            inventory: None,
            selected: HashSet::new(),
            installing: false,
            install_msg: String::new(),
            dl: Downloads {
                format: 4,
                cap: 1,
                ..Default::default()
            },
            inputs: Default::default(),
            answer: String::new(),
            log: vec![],
            popup: None,
            tx,
            rx,
        }
    }
    pub fn anim(&self) -> bool {
        self.motion && self.system_motion
    }
    pub fn save(&mut self) {
        if let Err(e) = os::save_cfg(
            &self.data.join("prefs.txt"),
            &self.dest,
            self.motion,
            &self.disks[self.disk].path,
            self.opaque,
        ) {
            self.alert(&e.to_string())
        }
    }
    pub fn note(&mut self, s: String) {
        self.log.insert(0, s);
        self.log.truncate(20)
    }
    pub fn ask_confirm(&mut self, title: &str, msg: &str, button: &str, action: A) {
        self.popup = Some(Popup {
            limit: 0.,
            title: title.into(),
            body: msg.into(),
            action,
            button: button.into(),
            offset: 0.,
        });
        self.focus = A::OK;
        self.action_at = self.now;
    }
    pub fn alert(&mut self, msg: &str) {
        self.ask_confirm("Orbit", msg, "", A::None)
    }
    pub fn transition(&self) -> ((f32, f32), (f32, f32)) {
        let t = self.now - self.change;
        if !self.anim() || t >= 0.294 {
            return ((0., 1.), (0., 0.));
        }
        let dir = if self.page > self.prev { 1. } else { -1. };
        let d = (self.w * 0.024).clamp(20., 30.) * dir;
        let m = 1.
            - cubic(
                t / if self.reverse { 0.226 } else { 0.294 },
                0.26,
                0.34,
                0.19,
                1.,
            );
        let o = 1.
            - cubic(
                t / if self.reverse { 0.14 } else { 0.165 },
                0.38,
                0.,
                0.26,
                1.,
            );
        let q = cubic(
            t / if self.reverse { 0.092 } else { 0.104 },
            0.36,
            0.,
            0.57,
            1.,
        );
        let (x, a) = self.transition_start;
        let (u, b) = self.outgoing_start;
        (
            (x * m, 1. - (1. - a) * o),
            (
                u - d * 0.36 * q,
                b * (1.
                    - cubic(
                        t / if self.reverse { 0.092 } else { 0.104 },
                        0.47,
                        0.,
                        0.49,
                        1.,
                    )),
            ),
        )
    }
    pub fn go(&mut self, n: usize) {
        self.glide = None;
        self.intro = false;
        self.scroll = 0.;
        self.focus = A::None;
        self.context = None;
        self.drag = None;
        self.inputs[self.page].focus = false;
        let animate = self.anim();
        if self.page != n {
            let (i, o) = self.transition();
            self.reverse = n == self.prev && o.1 > 0.;
            self.transition_start = if self.reverse {
                o
            } else {
                (
                    (self.w * 0.024).clamp(20., 30.) * if n > self.page { 1. } else { -1. },
                    0.,
                )
            };
            self.outgoing_start = i;
            self.nav += 1;
            self.prev = self.page;
            self.page = n;
            self.change = self.now;
            let old = self.hover;
            self.hover = A::None;
            self.feedback(old);
        }
        if n < 5 {
            self.dock
                .target(95. * n as f32, 0., animate && self.bar_alpha >= 0.01)
        } else {
            self.dock.target(self.dock.x.value as f32, 0., animate)
        }
        if n == 2 {
            self.request_plans(None)
        }
        if n != 4 {
            self.dl.picker.show(false, self.now, false);
        }
        if n != 3 {
            self.categories.target(0., 0., false)
        }
        if n == 3 {
            self.categories.target(
                (self.catbar.right - self.catbar.left - 6.).max(0.) / 8. * self.cat as f32,
                0.,
                false,
            );
            if self.installed {
                self.load_installed()
            }
        }
        if n == 5 {
            self.inputs[5].select()
        }
    }
    pub fn changed(&mut self) {
        self.glide = None;
        if self.page == 1 {
            self.rerank()
        }
        if matches!(self.page, 1 | 3) {
            self.scroll = 0.
        }
        if self.page == 4 {
            self.dl.hint.clear()
        }
    }
    pub fn load_installed(&mut self) {
        if self.inventory.is_none() {
            let tx = self.tx.clone();
            thread::spawn(move || {
                let _ = tx.send(Event::Inventory(os::installed()));
            });
        }
    }
    pub fn rerank(&mut self) {
        let st = &mut self.store;
        st.visible.clear();
        if let Some(scan) = &st.current {
            let q: Vec<_> = self.inputs[1].s.trim().encode_utf16().collect();
            let user: Vec<_> = std::env::var("USERNAME")
                .unwrap_or_default()
                .encode_utf16()
                .collect();
            scan.idx.rank(
                st.mode as i32,
                st.kind as i32 - 1,
                if st.more { 101 } else { 21 },
                &q,
                &user,
                |i| st.visible.push(i.clone()),
            )
        }
    }
    pub fn analyze(&mut self, path: PathBuf, mode: usize, history: bool, temp: bool) {
        if !temp {
            self.go(1);
            if self.store.busy {
                return;
            }
        }
        if temp && (self.store.temp_busy || self.store.cleaning) {
            return;
        }
        use std::os::windows::fs::MetadataExt;
        if !path.is_dir()
            || path
                .symlink_metadata()
                .map_or(true, |m| m.file_attributes() & 1024 != 0)
        {
            self.alert("Escolha uma pasta de destino real, sem atalhos.");
            return;
        }
        let s = &mut self.store;
        let old = s
            .current
            .as_ref()
            .filter(|v| v.root == path)
            .map(|v| v.idx.clone());
        let counter = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        if temp {
            s.temp_busy = true;
            s.review = Default::default();
            s.temps = Vec::new();
            s.chosen = HashSet::new();
        } else {
            if history {
                if let Some(v) = &s.current {
                    s.history.push(v.root.clone())
                }
            } else {
                s.history.clear()
            }
            s.notice.clear();
            s.counter = counter.clone();
            s.cancel = cancel.clone();
            s.mode = mode;
            s.kind = 0;
            s.types = false;
            s.busy = true;
            s.show_drives = false;
            self.inputs[1] = Default::default();
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let root: Vec<_> = path.as_os_str().encode_wide().collect();
            let mut summary = Summary::default();
            let idx = index::build(
                &root,
                if temp { os::cutoff() } else { 0 },
                &|count| {
                    counter.store(count, Relaxed);
                    cancel.load(Relaxed) as i32
                },
                &mut summary,
                old.as_deref(),
            );
            if temp {
                let results = idx.map(|index| {
                    let review = crate::temporary::Review::list(&index.rows, summary.skipped);
                    (index.rows, review)
                });
                let _ = tx.send(Event::Temporary(results));
            } else {
                let _ = tx.send(Event::Scan(idx, summary, path));
            }
        });
    }
    pub fn start(&mut self, update: bool) {
        let dl = &mut self.dl;
        if dl.pending.len() >= 40 {
            dl.hint = "Aguarde a conclusão de um item da fila.".into();
            return;
        }
        let mut s = self.inputs[4].s.trim().to_string();
        let mode = if update {
            if dl.active.iter().chain(&dl.pending).any(|j| j.mode < 0) {
                return;
            }
            -1
        } else {
            if s.is_empty() {
                s = os::clipboard(self.hwnd, None).trim().into();
            }
            if s.is_empty() {
                dl.hint = "Copie um link primeiro.".into();
                return;
            }
            let Ok(u) = transfer::parse(&s) else {
                dl.hint = "Informe um endereço HTTP ou HTTPS válido.".into();
                return;
            };
            if !self.dest.is_dir() || self.dest.starts_with(&self.data) {
                dl.hint = "Escolha uma pasta existente fora dos dados internos do Orbit.".into();
                return;
            }
            self.inputs[4].set("");
            media::detect(u.path(), dl.selected() as i32)
        };
        dl.pending.push_back(Job {
            url: s,
            dest: self.dest.clone(),
            mode,
        });
        dl.hint.clear();
        self.scroll = 0.;
        self.glide = None;
        self.next_job();
    }
    pub fn next_job(&mut self) {
        let animate = self.anim();
        let d = &mut self.dl;
        if d.active.is_some() {
            return;
        }
        let Some(job) = d.pending.pop_front() else {
            return;
        };
        d.picker.show(false, self.now, animate);
        d.layout.show(true, self.now, animate);
        d.title = job.title();
        d.stream = "";
        d.ratio = None;
        d.active = Some(job.clone());
        d.status = "Conectando…".into();
        d.progress = 0.;
        d.cancel = Arc::new(AtomicBool::new(false));
        let cancel = d.cancel.clone();
        let tx = self.tx.clone();
        let data = self.data.clone();
        thread::spawn(move || {
            let result = job
                .run(
                    &data,
                    |msg| {
                        let _ = tx.send(Event::Progress(msg));
                    },
                    || cancel.load(Relaxed),
                )
                .map_err(|e| {
                    if cancel.load(Relaxed) {
                        "Cancelado. Alguns arquivos de mídia podem ficar incompletos para retomada."
                            .into()
                    } else {
                        e.to_string()
                    }
                });
            // Never hit the file system when animating the recent list.
            let len = result
                .as_ref()
                .ok()
                .filter(|p| !p.as_os_str().is_empty())
                .and_then(|p| p.metadata().ok())
                .map(|m| m.len());
            let _ = tx.send(Event::Done(result, len));
        });
    }
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(event) = self.rx.try_recv() {
            self.data_version = self.data_version.wrapping_add(1);
            changed = true;
            match event {
                Event::Power(reply) => self.receive_plans(reply),
                Event::Inventory(v) => self.inventory = Some(v),
                Event::Status(s) => self.install_msg = s,
                Event::Install(s, done) => {
                    self.installing = false;
                    self.inventory = None;
                    for i in done {
                        self.selected.remove(&i);
                    }
                    self.note(s.clone());
                    self.install_msg = s;
                    if self.page != 3 {
                        self.alert(&self.install_msg.clone())
                    } else if self.installed {
                        self.load_installed()
                    }
                }
                Event::Progress(s) => self.dl.receive(s),
                Event::Done(result, size) => {
                    if let Some(job) = self.dl.active.take() {
                        self.note(match &result {
                            Ok(p) if job.mode >= 0 => format!("Download confirmado · {}", leaf(p)),
                            Ok(_) => "Componentes atualizados.".into(),
                            Err(_) => "Download interrompido".into(),
                        });
                        let title = std::mem::take(&mut self.dl.title);
                        self.dl.row_at = self.now;
                        self.dl.past.insert(
                            0,
                            Past {
                                job,
                                result,
                                size,
                                title,
                            },
                        );
                        self.dl.past.truncate(30);
                        self.next_job();
                    }
                }
                Event::Temporary(result) => {
                    self.store.temp_busy = false;
                    if let Some((rows, review)) = result {
                        self.store.set_temp_results(rows, review, self.now);
                    } else {
                        self.store.review.notice =
                            "Não foi possível verificar os temporários.".into();
                    }
                    if self.page == 2 {
                        self.focus = A::None;
                    }
                }
                Event::Scan(index, summary, root) => {
                    self.store.busy = false;
                    if let Some(i) = index {
                        self.note(format!("Análise concluída em {}", leaf(&root)));
                        self.store.current = Some(Scan {
                            root,
                            idx: Arc::new(i),
                            stats: summary,
                        });
                        self.rerank()
                    } else {
                        self.store.notice =
                            "Análise cancelada. Os resultados anteriores foram mantidos.".into()
                    }
                }
                Event::Clean(ids, bytes) => {
                    let msg = self.store.finish_temp(ids, bytes, self.now);
                    self.note(msg);
                    if self.page == 2 {
                        self.focus = A::None;
                    }
                }
            }
        }
        changed
    }
    pub fn install(&mut self) {
        self.installing = true;
        let list: Vec<_> = self
            .catalog
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected.contains(i))
            .map(|(i, a)| (i, a.name))
            .collect();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut done = Vec::new();
            let mut status = vec![];
            for (i, name) in list {
                let _ = tx.send(Event::Status(format!("Instalando {name}…")));
                let mut code = -1;
                if apps::install(i as i32, &mut code) != 0 {
                    status.push("WinGet indisponível. Atualize o Instalador de Aplicativo na Microsoft Store.".into());
                    break;
                }
                if code == 0 {
                    done.push(i);
                    status.push(format!("{name} · WinGet concluiu"))
                } else {
                    status.push(format!("{name} · sem confirmação (0x{code:X})"))
                }
            }
            let _ = tx.send(Event::Install(status.join("   •   "), done));
        });
    }
    pub fn clean(&mut self) {
        self.store.cleaning = true;
        let tx = self.tx.clone();
        let root = self.folders[4].join("Temp");
        let items: Vec<_> = self
            .store
            .chosen
            .iter()
            .map(|&i| (i, self.store.temps[i].clone()))
            .collect();
        thread::spawn(move || unsafe {
            use windows::Win32::System::Com::*;
            let mut done = vec![];
            let mut bytes = 0;
            if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
                for (i, f) in items {
                    if os::recycle(&f, &root) {
                        done.push(i);
                        bytes += f.size
                    }
                }
                CoUninitialize()
            }
            let _ = tx.send(Event::Clean(done, bytes));
        });
    }
    pub fn ask(&mut self) {
        let s = self.inputs[5].s.trim().to_string();
        let text: String = s
            .to_lowercase()
            .nfd()
            .filter(|c| !is_combining_mark(*c))
            .collect();
        self.answer.clear();
        let a = apps::route(&text);
        let disk = &self.disks[self.disk];
        match a.action {
            0 => return,
            1 => {
                self.inputs[4].set(&s);
                self.go(4)
            }
            2 => {
                self.cat = 0;
                self.installed = false;
                let q = if a.app >= 0 {
                    self.catalog[a.app as usize].name.into()
                } else {
                    text.replace("instalar", "")
                        .replace("baixar", "")
                        .replace("aplicativos", "")
                        .replace("apps", "")
                        .trim()
                        .to_string()
                };
                self.inputs[3].set(&q);
                self.go(3)
            }
            3 => self.go(2),
            4 => {
                self.answer = format!(
                    "O processador está em {:0.0}%. A memória em uso é {} de {}.",
                    self.stats.cpu,
                    size((self.stats.ram - self.stats.free) as i64),
                    size(self.stats.ram as i64)
                );
                self.go(5)
            }
            5 => {
                self.answer = format!(
                    "Você tem {} livres de {} no {}.",
                    size(disk.free as i64),
                    size(disk.total as i64),
                    leaf(&disk.path)
                );
                self.go(5)
            }
            6 => self.go(4),
            7 => {
                self.installed = true;
                self.inputs[3].set("");
                self.go(3)
            }
            8 => {
                let p = match a.root {
                    1 => self.folders[3].clone(),
                    2 => self.folders[0].clone(),
                    _ => disk.path.clone(),
                };
                self.store.more = a.limit == 100;
                self.analyze(p, a.mode as usize, false, false)
            }
            9 => self.go(6),
            _ => {
                self.answer="Posso consultar o uso de CPU, memória e disco, analisar arquivos ou abrir um app do catálogo. Escolha um exemplo abaixo.".into();
                self.go(5)
            }
        }
    }
}

#[test]
fn text_history_and_utf8_boundaries() {
    let mut b = Input::default();
    b.set("mídia 🌍");
    b.key(8, false, false, Default::default());
    assert_eq!(b.s, "mídia ");
    b.key(90, true, false, Default::default());
    assert_eq!(b.s, "mídia 🌍");
    b.key(89, true, false, Default::default());
    assert_eq!(b.s, "mídia ");
    b.select();
    b.replace("vídeo");
    b.key(90, true, false, Default::default());
    assert_eq!(&b.s[b.range()], "mídia ");
}

#[test]
fn download_picker_reversal() {
    let mut r = Reveal::default();
    r.show(true, 1., true);
    let f = r.fraction(1.09);
    assert!(f > 0. && f < 1.);
    r.show(false, 1.09, true);
    assert!((f - r.fraction(1.09)).abs() < 0.00001);
    assert_eq!(r.fraction(2.), 0.);
    r.show(true, 2., false);
    assert_eq!(r.fraction(2.), 1.);
}
