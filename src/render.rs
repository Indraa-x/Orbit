use crate::{draw::*, model::*, ui::View};
use windows::{core::*, Win32::Graphics::Direct2D::*};
pub struct Layer {
    canvas: Canvas,
    rt: ID2D1BitmapRenderTarget,
}
impl Layer {
    fn new(c: &Canvas) -> Result<Self> {
        unsafe {
            let rt = c.rt.CreateCompatibleRenderTarget(
                None,
                None,
                None,
                D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
            )?;
            let mut canvas = Canvas::new(c.fac.clone(), rt.cast()?, c.w, c.h, c.dpi)?;
            canvas.atlas = c.atlas.clone();
            canvas.bitmaps = c.bitmaps.clone();
            canvas.layouts = c.layouts.clone();
            Ok(Self { canvas, rt })
        }
    }
    fn composite(&self, c: &Canvas, (x, alpha): (f32, f32)) -> Result<()> {
        unsafe {
            if alpha > 0. {
                let bmp = self.rt.GetBitmap()?;
                c.rt.DrawBitmap(
                    &bmp,
                    Some(&r(x, 0., c.w, c.h)),
                    alpha,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                )
            }
            Ok(())
        }
    }
}
#[derive(Default)]
pub struct Render {
    pub timer: bool,
    tracks: u8,
    prepared: u8,
    frozen: Option<(u64, usize, f32)>,
    data_version: u64,
    #[cfg(feature = "checks")]
    pub reuse_count: usize,
    #[cfg(feature = "checks")]
    pub row_reuse: usize,
    sampled: f32,
    settled: Option<Scene>,
    page: Option<Layer>,
    last: Option<Layer>,
    spare: [Option<Layer>; 2],
    used: f32,
    nav: u64,
    extent: (f32, f32),
}
// Between transitions keep the small view state, not a full-size bitmap.
// Repaint the outgoing page once when switching tabs. Hit testing, scroll
// ranges and edit controls always belong to the newly selected page.
struct Scene {
    page: usize,
    scroll: f32,
    max: f32,
    change: f32,
    categories: Lens,
}
impl Scene {
    fn current(a: &App) -> Self {
        Self {
            page: a.page,
            scroll: a.scroll,
            max: a.max,
            change: a.change,
            categories: a.categories,
        }
    }
    fn apply(self, a: &mut App) {
        (a.page, a.scroll, a.max, a.change, a.categories) = (
            self.page,
            self.scroll,
            self.max,
            self.change,
            self.categories,
        );
    }
    fn outgoing(self, a: &mut App, layer: Layer) -> Result<Layer> {
        let saved = Self::current(a);
        self.apply(a);
        unsafe { layer.rt.BeginDraw() };
        background(&layer.canvas);
        let extent = View::new(a, &layer.canvas).page();
        scrollbar(a, &layer.canvas, extent);
        saved.apply(a);
        unsafe { layer.rt.EndDraw(None, None)? };
        Ok(layer)
    }
}
fn background(c: &Canvas) {
    c.clear();
    c.glow(c.w / 2. + 140., c.h, 370., 130., 0x2a4770, 65. / 255.);
    c.glow(
        c.w / 2. - 194.5,
        c.h + 10.5,
        275.,
        102.5,
        0xa02c57,
        56. / 255.,
    );
}
fn scrollbar(a: &App, c: &Canvas, extent: f32) {
    if extent > 0. {
        let h = (c.h * c.h / (extent + c.h)).max(28.).min(c.h - 8.);
        let b = r(c.w - 15., 4. + a.scroll / extent * (c.h - h - 8.), 12., h);
        c.rect(b, 3., 0x484d5f)
    }
}
fn content(a: &mut App, c: &Canvas) {
    // The complete catalog already exceeds the viewport. Reserve its
    // scrollbar before the first layout to avoid drawing every icon twice.
    if a.page == 3
        && !a.installed
        && a.cat == 0
        && a.inputs[3].s.is_empty()
        && a.popup.is_none()
        && a.max == 0.
        && a.catalog.len().div_ceil(3) as f32 * 80. > c.h
    {
        a.max = 1.;
    }
    let mut recalc = false;
    for _ in 0..2 {
        background(c);
        let v = View::new(a, c);
        let extent = v.page();
        let cat = v.cat.get();
        let old = a.max;
        let old_scroll = a.scroll;
        let is_dialog = a.popup.is_some();
        let bar = (cat.right - cat.left - 6.) / 8.;
        let hits = v.hits.into_inner();
        let field = v.field.get();
        if !is_dialog {
            a.max = extent;
            a.scroll = a.scroll.min(extent)
        }
        if !recalc
            && !is_dialog
            && ((!matches!(a.page, 2 | 4) && (old > 0.) != (extent > 0.)) || old_scroll != a.scroll)
        {
            recalc = true;
            continue;
        }
        if cat.right > 0. && a.catbar.right - a.catbar.left != cat.right - cat.left {
            a.categories.target(bar * a.cat as f32, 0., false)
        }
        a.hits = hits;
        a.catbar = cat;
        a.field = field;
        scrollbar(a, c, extent);
        break;
    }
}
fn chrome(a: &mut App, c: &Canvas, page: Option<&Layer>) {
    let v = View::new(a, c);
    v.shell(page.map(|p| &p.rt));
    let max = v.popup();
    let hits = v.hits.into_inner();
    if a.popup.is_some() || a.context.is_some() {
        a.hits.clear()
    }
    if let Some(p) = &mut a.popup {
        p.limit = max
    }
    a.hits.extend(hits);
}
impl Render {
    // Keep at most two compatible surfaces across closely spaced changes.
    // Return them on idle, resize, DPI change or device replacement.
    pub fn trim(&mut self, now: f32) {
        if now - self.used > 1.1 {
            self.spare = Default::default();
        }
    }
    fn recycle(&mut self, old: Option<Layer>) {
        if let (Some(layer), Some(slot)) = (old, self.spare.iter_mut().find(|v| v.is_none())) {
            *slot = Some(layer);
        }
    }
    fn take_layer(&mut self, c: &Canvas, now: f32) -> Result<Layer> {
        self.used = now;
        if let Some(layer) = self.spare.iter_mut().find_map(|v| v.take()) {
            return Ok(layer);
        }
        Layer::new(c)
    }
    // Retained Direct2D target. Keep the dock, chrome and unchanged rows
    // intact while only the highlight or the checkmark is moving.
    fn repaint_controls(&self, a: &App, c: &Canvas) -> Result<bool> {
        if !self.timer
            || !matches!(a.page, 2 | 3)
            || self.nav != a.nav
            || self.data_version != a.data_version
            || self.extent != (c.w, c.h)
            || a.popup.is_some()
            || a.context.is_some()
            || a.power.moving(a.now)
            || a.store.review.elapsed(a.now) < 0.28
            || a.inputs[a.page].focus
            || a.store.cleaning
            || a.store.temp_busy
            || a.installing
            || a.installed
            || a.press != A::None
            || a.focus != A::None
            || a.now - a.change < 0.35
            || !self
                .settled
                .as_ref()
                .is_some_and(|s| s.page == a.page && s.scroll == a.scroll && s.max == a.max)
        {
            return Ok(false);
        }
        let check = a.page == 2
            && matches!(
                a.last_action,
                A::TempGroup(_) | A::ToggleTemp(_) | A::AllTemp | A::ClearTemp
            );
        if a.now - a.action_at < 0.34 && !check {
            return Ok(false);
        }
        let mut rects = Vec::with_capacity(4);
        let mut bounds = r(c.w, c.h, 0., 0.);
        bounds.right = 0.;
        bounds.bottom = 0.;
        for &(b, id) in &a.hits {
            let marker = check
                && a.now - a.action_at < 0.34
                && matches!(id, A::ToggleTemp(_) | A::TempGroup(_));
            if !marker && !a.responses.get(&id).is_some_and(|v| v.recent(a.now)) {
                continue;
            }
            match id {
                A::Select(i) if a.page == 3 => rects.push((i, b)),
                A::Settings(_)
                | A::Plan(_)
                | A::Plans
                | A::Temp
                | A::TempGroup(_)
                | A::TempDetail(_)
                | A::ToggleTemp(_)
                | A::AllTemp
                | A::ClearTemp
                | A::Undo
                    if a.page == 2 => {}
                _ => return Ok(false),
            }
            if b.top < 65. || b.bottom > c.h - 137. {
                return Ok(false);
            }
            bounds.left = bounds.left.min(b.left - 3.);
            bounds.top = bounds.top.min(b.top - 3.);
            bounds.right = bounds.right.max(b.right + 3.);
            bounds.bottom = bounds.bottom.max(b.bottom + 3.);
        }
        if bounds.right == 0. {
            return Ok(false);
        }
        unsafe { c.rt.BeginDraw() };
        let view = View::new(a, c);
        if a.page == 3 {
            for (i, b) in rects {
                c.clip(r(
                    b.left - 2.,
                    b.top - 2.,
                    b.right - b.left + 4.,
                    b.bottom - b.top + 4.,
                ));
                c.rect(r(0., 0., c.w, c.h), 0., INK);
                c.pop();
                view.app_tile(i, b);
            }
        } else {
            c.clip(bounds);
            // Bounds are entirely above the bottom glows.
            c.rect(r(0., 0., c.w, c.h), 0., INK);
            view.optimize();
            c.pop();
        }
        unsafe { c.rt.EndDraw(None, None)? }
        Ok(true)
    }
    pub fn frame(&mut self, a: &mut App, c: &Canvas) -> Result<()> {
        a.w = c.w;
        a.h = c.h;
        // While the opening cover is opaque the dashboard cannot be seen.
        if a.intro && a.now < 0.610 && a.popup.is_none() {
            unsafe { c.rt.BeginDraw() };
            // Split the first-time costs across the opaque part of the
            // splash. None of the hidden views participate in input.
            if a.page == 0 && a.max == 0. && a.now < 0.57 {
                match self.prepared {
                    0 if a.now >= 0.11 => {
                        background(c);
                        c.prepare_plate(a, None);
                        self.prepared = 1;
                    }
                    1 if a.now >= 0.21 => {
                        View::new(a, c).dock();
                        self.prepared = 2;
                    }
                    2 if a.now >= 0.31 => {
                        View::new(a, c).page();
                        self.prepared = 3;
                    }
                    _ => {}
                }
            }
            c.clear();
            a.hits.clear();
            View::new(a, c).launch_logo();
            return unsafe { c.rt.EndDraw(None, None) };
        }
        let phase = a.now - a.sampled;
        let running = a.dock.running as u8 | ((a.categories.running as u8) << 1);
        let refresh = self.tracks | running;
        self.tracks = running;
        if refresh == 0 && self.repaint_controls(a, c)? {
            #[cfg(feature = "checks")]
            {
                self.row_reuse += 1;
            }
            return Ok(());
        }
        let charts = a.page == 0
            && phase >= 0.
            && phase < 0.5
            && a.scroll == 0.
            && a.h >= 590.
            && a.max == 0.;
        if refresh != 0
            && self.timer
            && self.data_version==a.data_version
            && self.nav == a.nav
            && self.extent == (c.w, c.h)
            && self
                .settled
                .as_ref()
                .is_some_and(|s| s.page == a.page && s.scroll == a.scroll && s.max == a.max)
            && !a.intro
            && a.popup.is_none()
            && a.context.is_none()
            && a.press == A::None
            && !a.page_animating()
            && a.now - a.action_at > 0.4
            && a.now - a.up_at > 0.32
            && !a.inputs[a.page].focus
            && !a.installing
            && !a.store.cleaning
            && !a.store.busy
            && !a.store.temp_busy
            && !(a.page==2 && a.power.moving(a.now))
            // A worker can deliver the result while the pointer is over the dock.
            && (a.page!=2 || a.store.review.elapsed(a.now)>0.25)
            && !(a.page==3 && a.installed)
            && (a.page!=4 || a.dl.active.is_none()) && !(a.page==4 && a.dl.moving(a.now))
            && (a.page != 0
                || (a.now > 1.1
                    && a.now - a.change > 1.1
                    && self.sampled == a.sampled
                    && a.max == 0.))
            && (refresh & 2 == 0
                || (a.page == 3 && a.catbar.top >= 64. && a.catbar.bottom < c.h - 125.))
            && c.has_strips(refresh)
        {
            unsafe { c.rt.BeginDraw() };
            #[cfg(feature = "checks")]
            {
                self.reuse_count += 1;
            }
            let v = View::new(a, c);
            if charts {
                v.refresh_charts();
            }
            if refresh & 2 != 0 {
                c.restore_strip(1);
                v.segment_content(a.catbar, &CATS, a.cat, A::Cat);
            }
            if refresh & 1 != 0 {
                c.restore_strip(0);
                v.dock_content();
            }
            c.keep_strips(running);
            return unsafe { c.rt.EndDraw(None, None) };
        }
        c.keep_strips(running);

        if self.settled.is_some()
            && self.extent == (c.w, c.h)
            && a.page == 0
            && self.nav == a.nav
            && self.sampled == a.sampled
            && phase > 0.
            && phase < 0.48
            && a.now > 1.1
            && a.now - a.change > 1.1
            && a.now - a.hover_at > 0.24
            && a.now - a.up_at > 0.32
            && a.now - a.action_at > 0.4
            && a.press == A::None
            && refresh == 0
            && a.scroll == 0.
            && a.popup.is_none()
            && a.context.is_none()
            && a.h >= 590.
            && a.max == 0.
            && self.timer
        {
            unsafe {
                c.rt.BeginDraw();
                View::new(a, c).refresh_charts();
                return c.rt.EndDraw(None, None);
            }
        }
        self.data_version = a.data_version;
        self.sampled = a.sampled;
        if self.extent != (c.w, c.h) {
            self.frozen = None;
            self.settled = None;
            self.page = None;
            self.last = None;
            self.spare = Default::default();
            self.extent = (c.w, c.h)
        }
        let (in_fx, out_fx) = a.transition();
        if self.nav != a.nav {
            self.frozen = None;
            let prior = self.last.take();
            self.recycle(prior);
            self.last = self.page.take();
            if self.last.is_none() && out_fx.1 > 0. {
                if let Some(scene) = self.settled.take() {
                    let layer = self.take_layer(c, a.now)?;
                    self.last = Some(scene.outgoing(a, layer)?);
                }
            }
            self.nav = a.nav;
        }
        if out_fx.1 <= 0. {
            let old = self.last.take();
            self.recycle(old);
        }
        let stable = a.page != 0
            && a.glide.is_none()
            && a.context.is_none()
            && a.popup.is_none()
            && !a.page_animating()
            && !a.inputs[a.page].focus
            && !a.categories.running
            && (matches!(a.last_action, A::Nav(_) | A::None) || a.now - a.action_at > 0.3)
            && !a.store.busy
            && !a.store.temp_busy
            && !a.store.cleaning
            && !a.installing
            && (a.page != 4 || a.dl.active.is_none())
            && !(a.page == 4 && a.dl.moving(a.now))
            && (a.page != 2 || (!a.power.moving(a.now) && a.store.review.elapsed(a.now) > 0.26));
        // At the exact start of a fade the destination has zero opacity.
        // The outgoing layer fills this frame. Build the other one on the
        // next frame, when it actually contributes pixels.
        if in_fx.1 < 0.5 / 255. && out_fx.1 > 0.999 && a.popup.is_none() && a.context.is_none() {
            if let Some(previous) = &self.last {
                unsafe { c.rt.BeginDraw() };
                c.clear();
                previous.composite(c, out_fx)?;
                a.hits.clear();
                chrome(a, c, Some(previous));
                self.settled = None;
                return unsafe { c.rt.EndDraw(None, None) };
            }
        }
        if in_fx == (0., 1.) && self.last.is_none() && stable && self.timer {
            if let (Some(page), Some((v, len, scroll))) = (&self.page, self.frozen) {
                if v == a.data_version && a.scroll == scroll {
                    a.hits.truncate(len);
                    unsafe { c.rt.BeginDraw() };
                    page.composite(c, in_fx)?;
                    chrome(a, c, Some(page));
                    self.settled = Some(Scene::current(a));
                    self.frozen = None;
                    let saved = self.page.take();
                    self.recycle(saved);
                    return unsafe { c.rt.EndDraw(None, None) };
                }
            }
        }
        if in_fx == (0., 1.) && self.last.is_none() {
            let saved = self.page.take();
            self.recycle(saved);
            self.frozen = None;
            unsafe { c.rt.BeginDraw() };
            content(a, c);
            self.settled = Some(Scene::current(a));
            chrome(a, c, None);
            return unsafe { c.rt.EndDraw(None, None) };
        }
        self.settled = None;
        if self.page.is_none() {
            self.page = Some(self.take_layer(c, a.now)?)
        }
        let page = self.page.as_ref().unwrap();
        // The new page is translated and faded as a single image. Keep that
        // image only for this transition and rebuild it on input or async data.
        if let Some((_, len, _)) = self.frozen.filter(|(v, _, scroll)| {
            *scroll == a.scroll && self.timer && stable && *v == a.data_version
        }) {
            a.hits.truncate(len);
        } else {
            unsafe {
                page.rt.BeginDraw();
                content(a, &page.canvas);
                page.rt.EndDraw(None, None)?
            };
            self.frozen = stable.then_some((a.data_version, a.hits.len(), a.scroll));
        }
        unsafe { c.rt.BeginDraw() };
        c.clear();
        if let Some(last) = &self.last {
            last.composite(c, out_fx)?
        }
        page.composite(c, in_fx)?;
        chrome(a, c, Some(page));
        unsafe { c.rt.EndDraw(None, None) }
    }
}
#[cfg(feature = "checks")]
pub fn capture(a: &mut App, name: &str) -> Result<()> {
    unsafe {
        crate::draw::snapshot(
            crate::draw::factory()?,
            96.,
            a.w as i32,
            a.h as i32,
            |c| Render::default().frame(a, c),
            name,
        )
    }
}
