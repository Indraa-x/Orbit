//! Mask each icon once at its actual catalogue subpixel position.
//! Use original vector masks when pressed or when a different layout
//! needs a different stationary position. The atlas is device-local.
use crate::{
    draw::*,
    model::{App, Program, A},
};
use std::cell::RefCell;
use std::rc::Rc;
use windows::{
    core::*,
    Win32::Graphics::Direct2D::{Common::*, *},
};
pub type Shared = Rc<RefCell<Option<Atlas>>>;
pub struct Atlas {
    rt: ID2D1BitmapRenderTarget,
    bitmap: ID2D1Bitmap,
    tile: f32,
    work: Canvas,
    origin: [Option<(f32, f32)>; 128],
}
impl Atlas {
    unsafe fn new(c: &Canvas) -> Result<Self> {
        let cell = (48. * c.dpi / 96.).ceil() as u32;
        let tile = cell as f32 * 96. / c.dpi;
        let size = D2D_SIZE_F {
            width: tile * 16.,
            height: tile * 8.,
        };
        let rt = c.rt.CreateCompatibleRenderTarget(
            Some(&size),
            Some(&D2D_SIZE_U {
                width: cell * 16,
                height: cell * 8,
            }),
            None,
            D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE,
        )?;
        let mut work = Canvas::new(c.fac.clone(), rt.cast()?, size.width, size.height, c.dpi)?;
        work.bitmaps = c.bitmaps.clone();
        work.layouts = c.layouts.clone();
        rt.BeginDraw();
        rt.Clear(Some(&D2D1_COLOR_F::default()));
        rt.EndDraw(None, None)?;
        let bitmap = rt.GetBitmap()?;
        Ok(Self {
            rt,
            bitmap,
            tile,
            work,
            origin: [None; 128],
        })
    }
    fn position(&self, i: usize) -> (f32, f32) {
        (self.tile * (i % 16) as f32, self.tile * (i / 16) as f32)
    }
}
impl Canvas {
    pub fn bake_icons(&self, entries: &[Program], start: usize, end: usize) -> Result<()> {
        let (left, w) = crate::ui::View::bounds(self.w, true);
        let (cols, stride) = crate::ui::View::columns(w);
        self.bake_at(entries, start, end, |i| {
            (
                left + (i % cols) as f32 * stride + 15.,
                69.6 + 182. + (i / cols) as f32 * 80. + 15.,
            )
        })
    }
    pub(crate) fn bake_at(
        &self,
        entries: &[Program],
        start: usize,
        end: usize,
        origin: impl Fn(usize) -> (f32, f32),
    ) -> Result<()> {
        let end = end.min(entries.len()).min(128);
        if start >= end {
            return Ok(());
        }
        self.paint_tiles(entries, (start..end).map(|i| (i, origin(i))))
    }
    // A wheel reversal can end at a fractional scroll position. Prepare
    // a few visible cells at that final phase between presentations.
    pub fn align_visible(&self, a: &App, budget: usize) -> Result<()> {
        // Project both the wheel and the category rise to the resting row.
        let delta =
            a.glide.map_or(0., |g| a.scroll - g.destination()) - crate::ui::View::catalog_shift(a);
        let mut batch = [(0, (0., 0.)); 4];
        let mut n = 0;
        {
            let cache = self.atlas.borrow();
            let Some(atlas) = cache.as_ref() else {
                return Ok(());
            };
            for &(b, action) in &a.hits {
                let A::Select(i) = action else { continue };
                let Some(previous) = atlas.origin.get(i) else {
                    continue;
                };
                let (x, y) = (b.left + 15., b.top + 15. + delta);
                if y + 42. < 0. || y > self.h + 2. {
                    continue;
                }
                if let Some((dx, dy)) = previous {
                    let fits = |v: f32| (v - v.round()).abs() < 0.0006;
                    if fits((x - dx) * 0.25) && fits((y - dy) * 0.25) {
                        continue;
                    }
                }
                batch[n] = (i, (x, y));
                n += 1;
                if n >= budget.min(batch.len()) {
                    break;
                }
            }
        }
        if n == 0 {
            return Ok(());
        }
        self.paint_tiles(&a.catalog, batch.into_iter().take(n))
    }
    fn paint_tiles(
        &self,
        entries: &[Program],
        positions: impl Iterator<Item = (usize, (f32, f32))>,
    ) -> Result<()> {
        let mut cache = self.atlas.borrow_mut();
        unsafe {
            if cache.is_none() {
                *cache = Some(Atlas::new(self)?);
            }
            let atlas = cache.as_mut().unwrap();
            atlas.rt.BeginDraw();
            for (i, (gx, gy)) in positions {
                let p = &entries[i];
                let (x, y) = atlas.position(i);
                if atlas.origin[i].is_some() {
                    atlas.work.clip(r(x, y, atlas.tile, atlas.tile));
                    atlas.rt.Clear(Some(&D2D1_COLOR_F::default()));
                    atlas.work.pop();
                }
                // Four DIPs make an integral number of pixels at each
                // standard scale, and leave a transparent gutter for filtering.
                let offset = |v: f32| (v - 2.).rem_euclid(4.) + 2.;
                let (dx, dy) = (offset(gx), offset(gy));
                atlas
                    .work
                    .app_icon(p.id, x + dx, y + dy, p.side, p.top, p.bottom);
                atlas.origin[i] = Some((dx, dy));
            }
            if let Err(e) = atlas.rt.EndDraw(None, None) {
                *cache = None;
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn grid_icon(&self, p: &Program, index: usize, x: f32, y: f32, travelling: bool) {
        if y + 42. < 0. || y > self.h + 2. {
            return;
        }
        if let Some(cache) = self.atlas.borrow().as_ref() {
            if let Some(&(dx, dy)) = cache.origin.get(index).and_then(Option::as_ref) {
                let (u, v) = cache.position(index);
                let scale = self.dpi / 96.;
                let aligned = |v: f32| {
                    (v - v.round()).abs() < 0.0006
                        && (v * scale - (v * scale).round()).abs() < 0.0006
                };
                let (left, top) = (x - dx, y - dy);
                if travelling || (aligned(left) && aligned(top)) {
                    // Fractional translation is continuous during the glide.
                    // Round away floating point noise at the resting position.
                    let snap = |v: f32| if aligned(v) { v.round() } else { v };
                    let dst = r(snap(left), snap(top), cache.tile, cache.tile);
                    unsafe {
                        self.rt.DrawBitmap(
                            &cache.bitmap,
                            Some(&dst),
                            1.,
                            D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                            Some(&r(u, v, cache.tile, cache.tile)),
                        )
                    }
                    return;
                }
            }
        }
        self.app_icon(p.id, x, y, p.side, p.top, p.bottom);
    }
}
