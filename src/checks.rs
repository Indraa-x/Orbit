use crate::{
    draw::Canvas,
    index,
    model::{App, A},
    render::{capture, Render},
    window,
};
use std::{
    fs,
    io::Write,
    thread::sleep,
    time::{Duration, Instant},
};
fn record(line: &str) {
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("checks.log")
        .unwrap();
    writeln!(f, "{line}").unwrap()
}
fn click(a: &mut App, c: &Canvas, id: A) {
    let b = a.hits.iter().rev().find(|(_, h)| *h == id).unwrap().0;
    a.pointer((b.left + b.right) / 2., (b.top + b.bottom) / 2.);
    assert_eq!(a.hover, id);
    window::down(a, c);
    window::up(a);
}
fn advance(a: &mut App) {
    for _ in 0..80 {
        a.now += 0.016;
        a.tick();
    }
}
pub fn run(a: &mut App, c: &Canvas, r: &mut Render) {
    std::panic::set_hook(Box::new(|info| record(&info.to_string())));
    let wd = std::env::current_dir().unwrap();
    a.data = wd.join("data");
    a.dest = wd.join(format!("run-{}", crate::stamp())).join("Downloads");
    fs::create_dir_all(&a.dest).unwrap();
    a.opaque = false;
    a.motion = true;
    a.system_motion = true;
    record("begin");
    for t in [0., 0.18, 0.41, 0.57, 0.7, 0.95] {
        a.now = t;
        a.tick();
        r.frame(a, c).unwrap();
    }
    assert!(!c.bitmaps.borrow().contains_key(""));
    record("startup");
    for i in [3, 4, 1, 2, 0, 3] {
        click(a, c, A::Nav(i));
        assert_eq!(a.page, i);
        for _ in 0..20 {
            a.now += 0.016;
            a.tick();
            r.frame(a, c).unwrap()
        }
        assert!((a.dock.aim as f32 - 95. * i as f32).abs() < 1.);
    }
    record("dock");
    a.pointer(a.w / 2. - 190., a.h - 50.);
    a.now += 0.016;
    a.tick();
    assert!(a.dock.x.value > 0. && a.dock.x.value < 285.);
    a.pointer(-5., -5.);
    advance(a);
    assert_eq!(a.dock.x.value, 285.);
    let cat = a.catbar;
    a.pointer(cat.right - 45., (cat.top + cat.bottom) / 2.);
    a.now += 0.016;
    a.tick();
    assert!(a.categories.x.value > 0. && a.categories.x.value < a.categories.aim && a.cat == 0);
    a.pointer(-5., -5.);
    advance(a);
    assert_eq!(a.categories.x.value, 0.);
    record("hover and return");

    click(a, c, A::Cat(2));
    advance(a);
    r.frame(a, c).unwrap();
    assert_eq!(a.cat, 2);
    click(a, c, A::Cat(0));
    advance(a);
    r.frame(a, c).unwrap();
    assert!(a.max > 0.);
    a.wheel(160.);
    a.now += 0.03;
    a.tick();
    assert!(a.scroll > 0. && a.scroll < 160.);
    advance(a);
    assert_eq!(a.scroll, 160.);
    for i in 1..=5 {
        window::keyboard(a, 48 + i, true, false);
        assert_eq!(a.page, i as usize - 1);
    }
    window::keyboard(a, 75, true, false);
    assert_eq!(a.page, 5);
    a.inputs[5].set("http://127.0.0.1:19637/sample.mp4");
    a.ask();
    assert_eq!(a.page, 4);
    a.inputs[4].set("");
    a.inputs[5].set("");
    record("categories, scroll, shortcuts, assistant");
    a.pointer(-1., -1.);
    a.w = 1160.;
    a.h = 780.;
    for i in 0..=6 {
        a.go(i);
        advance(a);
        capture(a, &format!("screen{i}.png")).unwrap();
    }
    for (w, h) in [(865., 590.), (1366., 768.), (1920., 1080.)] {
        a.w = w;
        a.h = h;
        for i in 0..=6 {
            a.go(i);
            advance(a);
            capture(a, &format!("size{w}-{i}.png")).unwrap();
        }
    }
    record("screens");
    assert_eq!(a.catalog.len(), 107);
    unsafe {
        c.rt.BeginDraw();
        for p in &a.catalog {
            c.icon(p.id, crate::draw::r(0., 0., 40., 40.), 1.);
        }
        c.rt.EndDraw(None, None).unwrap();
    }
    assert!(c.count() >= 107);
    record("icons");
    a.go(3);
    a.launch(A::Installed(1), false);
    let wait = Instant::now();
    while a.inventory.is_none() {
        sleep(Duration::from_millis(30));
        a.poll();
        assert!(wait.elapsed().as_secs() < 10);
    }
    record(&format!(
        "inventory {}",
        a.inventory.as_ref().unwrap().len()
    ));
    a.launch(A::Installed(0), false);
    a.launch(A::Select(0), false);
    a.launch(A::Install, false);
    assert!(a.popup.is_some() && !a.installing);
    window::keyboard(a, 27, false, false);
    assert!(a.popup.is_none() && !a.installing);
    a.go(2);
    wait_plans(a);
    record(&format!("plans {}", a.plans.len()));
    if a.plans.len() > 1 {
        a.launch(A::Plan(1), false);
        assert!(a.popup.is_some());
        a.launch(A::OK, false);
    }
    a.folders[4] = a.dest.parent().unwrap().to_owned();
    let temp = a.folders[4].join("Temp");
    fs::create_dir_all(&temp).unwrap();
    let test = temp.join("arquivo de teste.tmp");
    fs::write(&test, b"sample").unwrap();
    fs::write(temp.join("new.tmp"), b"recent").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&test)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(10 * 86400))
        .unwrap();
    a.launch(A::Temp, false);
    while a.store.temp_busy {
        sleep(Duration::from_millis(20));
        a.poll();
    }
    assert_eq!(a.store.temps.len(), 1);
    assert!(crate::os::valid(&a.store.temps[0], &temp));
    a.launch(A::AllTemp, false);
    a.launch(A::Clean, false);
    assert!(a.popup.is_some());
    a.launch(A::OK, false);
    assert!(test.exists() && !a.store.cleaning);
    fs::write(&test, b"changed").unwrap();
    assert!(!crate::os::valid(&a.store.temps[0], &temp));
    a.launch(A::Motion, false);
    a.go(0);
    assert!(!a.anim() && a.transition().0 == (0., 1.));
    a.launch(A::Motion, false);
    a.launch(A::Opaque, false);
    assert!(a.data.join("prefs.txt").is_file());
    a.launch(A::Opaque, false);
    record("temp eligibility, change check, confirmations, preferences, reduced motion");

    let root: Vec<_> = format!(r"{}\System32", std::env::var("SystemRoot").unwrap())
        .encode_utf16()
        .collect();
    for _ in 0..6 {
        let t = Instant::now();
        let mut stats = index::Summary::default();
        let idx = index::build(&root, 0, &|_| 0, &mut stats, None).unwrap();
        let mut total = 0;
        idx.rank(1, -1, 20, &[], &[], |i| total += i.size);
        record(&format!(
            "index {:0.3} {} {} {} {} {}",
            t.elapsed().as_secs_f64() * 1000.,
            stats.count,
            stats.skipped,
            stats.links,
            stats.totals.iter().sum::<i64>(),
            total
        ));
    }
    a.go(4);
    a.inputs[4].set("link inválido");
    a.start(false);
    assert!(a.dl.active.is_none() && !a.dl.hint.is_empty());
    for m in [4, 3, 0, 1, 2, 5, 6, 7, 8] {
        a.inputs[4].set("http://127.0.0.1:19637/sample.mp4");
        if crate::media::cap(m as i32).is_some() {
            a.launch(A::Format(1), false);
            a.launch(A::Quality(m), false);
            assert_eq!(a.dl.selected(), m);
        } else {
            a.launch(A::Format(m), false);
        }
        a.start(false);
    }
    assert_eq!(a.dl.pending.len(), 8);
    let t = Instant::now();
    let mut progress = std::collections::HashSet::new();
    while a.dl.active.is_some() {
        sleep(Duration::from_millis(25));
        a.poll();
        if let Some(job) = &a.dl.active {
            if a.dl.ratio.is_some() && progress.insert(job.mode) {
                record(&format!("progress {} {}", job.mode, a.dl.status));
            }
        }
        assert!(t.elapsed().as_secs() < 160);
    }
    for p in &a.dl.past {
        record(&format!(
            "download {} {:?} {}",
            p.job.mode,
            p.result.as_ref().map(|f| f.metadata().unwrap().len()),
            p.title
        ));
    }
    assert_eq!(a.dl.past.len(), 9);
    assert!(a
        .dl
        .past
        .iter()
        .all(|p| p.result.is_ok() && p.size.is_some_and(|v| v > 0)));
    let files =
        a.dl.past
            .iter()
            .map(|p| p.result.clone().unwrap())
            .collect::<Vec<_>>();
    a.launch(A::ClearHistory, false);
    assert!(a.dl.past.is_empty() && files.iter().all(|f| f.exists()));
    record("list cleared, all 9 files retained");
    a.analyze(a.dest.clone(), 1, false, false);
    while a.store.busy {
        sleep(Duration::from_millis(30));
        a.poll();
    }
    assert!(a.store.visible.len() >= 5);
    a.store
        .cancel
        .store(false, std::sync::atomic::Ordering::Relaxed);
    a.store.busy = true;
    r.frame(a, c).unwrap();
    click(a, c, A::CancelScan);
    assert!(a.store.cancel.load(std::sync::atomic::Ordering::Relaxed));
    a.store.busy = false;
    let cancelled = crate::transfer::Job {
        url: "http://127.0.0.1:19637/sample.mp4".into(),
        dest: a.dest.clone(),
        mode: 3,
    }
    .run(&a.data, |_| {}, || true);
    assert!(cancelled.is_err());
    assert!(!fs::read_dir(&a.dest)
        .unwrap()
        .flatten()
        .any(|e| e.path().extension().is_some_and(|e| e == "part")));
    record("pass");
}

// Replay the original two 20 ms trajectories. No system changes or network.
pub fn visual() {
    use crate::{draw::*, ui::View};
    std::panic::set_hook(Box::new(|info| {
        fs::write("visual.log", info.to_string()).unwrap()
    }));
    let mut a = App::new(Default::default());
    a.opaque = false;
    a.motion = true;
    a.system_motion = true;
    a.intro = false;
    a.now = 2.;
    a.tick();
    a.w = 1160.;
    a.h = 780.;
    if std::env::args().any(|s| s == "--badges") {
        let mut log = String::new();
        for dpi in [96, 120, 144, 192] {
            let pos = |i: usize| {
                (
                    12. + (i % 14) as f32 * 64. + [0.5, 0.1666565, 0.83331299][i % 3],
                    12.6 + (i / 14) as f32 * 64.,
                )
            };
            for cache in [false, true] {
                unsafe {
                    snapshot(
                        factory().unwrap(),
                        dpi as f32,
                        896 * dpi / 96,
                        512 * dpi / 96,
                        |c| {
                            if cache {
                                c.bake_icons(&a.catalog, 0, a.catalog.len())?;
                                for start in (0..a.catalog.len()).step_by(3) {
                                    c.bake_at(&a.catalog, start, start + 3, pos)?;
                                }
                            }
                            c.rt.BeginDraw();
                            c.clear();
                            for (i, p) in a.catalog.iter().enumerate() {
                                let (x, y) = pos(i);
                                c.grid_icon(p, i, x, y, cache);
                            }
                            c.rt.EndDraw(None, None)
                        },
                        &format!("badges-{dpi}-{cache}.png"),
                    )
                    .unwrap();
                }
            }
            let pic = |flag: bool| {
                image::open(format!("badges-{dpi}-{flag}.png"))
                    .unwrap()
                    .to_rgb8()
            };
            let (original, cached) = (pic(false), pic(true));
            let delta = original
                .iter()
                .zip(cached.iter())
                .map(|(a, b)| a.abs_diff(*b));
            let avg = delta.clone().map(f64::from).sum::<f64>() / original.len() as f64;
            log.push_str(&format!(
                "{dpi} DPI / {} badges / mean {avg:.5} peak {}\n",
                a.catalog.len(),
                delta.max().unwrap()
            ));
            assert!(avg < 0.1, "{log}");
        }
        fs::write("visual.log", log).unwrap();
        return;
    }
    if std::env::args().any(|s| s == "--downloads") {
        downloads(&mut a);
        fs::write("visual.log", "downloads OK").unwrap();
        return;
    }
    if std::env::args().any(|s| s == "--motion") {
        motion_frames(&mut a);
        fs::write("visual.log", "motion OK").unwrap();
        return;
    }
    if std::env::args().any(|s| s == "--rows") {
        row_frames(&mut a);
        fs::write("visual.log", "rows OK").unwrap();
        return;
    }
    if std::env::args().any(|s| s == "--optimize") {
        optimize(&mut a);
        fs::write("visual.log", "optimize OK").unwrap();
        return;
    }
    if std::env::args().any(|s| s == "--review") {
        review(&mut a);
        fs::write("visual.log", "review OK").unwrap();
        return;
    }
    for i in [0, 1, 2, 3, 4, 5, 6] {
        a.go(i);
        advance(&mut a);
        capture(&mut a, &format!("screen{i}.png")).unwrap();
    }
    a.go(0);
    advance(&mut a);
    // A reproducible gauge-only test. The percentage matches the saved reference.
    let mut q = a.disks[a.disk].clone();
    q.free = 5525u64 << 30;
    q.total = 47590u64 << 30;
    std::mem::swap(&mut a.disks[a.disk], &mut q);
    a.change = a.now - 0.515;
    capture(&mut a, "gauge.png").unwrap();
    a.disks[a.disk] = q;
    // Scope the shared factory to this replay so all COM objects are
    // released on the rendering thread before normal process shutdown.
    let device = factory().unwrap();
    let full = std::env::args().any(|s| s == "--all-frames");
    a.go(0);
    advance(&mut a);
    let mut n = 0;
    for (i, count) in [(0, 32), (1, 36), (2, 36), (3, 36), (4, 36), (5, 36)] {
        if i == 5 {
            a.dock.target(0., 0., true)
        } else {
            a.dock.follow((i as f32 + 0.5) * 95., 95., 5, false, true)
        }
        for _ in 0..count {
            a.dock.step(0.02, false);
            if full || [0, 4, 20, 32, 35, 38, 42, 65, 99, 143, 162, 180, 189, 211].contains(&n) {
                unsafe {
                    snapshot(
                        device.clone(),
                        192.,
                        1120,
                        188,
                        |c| {
                            c.rt.BeginDraw();
                            c.clear();
                            c.glow(420., 94., 370., 130., 0x2a4770, 65. / 255.);
                            c.glow(85.5, 104.5, 275., 102.5, 0xa02c57, 56. / 255.);
                            c.prepare_plate(&a, None);
                            c.fade(r(0., -21., 560., 115.), 0., (INK, 0.), (INK, 0.9), true);
                            View::new(&a, c).dock();
                            c.rt.EndDraw(None, None)
                        },
                        &format!("dock{n:03}.png"),
                    )
                    .unwrap();
                }
            }
            n += 1;
        }
    }
    a.go(3);
    advance(&mut a);
    let step = 994. / 8.;
    n = 0;
    for (i, count) in [
        (0, 10),
        (1, 34),
        (2, 31),
        (3, 31),
        (4, 31),
        (5, 31),
        (6, 31),
        (7, 31),
        (8, 31),
        (9, 38),
    ] {
        if i == 9 {
            a.categories.target(0., 0., true)
        } else if i > 0 {
            a.categories
                .follow((i as f32 - 0.5) * step, step, 8, false, true)
        }
        for _ in 0..count {
            a.categories.step(0.02, false);
            if full || [0, 15, 44, 47, 51, 77, 128, 170, 211, 243, 265, 298].contains(&n) {
                unsafe {
                    snapshot(
                        device.clone(),
                        96.,
                        1040,
                        108,
                        |c| {
                            c.rt.BeginDraw();
                            c.clear();
                            View::new(&a, c).segments(
                                r(20., 34., 1000., 40.),
                                &crate::model::CATS,
                                0,
                                A::Cat,
                            );
                            c.rt.EndDraw(None, None)
                        },
                        &format!("category{n:03}.png"),
                    )
                    .unwrap();
                }
            }
            n += 1;
        }
    }
    // Compare retained-strip updates with a fresh composition at the same
    // times, with overlapping motion, reversals and no scrolling. Replaying
    // within one Begin/End sequence per frame catches stale pixels.
    a.go(3);
    a.scroll = 0.;
    advance(&mut a);
    for dpi in [96., 120., 144., 192.] {
        for partial in [false, true] {
            a.categories = Default::default();
            a.dock = Default::default();
            a.dock.target(285., 0., false);
            a.pointer(-22., -22.);
            a.now = 20.;
            a.change = 2.;
            a.action_at = 1.;
            a.up_at = 1.;
            a.last_lens = a.now;
            let scale = dpi / 96.;
            let mut display = Render::default();
            unsafe {
                snapshot(
                    device.clone(),
                    dpi,
                    (1160. * scale) as i32,
                    (780. * scale) as i32,
                    |c| {
                        display.frame(&mut a, c)?;
                        for (x, y) in [
                            (840., 215.),
                            (135., 215.),
                            (381., 731.),
                            (760., 731.),
                            (476., 731.),
                        ] {
                            a.pointer(x, y);
                            for _ in 0..4 {
                                a.now += 0.014;
                                a.advance_lenses();
                                display.timer = partial;
                                display.frame(&mut a, c)?;
                            }
                        }
                        assert!(a.categories.running && a.dock.running);
                        assert!(c.has_strips(3));
                        assert_eq!(display.reuse_count > 0, partial);
                        Ok(())
                    },
                    &format!("layers-{dpi}-{partial}.png"),
                )
                .unwrap();
            }
        }
    }
    fs::write("visual.log", "ok").unwrap()
}

// Deterministic in-memory fixture. No file in the user's temp directory is
// queried or changed. Clean is only exercised through its Cancel action.
fn review(a: &mut App) {
    use crate::temporary::{example, Review};
    let snap = |app: &mut App, id: &str| {
        advance(app);
        capture(app, &format!("{id}.png")).unwrap();
    };
    fn press(a: &mut App, id: A) {
        let b = a
            .hits
            .iter()
            .find(|(_, t)| *t == id)
            .unwrap_or_else(|| panic!("no target {id:?}"))
            .0;
        let x = (b.left + b.right) * 0.5;
        let y = (b.top + b.bottom) * 0.5;
        assert_eq!(a.hit(x, y), id);
        a.launch(id, false);
    }
    a.go(2);
    wait_plans(a);
    snap(a, "empty");
    let mut rows = vec![];
    for i in 0..112 {
        let bytes = [861, 841, 837, 832, 830].get(i).copied().unwrap_or(158);
        let path = format!(r"C:\Temp\Cache\Lote-{:03}\asset", i + 1);
        rows.push(example(&path, bytes, (i as i64 % 35) + 9));
    }
    for (n, name, bytes) in [
        (30, "sessão.tmp", 431),
        (20, "conexão.log", 382),
        (12, "foto.png", 362),
        (6, "backup.zip", 472),
    ] {
        for i in 0..n {
            rows.push(example(&format!(r"C:\Temp\Dados\{i}-{name}"), bytes, 14))
        }
    }
    rows.sort_by_key(|f| std::cmp::Reverse(f.size));
    let fixtures = Review::list(&rows, 0);
    a.store.set_temp_results(rows, fixtures, a.now);
    assert_eq!(a.store.temps.len(), 180);
    assert!(a.store.chosen.is_empty());
    snap(a, "groups");
    press(a, A::TempDetail(0));
    snap(a, "files");
    press(a, A::ToggleTemp(0));
    press(a, A::ToggleTemp(2));
    snap(a, "files-picked");
    press(a, A::Clean);
    snap(a, "confirm-duplicates");
    press(a, A::OK);
    snap(a, "files-resumed");
    press(a, A::TempPage(1));
    snap(a, "second");
    window::keyboard(a, 35, false, false);
    snap(a, "partial-last-page");
    assert_eq!(a.store.review.page, 22);
    assert_eq!(
        a.hits
            .iter()
            .filter(|(_, id)| matches!(id, A::ToggleTemp(_)))
            .count(),
        2
    );
    window::keyboard(a, 36, false, false);
    assert_eq!(a.store.review.page, 0);
    window::keyboard(a, 39, false, false);
    assert_eq!(a.store.review.page, 1);
    window::keyboard(a, 37, false, false);
    assert_eq!(a.store.review.page, 0);
    window::keyboard(a, 27, false, false);
    assert_eq!(a.page, 2);
    snap(a, "partial");
    press(a, A::TempGroup(1));
    press(a, A::TempGroup(2));
    assert_eq!(a.store.chosen.len(), 52);
    snap(a, "picked");
    press(a, A::Clean);
    assert!(a.popup.is_some());
    snap(a, "confirm");
    press(a, A::OK);
    snap(a, "cancelled");
    press(a, A::ClearTemp);
    assert!(a.store.chosen.is_empty());
    press(a, A::AllTemp);
    assert_eq!(a.store.chosen.len(), 180);
    snap(a, "all");
    press(a, A::AllTemp);
    assert!(a.store.chosen.is_empty());
    a.w = 865.;
    a.h = 590.;
    snap(a, "small");
    assert!(
        a.hits
            .iter()
            .find(|(_, id)| *id == A::AllTemp)
            .unwrap()
            .0
            .bottom
            < a.h - 85.
    );
    a.scroll = 71.;
    snap(a, "small-offset");
    a.w = 1366.;
    a.h = 768.;
    a.scroll = 0.;
    snap(a, "large");
    a.w = 865.;
    a.h = 590.;
    let mut extra = std::mem::take(&mut a.store.temps);
    extra.push(example(r"C:\Temp\x.dat", 15, 19));
    let v = Review::list(&extra, 1);
    assert_eq!(v.groups.len(), 6);
    a.store.set_temp_results(extra, v, a.now);
    a.store.toggle_file(0);
    snap(a, "six");
    assert!(
        a.hits
            .iter()
            .find(|(_, id)| *id == A::Clean)
            .unwrap()
            .0
            .bottom
            < a.h - 85.
    );
    a.w = 1160.;
    a.h = 780.;
    let rows = (0..180)
        .map(|i| example(&format!(r"C:\Temp\cache-{i}\asset"), 256, 15))
        .collect::<Vec<_>>();
    let v = Review::list(&rows, 0);
    a.store.set_temp_results(rows, v, a.now);
    snap(a, "one-type");
    press(a, A::TempDetail(0));
    crate::window::keyboard(a, 35, false, false);
    assert_eq!(a.store.review.page, 35);
    snap(a, "last-page");
    press(a, A::ToggleTemp(179));
    snap(a, "last-picked");
    press(a, A::Clean);
    assert!(a.popup.is_some());
    snap(a, "last-confirm");
    press(a, A::OK);
    assert!(!a.store.cleaning);
    a.store
        .set_temp_results(vec![], Review::list(&[], 0), a.now);
    snap(a, "none");
    a.store
        .set_temp_results(vec![], Review::list(&[], 1), a.now);
    snap(a, "skipped");
}

fn wait_plans(a: &mut App) {
    for _ in 0..250 {
        if !a.power.pending {
            return;
        }
        sleep(Duration::from_millis(10));
        a.poll();
    }
    assert!(!a.power.pending);
}

fn optimize(a: &mut App) {
    fn snap(a: &mut App, tag: &str) {
        advance(a);
        capture(a, &format!("{tag}.png")).unwrap();
    }
    fn hit(a: &App, id: A) -> (f32, f32) {
        let b = a
            .hits
            .iter()
            .find(|(_, t)| *t == id)
            .unwrap_or_else(|| panic!("missing {id:?}"))
            .0;
        let (x, y) = ((b.left + b.right) * 0.5, (b.top + b.bottom) * 0.5);
        assert_eq!(a.hit(x, y), id);
        (x, y)
    }
    a.go(2);
    wait_plans(a);
    snap(a, "optimize");
    for i in 0..4 {
        hit(a, A::Settings(i));
    }
    let (x, y) = hit(a, A::Settings(1));
    a.pointer(x, y);
    snap(a, "hover");
    a.pointer(-30., -30.);
    if a.plans.len() > 1 {
        hit(a, A::Plans);
        a.launch(A::Plans, false);
        a.now += 0.065;
        a.tick();
        capture(a, "half.png").unwrap();
        snap(a, "expanded");
        hit(a, A::Plan(1));
        a.launch(A::Plan(1), false);
        assert!(a.popup.is_some() && !a.power.applying);
        snap(a, "dialog");
        window::keyboard(a, 27, false, false);
        assert!(a.popup.is_none() && a.power.open);
        a.undo = Some(a.plans[1].0);
        snap(a, "undo");
        hit(a, A::Undo);
        a.launch(A::Undo, false);
        assert!(a.popup.is_some());
        a.launch(A::OK, false);
        window::keyboard(a, 27, false, false);
        assert!(!a.power.open);
        a.undo = None;
    }
    a.w = 865.;
    a.h = 590.;
    snap(a, "small");
    a.scroll = a.max;
    snap(a, "scrolled");
    a.scroll = 0.;
    a.plans = (0..12)
        .map(|i| {
            (
                crate::system::test_scheme(i),
                format!("{} • {i}", "Plano de energia personalizado ".repeat(5)),
            )
        })
        .collect();
    a.undo = Some(a.plans[1].0);
    a.motion = false;
    a.launch(A::Plans, false);
    assert_eq!(a.power.fraction(a.now, false), 1.);
    snap(a, "long");
    a.scroll = 391.;
    snap(a, "many");
    hit(a, A::Plan(11));
    a.launch(A::Plans, false);
    a.scroll = 0.;
    a.motion = true;
    a.plans.truncate(1);
    snap(a, "only");
    a.plans.clear();
    snap(a, "no-plans");
}

// Replay two consecutive hovers on the same retained target and compare them
// with a clean frame. The fixture never launches a Windows setting.
fn row_frames(a: &mut App) {
    use crate::draw::{factory, snapshot};
    let device = factory().unwrap();
    for page in [2, 3] {
        for dpi in [96., 120., 144., 192.] {
            for partial in [false, true] {
                a.go(page);
                if page == 2 {
                    wait_plans(a);
                }
                a.responses.clear();
                a.hover = A::None;
                a.pointer(-22., -22.);
                a.now = 23.;
                a.last_lens = a.now;
                a.change = 1.;
                a.action_at = 1.;
                a.up_at = 1.;
                a.categories = Default::default();
                a.dock.target(page as f32 * 95., 0., false);
                a.dock.running = false;
                let scale = dpi / 96.;
                let mut display = Render::default();
                unsafe {
                    snapshot(
                        device.clone(),
                        dpi,
                        (1160. * scale) as i32,
                        (780. * scale) as i32,
                        |c| {
                            display.frame(a, c)?;
                            for i in 0..2 {
                                let id = if page == 2 {
                                    A::Settings(i)
                                } else {
                                    A::Select(i)
                                };
                                let b = a.hits.iter().find(|h| h.1 == id).unwrap().0;
                                a.pointer((b.left + b.right) / 2., (b.top + b.bottom) / 2.);
                                for _ in 0..5 {
                                    a.now += 0.017;
                                    display.timer = partial;
                                    display.frame(a, c)?;
                                }
                            }
                            assert_eq!(display.row_reuse > 0, partial);
                            Ok(())
                        },
                        &format!("rows-{page}-{dpi}-{partial}.png"),
                    )
                    .unwrap();
                }
            }
        }
    }
}

fn motion_frames(a: &mut App) {
    use crate::draw::{factory, snapshot};
    let fac = factory().unwrap();
    a.go(2);
    wait_plans(a);
    a.plans = [
        "Atlas Power Scheme",
        "Equilibrado",
        "Alto desempenho",
        "Economia de energia",
        "ChrisTitus - Ultimate Power Plan",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, n)| (crate::system::test_scheme(i as u32 + 1), n.into()))
    .collect();
    advance(a);
    for (w, h, dpi) in [
        (1160, 780, 96),
        (865, 590, 96),
        (1160, 780, 120),
        (1160, 780, 144),
        (1160, 780, 192),
    ] {
        for frame in [0, 1, 4, 9, 13, 20, 25, 32] {
            a.power = Default::default();
            a.now = 5.;
            a.scroll = 0.;
            a.action_at = 2.;
            a.change = 1.;
            a.last = 5.;
            a.responses.clear();
            a.hover = A::None;
            let mut display = Render::default();
            let file = format!("motion-{w}-{dpi}-{frame}.png");
            unsafe {
                snapshot(
                    fac.clone(),
                    dpi as f32,
                    w * dpi / 96,
                    h * dpi / 96,
                    |c| {
                        display.frame(a, c)?;
                        let b = a.hits.iter().find(|z| z.1 == A::Plans).unwrap().0;
                        a.pointer(b.left + 24., b.top + 12.);
                        a.now = 5.25;
                        display.frame(a, c)?;
                        for j in 0..=frame {
                            a.now = 5.25 + j as f32 / 75.;
                            if j == 0 || j == 21 {
                                a.press = A::Plans;
                                a.down_at = a.now;
                                a.feedback(A::Plans);
                                window::up(a);
                            }
                            display.timer = j != 0 && j != 21;
                            display.frame(a, c)?;
                        }
                        assert_eq!(a.power.open, frame < 21);
                        Ok(())
                    },
                    &file,
                )
                .unwrap();
            }
        }
    }
}

fn downloads(a: &mut App) {
    use crate::{
        model::Past,
        progress::{Transfer, Update},
        transfer::Job,
    };
    use std::path::PathBuf;
    let hit = |a: &App, id: A| {
        let b = a
            .hits
            .iter()
            .find(|(_, t)| *t == id)
            .unwrap_or_else(|| panic!("missing {id:?}"))
            .0;
        let pos = ((b.left + b.right) / 2., (b.top + b.bottom) / 2.);
        assert_eq!(a.hit(pos.0, pos.1), id);
        pos
    };
    let snap = |a: &mut App, name: &str| capture(a, &format!("{name}.png")).unwrap();
    a.dest = PathBuf::from("Downloads");
    a.go(4);
    advance(a);
    snap(a, "downloads");
    for id in [
        A::Dest,
        A::Open,
        A::Start,
        A::Field,
        A::Format(4),
        A::Format(0),
        A::Format(1),
        A::Format(2),
        A::Format(3),
    ] {
        hit(a, id);
    }
    a.inputs[4].set("https://www.youtube.com/watch?v=exemplo");
    a.launch(A::Format(1), false);
    a.now += 0.11;
    snap(a, "formats-moving");
    advance(a);
    snap(a, "formats");
    for (id, _) in crate::media::CAPS {
        hit(a, A::Quality(id as usize));
    }
    a.launch(A::Quality(5), false);
    advance(a);
    assert_eq!(a.dl.selected(), 5);
    snap(a, "filled");
    a.inputs[4].set("");
    a.dl.hint = "Informe um endereço HTTP ou HTTPS válido.".into();
    snap(a, "invalid");
    a.dl.hint.clear();
    let job = |mode| Job {
        url: "https://www.youtube.com/watch?v=exemplo".into(),
        dest: PathBuf::from("Downloads"),
        mode,
    };
    a.dl.active = Some(job(5));
    a.dl.title = "Travessia dos Alpes em 4K".into();
    a.dl.layout.show(true, a.now, true);
    a.dl.receive(Update::Status("Lendo informações do vídeo…".into()));
    a.now += 0.10;
    snap(a, "queue-moving");
    advance(a);
    snap(a, "connecting");
    a.dl.receive(Update::Bytes(Transfer {
        bytes: 184 * 1048576,
        total: Some(320 * 1048576),
        estimated: false,
        eta: Some(17),
        stream: "Baixando vídeo",
        speed: Some(8. * 1048576.),
    }));
    a.dl.progress = 0.575;
    a.dl.pending.push_back(job(2));
    let previous = |mode, result: Result<PathBuf, String>, size| Past {
        job: job(mode),
        title: "Sessão acústica ao vivo".into(),
        result,
        size,
    };
    a.dl.past.push(previous(
        2,
        Ok("Piano ao entardecer.mp3".into()),
        Some(8249326),
    ));
    a.dl.past.push(previous(
        1,
        Ok("Viagem pelo litoral.mp4".into()),
        Some(142287680),
    ));
    snap(a, "queue");
    for id in [A::Cancel, A::Remove(0), A::ClearHistory, A::History(0)] {
        hit(a, id);
    }
    a.launch(A::Remove(0), false);
    assert!(a.dl.pending.is_empty());
    a.dl.active = None;
    a.dl.past.insert(
        0,
        previous(0, Err("O vídeo não está disponível.".into()), None),
    );
    a.dl.past.push(previous(3, Err("Cancelado".into()), None));
    advance(a);
    snap(a, "recent");
    hit(a, A::Retry(0));
    a.launch(A::History(0), false);
    assert!(a.popup.is_some());
    a.launch(A::OK, false);
    a.launch(A::ClearHistory, false);
    advance(a);
    assert!(a.dl.past.is_empty());
    a.w = 865.;
    a.h = 590.;
    a.dest = PathBuf::from("Uma pasta de destino com um nome bem comprido para exportar vídeos");
    a.launch(A::Format(1), false);
    advance(a);
    snap(a, "small");
    a.launch(A::Quality(7), false);
    a.dl.active = Some(job(7));
    a.dl.title =
        "Passeio pela Serra do Rio do Rastro · imagens da estrada e do mirante ao pôr do sol"
            .into();
    a.dl.layout.show(true, a.now, false);
    advance(a);
    snap(a, "small-active");
    for id in [
        A::Dest,
        A::Open,
        A::Start,
        A::Field,
        A::Cancel,
        A::Format(1),
    ] {
        hit(a, id);
    }
    for _ in 0..40 {
        a.dl.pending.push_back(job(2));
    }
    for _ in 0..30 {
        a.dl.past
            .push(previous(3, Ok("trilha.zip".into()), Some(3000000)));
    }
    snap(a, "many");
    assert!(a.max > 3000.);
    a.scroll = a.max;
    snap(a, "last");
    hit(a, A::History(29));
    a.scroll = 0.;
    a.motion = false;
    a.launch(A::Format(1), false);
    assert_eq!(a.dl.picker.fraction(a.now), 1.);
    window::keyboard(a, 27, false, false);
    assert_eq!(a.dl.picker.fraction(a.now), 0.);
    a.w = 1160.;
    a.h = 780.;
    a.dl.pending.clear();
    a.dl.past.clear();
    a.dl.active = None;
    a.dl.layout.show(false, a.now, false);
    a.dest = "Downloads".into();
    for dpi in [120, 144, 192] {
        unsafe {
            crate::draw::snapshot(
                crate::draw::factory().unwrap(),
                dpi as f32,
                1160 * dpi / 96,
                780 * dpi / 96,
                |c| Render::default().frame(a, c),
                &format!("dpi-{dpi}.png"),
            )
            .unwrap();
        }
        hit(a, A::Format(1));
        hit(a, A::Start);
    }
}
