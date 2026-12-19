//! Pixel-aligned, short lived copies of the bar backgrounds. Take the copy
//! before the moving lens, labels and icons. Never read the desktop.
use crate::draw::*;
use windows::{
    core::Result,
    Win32::Graphics::Direct2D::{Common::*, *},
};
struct Strip {
    rect: D2D_RECT_U,
    bitmap: ID2D1Bitmap,
}
#[derive(Default)]
pub struct Strips([Option<Strip>; 2]);
impl Canvas {
    pub fn remember(&self, index: usize, b: R) {
        let k = self.dpi / 96.;
        if b.top * k < 2.
            || b.left * k < 2.
            || b.bottom * k + 3. > self.h * k
            || b.right * k + 3. > self.w * k
        {
            self.strips.borrow_mut().0[index] = None;
            return;
        }
        let rect = D2D_RECT_U {
            left: (b.left * k).floor() as u32 - 2,
            top: (b.top * k).floor() as u32 - 2,
            right: (b.right * k).ceil() as u32 + 2,
            bottom: (b.bottom * k).ceil() as u32 + 2,
        };
        let mut strips = self.strips.borrow_mut();
        let slot = &mut strips.0[index];
        let capture = || -> Result<Strip> {
            unsafe {
                let bitmap = if let Some(old) = slot.as_ref().filter(|s| s.rect == rect) {
                    old.bitmap.clone()
                } else {
                    self.rt.CreateBitmap(
                        D2D_SIZE_U {
                            width: rect.right - rect.left,
                            height: rect.bottom - rect.top,
                        },
                        None,
                        0,
                        &D2D1_BITMAP_PROPERTIES {
                            pixelFormat: self.rt.GetPixelFormat(),
                            dpiX: self.dpi,
                            dpiY: self.dpi,
                        },
                    )?
                };
                bitmap.CopyFromRenderTarget(None, &self.rt, Some(&rect))?;
                Ok(Strip { rect, bitmap })
            }
        };
        *slot = capture().ok();
    }
    pub fn keep_strips(&self, mask: u8) {
        for (i, s) in self.strips.borrow_mut().0.iter_mut().enumerate() {
            if mask & (1 << i) == 0 {
                *s = None
            }
        }
    }
    pub fn has_strips(&self, mask: u8) -> bool {
        self.strips
            .borrow()
            .0
            .iter()
            .enumerate()
            .all(|(i, s)| mask & (1 << i) == 0 || s.is_some())
    }
    pub fn restore_strip(&self, i: usize) {
        let strips = self.strips.borrow();
        let Some(strip) = &strips.0[i] else { return };
        let k = 96. / self.dpi;
        let b = strip.rect;
        let dest = R {
            left: b.left as f32 * k,
            top: b.top as f32 * k,
            right: b.right as f32 * k,
            bottom: b.bottom as f32 * k,
        };
        unsafe {
            self.rt.DrawBitmap(
                &strip.bitmap,
                Some(&dest),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
            )
        }
    }
}
