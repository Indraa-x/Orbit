//! Two local samplers for the original Orbit lens. Text and icons are composed
//! after the optics, so a moving highlight never samples its own previous frame.
use crate::{draw::*, model::App};
use windows::{
    core::*,
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{Common::*, *},
            Dxgi::Common::*,
            Gdi::*,
        },
    },
};

const SW: usize = 244;
const SH: usize = 35;
type Pixel = [u8; 4];
type Rgb = [f32; 3];
fn format() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT {
        format: DXGI_FORMAT_B8G8R8A8_UNORM,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    }
}

#[derive(Default)]
struct Surface {
    data: Vec<Pixel>,
    width: usize,
    height: usize,
    gpu: Option<ID2D1Bitmap>,
}
impl Surface {
    fn size(&mut self, w: usize, h: usize) {
        if self.width != w || self.height != h {
            self.width = w;
            self.height = h;
            self.gpu = None;
        }
        self.data.resize(w * h, [0; 4]);
    }
    fn upload(&mut self, c: &Canvas) -> Result<()> {
        unsafe {
            let pitch = self.width as u32 * 4;
            let ptr = self.data.as_ptr().cast();
            if let Some(b) = &self.gpu {
                b.CopyFromMemory(None, ptr, pitch)?
            } else {
                self.gpu = Some(c.rt.CreateBitmap(
                    D2D_SIZE_U {
                        width: self.width as u32,
                        height: self.height as u32,
                    },
                    Some(ptr),
                    pitch,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: format(),
                        dpiX: 96.,
                        dpiY: 96.,
                    },
                )?)
            }
            Ok(())
        }
    }
    fn draw(&self, c: &Canvas, b: R, opacity: f32) {
        if let Some(tex) = &self.gpu {
            unsafe {
                c.rt.DrawBitmap(
                    tex,
                    Some(&b),
                    opacity,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                )
            }
        }
    }
}
#[derive(Default)]
pub struct Glass {
    plate: Surface,
    shadow: Option<ID2D1Bitmap>,
    lens: [Surface; 2],
    key: Option<[u64; 7]>,
    revision: u64,
    lens_key: [Option<(u64, u32, u32)>; 2],
    backdrop: Vec<Pixel>,
    scratch: Vec<Pixel>,
    previous_strip: Vec<Pixel>,
    last_opacity: Option<u32>,
    sampler: Option<Sampler>,
    plate_map: Vec<Optic>,
    lens_map: Vec<Optic>,
    step: u32,
    #[cfg(feature = "checks")]
    pub read_counts: [u32; 3],
}

// The position, caustic, edge coverage and weights depend on the geometry,
// not the current backdrop. Only the source color changes between frames.
struct Optic {
    x: f32,
    y: f32,
    light: Rgb,
    alpha: f32,
    weight: f32,
}
use std::arch::x86_64::*;
#[inline(always)]
unsafe fn rgb4(p: Pixel) -> __m128 {
    let v = _mm_cvtsi32_si128(i32::from_le_bytes(p));
    let z = _mm_setzero_si128();
    _mm_cvtepi32_ps(_mm_unpacklo_epi16(_mm_unpacklo_epi8(v, z), z))
}
#[inline(always)]
unsafe fn color(p: Rgb) -> __m128 {
    _mm_setr_ps(p[0], p[1], p[2], 0.)
}
#[inline(always)]
unsafe fn to_pixel(channels: __m128, alpha: f32) -> Pixel {
    let scaled = _mm_mul_ps(_mm_set1_ps(alpha), _mm_min_ps(_mm_set1_ps(255.), channels));
    let n = _mm_cvttps_epi32(_mm_add_ps(scaled, _mm_set1_ps(0.5)));
    let words = _mm_packs_epi32(n, n);
    let mut p = _mm_cvtsi128_si32(_mm_packus_epi16(words, words)).to_le_bytes();
    p[3] = (255. * alpha + 0.5) as u8;
    p
}
// SSE2 is part of the Windows x64 baseline. All memory accesses use
// checked Rust slices. The channel arithmetic follows the scalar renderer.
#[inline(always)]
unsafe fn bilinear(data: &[Pixel], width: usize, height: usize, x: f32, y: f32) -> __m128 {
    let x = x.clamp(0., (width - 1) as f32);
    let y = y.clamp(0., (height - 1) as f32);
    let i = x as usize;
    let j = y as usize;
    let u = x - i as f32;
    let v = y - j as f32;
    let ix = (i + 1).min(width - 1);
    let iy = (j + 1).min(height - 1);
    let pair = |base: usize| {
        _mm_add_ps(
            _mm_mul_ps(rgb4(data[base + i]), _mm_set1_ps(1. - u)),
            _mm_mul_ps(rgb4(data[base + ix]), _mm_set1_ps(u)),
        )
    };
    _mm_add_ps(
        _mm_mul_ps(pair(j * width), _mm_set1_ps(1. - v)),
        _mm_mul_ps(pair(iy * width), _mm_set1_ps(v)),
    )
}
// CPU equivalent of Lens.hlsl. Rounded capsule normals in units of its height.
fn bend(u: f32, v: f32, ratio: f32) -> (f32, f32, Rgb) {
    let dx = (u - 0.5) * ratio;
    let span = (ratio - 1.) * 0.5;
    let qx = dx - dx.clamp(-span, span);
    let qy = v - 0.5;
    let d = (4. * (qx * qx + qy * qy)).min(1.);
    let rim = d * d * d;
    let displacement = 0.035 + rim * 0.39;
    let glint = (-0.98 * qx - 1.5 * qy).clamp(0., 1.);
    let shine = 0.04 * rim + rim * rim * glint * 0.24;
    let light =
        [0.16, 0.135, 0.13].map(|k| 255. * ((k + 0.09 * (0.65 - v).max(0.)) * 0.65 + shine));
    (u - qx / ratio * displacement, v - qy * displacement, light)
}
fn coverage(x: f32, y: f32, w: f32, h: f32, scale: f32) -> f32 {
    let dx = ((x - w * 0.5).abs() - (w - h) * 0.5).max(0.);
    let dy = y - h * 0.5;
    ((h * 0.5 - (dx * dx + dy * dy).sqrt()) * scale + 0.5).clamp(0., 1.)
}
fn pixel(color: Rgb, alpha: f32) -> Pixel {
    let bgr = color.map(|k| (k.clamp(0., 255.) * alpha + 0.5) as u8);
    [bgr[0], bgr[1], bgr[2], (255. * alpha + 0.5) as u8]
}
// The strip is half resolution. Each separable pass covers nine design units.
fn blur(src: &[Pixel], dst: &mut [Pixel], vertical: bool) {
    // Four pixels at once, including the clamped edges. The 9 weights
    // total 256, so 128 + 255 * 256 fits in an unsigned 16-bit lane.
    const WEIGHTS: [i16; 9] = [1, 8, 28, 56, 70, 56, 28, 8, 1];
    debug_assert_eq!(SW % 4, 0);
    for j in 0..SH {
        let mut padded = [[0u8; 4]; SW + 8];
        if !vertical {
            let row = &src[j * SW..(j + 1) * SW];
            padded[..4].fill(row[0]);
            padded[4..SW + 4].copy_from_slice(row);
            padded[SW + 4..].fill(row[SW - 1]);
        }
        let rows: [&[Pixel]; 9] = std::array::from_fn(|k| {
            if vertical {
                let start = (j + k).saturating_sub(4).min(SH - 1) * SW;
                &src[start..start + SW]
            } else {
                &padded[k..k + SW]
            }
        });
        unsafe {
            let zero = _mm_setzero_si128();
            for (i, out) in dst[j * SW..(j + 1) * SW].chunks_exact_mut(4).enumerate() {
                let mut lo = _mm_set1_epi16(128);
                let mut hi = lo;
                for (line, &weight) in rows.iter().zip(&WEIGHTS) {
                    let v = _mm_loadu_si128(line[4 * i..4 * i + 4].as_ptr().cast());
                    let w = _mm_set1_epi16(weight);
                    lo = _mm_add_epi16(lo, _mm_mullo_epi16(_mm_unpacklo_epi8(v, zero), w));
                    hi = _mm_add_epi16(hi, _mm_mullo_epi16(_mm_unpackhi_epi8(v, zero), w));
                }
                let bgr = _mm_packus_epi16(_mm_srli_epi16::<8>(lo), _mm_srli_epi16::<8>(hi));
                let rgba = _mm_or_si128(bgr, _mm_set1_epi32(-16777216));
                _mm_storeu_si128(out.as_mut_ptr().cast(), rgba);
            }
        }
    }
}
#[test]
fn glass_blur_matches_every_channel() {
    let mut src: Vec<Pixel> = (0..SW * SH)
        .map(|i| ((i as u32).wrapping_mul(2654435761)).to_ne_bytes())
        .collect();
    src[0] = [255; 4];
    src[SW * SH - 1] = [0; 4];
    let mut expected = vec![[0; 4]; SW * SH];
    let mut actual = expected.clone();
    for vertical in [true, false] {
        blur_ref(&src, &mut expected, vertical);
        blur(&src, &mut actual, vertical);
        assert_eq!(actual, expected);
    }
}

#[cfg(test)]
fn blur_ref(src: &[Pixel], dst: &mut [Pixel], vertical: bool) {
    let weights = [1u32, 8, 28, 56, 70, 56, 28, 8, 1];
    for j in 0..SH {
        for i in 0..SW {
            let mut sum = [128u32; 3];
            for (k, weight) in weights.iter().enumerate() {
                let p = if vertical {
                    src[(j + k).saturating_sub(4).min(SH - 1) * SW + i]
                } else {
                    src[j * SW + (i + k).saturating_sub(4).min(SW - 1)]
                };
                for z in 0..3 {
                    sum[z] += p[z] as u32 * weight
                }
            }
            dst[j * SW + i] = [
                (sum[0] >> 8) as u8,
                (sum[1] >> 8) as u8,
                (sum[2] >> 8) as u8,
                255,
            ];
        }
    }
}

// Reuse one 244x35 readback and one small bitmap per window. Recreated
// along with the canvas after resize, DPI change, or loss of the device.
struct Sampler {
    target: ID2D1BitmapRenderTarget,
    interop: ID2D1GdiInteropRenderTarget,
    staging: Option<ID2D1Bitmap1>,
    snap: Option<ID2D1Bitmap>,
    dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    bits: *mut std::ffi::c_void,
}
impl Drop for Sampler {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.dib);
            let _ = DeleteDC(self.dc);
        }
    }
}
impl Sampler {
    unsafe fn read_bitmap(
        target: &ID2D1BitmapRenderTarget,
        staging: &ID2D1Bitmap1,
        pixels: &mut [Pixel],
    ) -> Result<()> {
        let image = target.GetBitmap()?;
        staging.CopyFromBitmap(None, &image, None)?;
        let buffer = staging.Map(D2D1_MAP_OPTIONS_READ)?;
        // A mapped Direct2D bitmap may pad each row. Copy the pixels
        // before Unmap and never retain any pointer to the mapped data.
        for (j, line) in pixels.chunks_exact_mut(SW).enumerate() {
            let row = buffer.bits.add(j * buffer.pitch as usize).cast::<Pixel>();
            line.copy_from_slice(std::slice::from_raw_parts(row, SW));
        }
        staging.Unmap()
    }

    unsafe fn new(c: &Canvas) -> Result<Self> {
        let (w, h) = (SW as i32, SH as i32);
        let target = c.rt.CreateCompatibleRenderTarget(
            Some(&D2D_SIZE_F {
                width: w as f32,
                height: h as f32,
            }),
            Some(&D2D_SIZE_U {
                width: w as u32,
                height: h as u32,
            }),
            Some(&format()),
            D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_GDI_COMPATIBLE,
        )?;
        let interop: ID2D1GdiInteropRenderTarget = target.cast()?;
        let dc = CreateCompatibleDC(None);
        if dc.0.is_null() {
            return Err(Error::from_win32());
        }
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: 40,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let dib = match CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(d) => d,
            Err(e) => {
                let _ = DeleteDC(dc);
                return Err(e);
            }
        };
        let old = SelectObject(dc, dib);
        if old.0.is_null() || old.0 as isize == -1 || bits.is_null() {
            let error = Error::from_win32();
            let _ = DeleteDC(dc);
            let _ = DeleteObject(dib);
            return Err(error);
        }

        Ok(Self {
            target,
            interop,
            // With a modern Direct2D context the same 244x35 surface can
            // be read directly, without the GDI flush or a second DC copy.
            staging: c
                .rt
                .cast::<ID2D1DeviceContext>()
                .and_then(|device| {
                    device.CreateBitmap(
                        D2D_SIZE_U {
                            width: SW as u32,
                            height: SH as u32,
                        },
                        None,
                        0,
                        &D2D1_BITMAP_PROPERTIES1 {
                            pixelFormat: format(),
                            dpiX: 96.,
                            dpiY: 96.,
                            bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ
                                | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                            ..Default::default()
                        },
                    )
                })
                .ok(),
            dc,
            dib,
            old,
            bits,
            snap: None,
        })
    }
}
impl Glass {
    // The dock now samples a different part of the new viewport. Its optics
    // are unchanged at the same DPI but the capture can gain one edge pixel.
    pub(crate) fn viewport_changed(&mut self) {
        self.key = None;
        if let Some(s) = &mut self.sampler {
            s.snap = None;
        }
    }
    // Only the app's own background behind the dock is sampled.
    unsafe fn read_strip(
        &mut self,
        c: &Canvas,
        source: Option<&ID2D1BitmapRenderTarget>,
        b: R,
        shift: f32,
    ) -> Result<()> {
        let (w, h) = (SW as i32, SH as i32);
        if self.sampler.is_none() {
            self.sampler = Some(Sampler::new(c)?);
        }
        let sampler = self.sampler.as_mut().unwrap();
        let (target, interop, dc, bits) =
            (&sampler.target, &sampler.interop, sampler.dc, sampler.bits);
        let (image, rect) = if let Some(source) = source {
            (source.GetBitmap()?, r(b.left - shift, b.top, 487., 69.))
        } else {
            // The settled page is painted directly. Snapshot the dock before
            // its shadow and the bottom fade, including fractional DIP edges.
            let scale = c.dpi / 96.;
            let region = D2D_RECT_U {
                left: (b.left * scale).floor() as u32,
                top: (b.top * scale).floor() as u32,
                right: (b.right * scale).ceil() as u32,
                bottom: (b.bottom * scale).ceil() as u32,
            };
            if sampler.snap.is_none() {
                sampler.snap = Some(c.rt.CreateBitmap(
                    D2D_SIZE_U {
                        width: region.right - region.left,
                        height: region.bottom - region.top,
                    },
                    None,
                    0,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: c.rt.GetPixelFormat(),
                        dpiX: c.dpi,
                        dpiY: c.dpi,
                    },
                )?);
            }
            let snap = sampler.snap.as_ref().unwrap().clone();
            snap.CopyFromRenderTarget(None, &c.rt, Some(&region))?;
            (
                snap,
                r(
                    b.left - region.left as f32 / scale,
                    b.top - region.top as f32 / scale,
                    487.,
                    69.,
                ),
            )
        };
        let draw = || {
            target.BeginDraw();
            target.DrawBitmap(
                &image,
                Some(&r(0., 0., w as f32, h as f32)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                Some(&rect),
            );
        };
        self.backdrop.resize(SW * SH, [0; 4]);
        draw();
        if let Some(staging) = sampler.staging.as_ref() {
            target.EndDraw(None, None)?;
            if Sampler::read_bitmap(target, staging, &mut self.backdrop).is_err() {
                // Drivers can reject mapping a legacy compatible target.
                // Fall back once for this device and keep the same image.
                sampler.staging = None;
                draw();
            } else {
                #[cfg(feature = "checks")]
                {
                    self.read_counts[2] += 1;
                }
            }
        }
        if sampler.staging.is_none() {
            let copied = (|| -> Result<()> {
                let from = interop.GetDC(D2D1_DC_INITIALIZE_MODE_COPY)?;
                let copy = BitBlt(dc, 0, 0, w, h, from, 0, 0, SRCCOPY);
                let _ = GdiFlush();
                interop.ReleaseDC(Some(&RECT::default()))?;
                copy?;
                self.backdrop
                    .copy_from_slice(std::slice::from_raw_parts(bits.cast::<Pixel>(), SW * SH));
                Ok(())
            })();
            let end = target.EndDraw(None, None);
            copied?;
            end?;
        }
        self.scratch.resize(SW * SH, [0; 4]);
        blur(&self.backdrop, &mut self.scratch, false);
        blur(&self.scratch, &mut self.backdrop, true);
        Ok(())
    }
    fn plate(
        &mut self,
        c: &Canvas,
        a: &App,
        source: Option<&ID2D1BitmapRenderTarget>,
        b: R,
    ) -> Result<()> {
        // A page that fits above the dock contributes just the stationary
        // two background lights. Capture these once, even during a tab change.
        let (x, opacity) = if a.max > 0. {
            a.transition().0
        } else {
            (0., 1.)
        };
        let moving = a.max > 0.
            && !a.opaque
            && ((a.page != 4 && a.now - a.action_at < 0.25)
                || a.now - a.change < 0.3
                || (a.page == 1 && a.store.busy)
                || (a.page == 2 && a.power.moving(a.now))
                || (a.page == 2
                    && a.scroll > 0.
                    && a.anim()
                    && a.store.review.elapsed(a.now) < 0.25)
                || (a.page == 4 && a.dl.rearranging(a.now)));
        let key = if a.opaque || a.max == 0. {
            // No page items under the dock, only the fixed background.
            [u64::MAX, a.opaque as u64, 0, 0, 0, 0, 0]
        } else {
            [
                a.nav,
                a.scroll.to_bits() as u64,
                a.max.to_bits() as u64,
                a.action_at.to_bits() as u64,
                a.opaque as u64,
                if moving { a.now.to_bits() as u64 } else { 0 },
                a.inputs[a.page].s.len() as u64
                    ^ (a.store.review.revision << 32)
                    ^ (a.power.revision << 48)
                    ^ (a.inventory.as_ref().map_or(0, |v| v.len()) as u64) << 16
                    ^ (a.dl.past.len() as u64) << 24
                    ^ (a.dl.pending.len() as u64) << 8
                    ^ ((a.dl.active.is_some() as u64) << 62)
                    ^ (a.dl.row_at.to_bits() as u64).rotate_left(19),
            ]
        };
        if self.key != Some(key) {
            let visible = if !a.opaque {
                let result = unsafe { self.read_strip(c, source, b, x) };
                #[cfg(feature = "checks")]
                {
                    self.read_counts[usize::from(result.is_err())] += 1;
                }
                #[cfg(feature = "checks")]
                if result.is_err() {
                    eprintln!("strip: {result:?}")
                }
                #[cfg(feature = "checks")]
                if std::env::args().any(|x| x == "--visual") {
                    std::fs::write("strip.log", format!("{result:?}")).unwrap();
                }
                if result.is_err() {
                    self.sampler = None;
                }
                result.is_ok()
            } else {
                false
            };
            #[cfg(feature = "checks")]
            crate::window::pace::mark(a, 3);
            if visible
                && self.plate.gpu.is_some()
                && self.last_opacity == Some(opacity.to_bits())
                && self.previous_strip == self.backdrop
            {
                self.key = Some(key);
                return Ok(());
            }
            if visible {
                self.previous_strip.clone_from(&self.backdrop);
            }
            self.last_opacity = visible.then_some(opacity.to_bits());
            let zoom = (c.dpi / 96.).clamp(1., 2.);
            let (w, h) = (
                (487. * zoom).round() as usize,
                (69. * zoom).round() as usize,
            );
            self.plate.size(w, h);
            if self.plate_map.len() != w * h {
                self.plate_map = Vec::with_capacity(w * h);
                for j in 0..h {
                    let v = (j as f32 + 0.5) / h as f32;
                    for i in 0..w {
                        let u = (i as f32 + 0.5) / w as f32;
                        let (sx, sy, light) =
                            bend((487. * u + 9.) / 505., (69. * v + 9.) / 87., 505. / 87.);
                        let sx = (sx * 505. - 9.) / 487.;
                        let sy = (sy * 87. - 9.) / 69.;
                        self.plate_map.push(Optic {
                            x: sx * SW as f32 - 0.5,
                            y: sy * SH as f32 - 0.5,
                            light,
                            weight: 1. - 0.9 * (30. + 69. * sy) / 115.,
                            alpha: coverage(u * 487., v * 69., 487., 69., zoom),
                        });
                    }
                }
            }
            unsafe {
                let ink = color([14., 12., 12.]);
                for (j, (out, line)) in self
                    .plate
                    .data
                    .chunks_exact_mut(w)
                    .zip(self.plate_map.chunks_exact(w))
                    .enumerate()
                {
                    let v = (j as f32 + 0.5) / h as f32;
                    let tint = (48. - 38. * v) / 255.;
                    let tone = color(std::array::from_fn(|k| {
                        ([118., 106., 102.][k] * (1. - v) + [57., 48., 48.][k] * v) * tint
                    }));
                    for (dst, p) in out.iter_mut().zip(line) {
                        let plate = if a.opaque {
                            color([44., 39., 38.])
                        } else {
                            let bg = if visible {
                                bilinear(&self.backdrop, SW, SH, p.x, p.y)
                            } else {
                                ink
                            };
                            let lit = _mm_add_ps(
                                ink,
                                _mm_mul_ps(_mm_sub_ps(bg, ink), _mm_set1_ps(opacity * p.weight)),
                            );
                            let glass =
                                _mm_add_ps(_mm_mul_ps(lit, _mm_set1_ps(0.56)), color(p.light));
                            if visible {
                                glass
                            } else {
                                _mm_add_ps(glass, _mm_set1_ps(5.8 - 3.2 * v))
                            }
                        };
                        *dst = to_pixel(
                            _mm_add_ps(_mm_mul_ps(plate, _mm_set1_ps(1. - tint)), tone),
                            p.alpha,
                        );
                    }
                }
            }
            self.plate.upload(c)?;
            self.key = Some(key);
            self.revision += 1;
        }
        Ok(())
    }
    fn lens(
        &mut self,
        c: &Canvas,
        b: R,
        alpha: f32,
        main: bool,
        step: f32,
        shift: f32,
    ) -> Result<()> {
        let key = (
            if main { self.revision } else { 0 },
            if main { shift.to_bits() } else { 0 },
            step.to_bits(),
        );
        let n = usize::from(main);
        // Only the primary lens needs a moving pixel buffer. The
        // secondary one is constant at a given width after upload.
        let lens = &mut self.lens[n];
        if self.lens_key[n] != Some(key) {
            let height = if main { 57. } else { 34. };
            let w = (step * 2.).round() as usize;
            let h = (height * 2.) as usize;
            lens.size(w, h);
            if main && self.plate.width != 0 {
                if self.lens_map.len() != w * h || self.step != step.to_bits() {
                    self.step = step.to_bits();
                    self.lens_map = Vec::with_capacity(w * h);
                    for j in 0..h {
                        for i in 0..w {
                            let u = (i as f32 + 0.5) / w as f32;
                            let v = (j as f32 + 0.5) / h as f32;
                            let (pu, pv, light) = bend(u, v, step / height);
                            let white = (51.
                                - 32.
                                    * ((u * step * step * 0.0697565
                                        + v * height * height * 0.997564)
                                        / (step * step * 0.004866 + height * height * 0.995134))
                                        .min(1.))
                                / 255.;
                            self.lens_map.push(Optic {
                                x: step * pu,
                                y: (6. + height * pv) / 69. * self.plate.height as f32 - 0.5,
                                light,
                                weight: white,
                                alpha: coverage(u * step, v * height, step, height, 2.),
                            });
                        }
                    }
                }
                for (dst, p) in lens.data.iter_mut().zip(&self.lens_map) {
                    unsafe {
                        let x = (6. + shift + p.x) / 487. * self.plate.width as f32 - 0.5;
                        let src = bilinear(
                            &self.plate.data,
                            self.plate.width,
                            self.plate.height,
                            x,
                            p.y,
                        );
                        let lit = _mm_add_ps(_mm_mul_ps(src, _mm_set1_ps(0.56)), color(p.light));
                        let mixed = _mm_add_ps(
                            _mm_mul_ps(lit, _mm_set1_ps(1. - p.weight)),
                            _mm_set1_ps(255. * p.weight),
                        );
                        *dst = to_pixel(_mm_sub_ps(mixed, _mm_set1_ps(0.7)), p.alpha);
                    }
                }
            } else {
                for j in 0..h {
                    for i in 0..w {
                        let u = (i as f32 + 0.5) / w as f32;
                        let v = (j as f32 + 0.5) / h as f32;
                        let (_, _, light) = bend(u, v, step / height);
                        let source = [35., 32., 32.];
                        let white = (51.
                            - 32.
                                * ((u * step * step * 0.0697565 + v * height * height * 0.997564)
                                    / (step * step * 0.004866 + height * height * 0.995134))
                                    .min(1.))
                            / 255.;
                        let col = std::array::from_fn(|k| {
                            ((source[k] * 0.56 + light[k]) * (1. - white) + 255. * white) - 0.7
                        });
                        lens.data[j * w + i] =
                            pixel(col, coverage(u * step, v * height, step, height, 2.));
                    }
                }
            }
            lens.upload(c)?;
            if !main {
                lens.data = Vec::new();
            }
            self.lens_key[n] = Some(key)
        }
        lens.draw(c, b, alpha);
        Ok(())
    }
}

impl Canvas {
    pub fn prepare_plate(&self, a: &App, layer: Option<&ID2D1BitmapRenderTarget>) {
        let b = r(self.w / 2. - 243.5, self.h - 85., 487., 69.);
        let mut glass = self.optics.borrow_mut();
        if glass.plate(self, a, layer, b).is_err() {
            glass.plate.gpu = None;
            glass.key = None;
        }
    }
    // A half-size alpha mask replaces a stack of rounded rectangles.
    // The original has a 22 DIP blur and a 7 DIP downward offset.
    pub fn shadow(&self, b: R) {
        let mut g = self.optics.borrow_mut();
        let offset = 7. * std::f32::consts::FRAC_1_SQRT_2;
        let outer = r(b.left - 22. + offset, b.top - 22. + offset, 531., 113.);
        if g.shadow.is_none() {
            let mut shadow = Surface::default();
            let (w, h) = (266, 57);
            shadow.size(w, h);
            for j in 0..h {
                let y = ((j as f32 + 0.5) / h as f32 - 0.5) * 113.;
                for i in 0..w {
                    let x = ((i as f32 + 0.5) / w as f32 - 0.5) * 531.;
                    let d = (x.abs() - 209.).max(0.).hypot(y) - 34.5;
                    let z = (0.5 - d / 26.5).clamp(0., 1.);
                    let t = z * z * (3. - 2. * z);
                    shadow.data[j * w + i] = [0, 0, 0, (158. * t + 0.5) as u8];
                }
            }
            let _ = shadow.upload(self);
            g.shadow = shadow.gpu;
        }
        if let Some(blur) = g.shadow.as_ref() {
            unsafe {
                self.rt.DrawBitmap(
                    blur,
                    Some(&outer),
                    1.,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }
    }
    pub fn plate(&self, b: R) {
        let glass = self.optics.borrow();
        if glass.plate.gpu.is_some() {
            glass.plate.draw(self, b, 1.);
        } else {
            self.grad(b, 34.5, 0x34363c, 0x1e2026, true)
        }
    }
    pub fn lens(&self, b: R, alpha: f32, main: bool, step: f32, shift: f32) {
        if self
            .optics
            .borrow_mut()
            .lens(self, b, alpha, main, step, shift)
            .is_err()
        {
            self.tint(b, (b.bottom - b.top) / 2., 0x494a51, alpha)
        }
    }
}
