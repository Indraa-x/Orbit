use crate::host::wide;
use std::{cell::RefCell, collections::HashMap};
#[cfg(feature = "checks")]
use windows::Win32::Graphics::Gdi::*;
use windows::{
    core::*,
    Foundation::Numerics::Matrix3x2,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::*,
        },
    },
};
include!(concat!(env!("OUT_DIR"), "/icons.rs"));
pub const INK: u32 = 0x0c0c0e;
pub const TEXT: u32 = 0xf8f8fa;
pub const SOFT: u32 = 0xababb3;
pub const BLUE: u32 = 0x80beff;
pub const GREEN: u32 = 0x62e3ad;
pub const GOLD: u32 = 0xffc46d;
pub const LILAC: u32 = 0xbeadff;
pub const BG: u32 = 0x1b1b1e;
pub const DIM: u32 = 0x29292e;
pub const EDGE: u32 = 0x2d2d31;
pub type R = D2D_RECT_F;
pub type Pt = D2D_POINT_2F;
pub fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
pub fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}
pub fn inside(b: R, x: f32, y: f32) -> bool {
    x >= b.left && x <= b.right && y >= b.top && y <= b.bottom
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| {
        (((a >> s & 255) as f32 * (1. - t.clamp(0., 1.)) + (b >> s & 255) as f32 * t.clamp(0., 1.))
            .round() as u32)
            << s
    };
    f(16) | f(8) | f(0)
}
fn rgb(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (c >> 16 & 255) as f32 / 255.,
        g: (c >> 8 & 255) as f32 / 255.,
        b: (c & 255) as f32 / 255.,
        a,
    }
}
fn rounded(b: R, rad: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: b,
        radiusX: rad,
        radiusY: rad,
    }
}
// Layout coordinates stay in DIPs. Reuse DirectWrite shaping as a control
// moves or changes color. Bound retention for dynamic titles and file lists.
type LayoutKey = (String, u32, i32, i32, u32, u32);
type LayoutCache = std::rc::Rc<
    RefCell<(
        HashMap<LayoutKey, IDWriteTextLayout>,
        std::collections::VecDeque<LayoutKey>,
    )>,
>;
pub struct Canvas {
    pub(crate) atlas: crate::icons::Shared,
    pub(crate) layouts: LayoutCache,
    pub rt: ID2D1RenderTarget,
    pub fac: ID2D1Factory,
    dw: IDWriteFactory,
    brush: ID2D1SolidColorBrush,
    stroke: ID2D1StrokeStyle,
    badge: ID2D1Geometry,
    icon_mask: RefCell<Option<ID2D1Layer>>,
    fonts: RefCell<HashMap<(i32, i32), IDWriteTextFormat>>,
    pub strips: RefCell<crate::strips::Strips>,
    pub optics: RefCell<crate::glass::Glass>,
    pub(crate) bitmaps: std::rc::Rc<RefCell<HashMap<String, ID2D1Bitmap>>>,
    shapes: Vec<ID2D1PathGeometry>,
    pub w: f32,
    pub h: f32,
    pub dpi: f32,
}
impl Canvas {
    pub fn new(fac: ID2D1Factory, rt: ID2D1RenderTarget, w: f32, h: f32, dpi: f32) -> Result<Self> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let brush = rt.CreateSolidColorBrush(&rgb(TEXT, 1.), None)?;
            let stroke = fac.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.,
                    ..Default::default()
                },
                None,
            )?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            // Match the original ideal-layout grayscale coverage while
            // retaining DirectWrite's size-dependent glyph hinting.
            if let Ok(raw) = dw.cast::<IDWriteFactory2>().and_then(|f| {
                f.CreateCustomRenderingParams(
                    1.4,
                    0.,
                    0.2,
                    0.,
                    DWRITE_PIXEL_GEOMETRY_FLAT,
                    DWRITE_RENDERING_MODE_DEFAULT,
                    DWRITE_GRID_FIT_MODE_DEFAULT,
                )
            }) {
                if let Ok(aux) = raw.cast::<IDWriteRenderingParams>() {
                    rt.SetTextRenderingParams(&aux);
                }
            }
            rt.SetDpi(dpi, dpi);
            let mut shapes: Vec<_> = include_str!("../assets/symbols.txt")
                .lines()
                .map(|s| path(&fac, s))
                .collect::<Result<_>>()?;
            shapes.push(path(
                &fac,
                "M2 11Q2 6 7 6H18C22 6 23 11 27 11H47Q52 11 52 16V38Q52 43 47 43H7Q2 43 2 38Z",
            )?);
            shapes.push(path(
                &fac,
                "M2 21Q2 16 7 16H47Q52 16 52 21V39Q52 44 47 44H7Q2 44 2 39Z",
            )?);
            shapes.push(path(
                &fac,
                "M14 51L21 39Q22 37 25 37H55Q58 37 59 39L66 51V58Q66 64 60 64H20Q14 64 14 58Z",
            )?);
            shapes.push(path(&fac,"M14 50H27Q29 50 30 53Q31 57 35 57H45Q49 57 50 53Q51 50 53 50H66V59Q66 65 59 65H21Q14 65 14 59Z")?);
            let badge=path(&fac,"M20 0 C31.6 0 34.4 0 37.4 3.2 C40 6.1 40 9.4 40 20 C40 30.6 40 33.9 37.4 36.8 C34.4 40 31.6 40 20 40 C8.4 40 5.6 40 2.6 36.8 C0 33.9 0 30.6 0 20 C0 9.4 0 6.1 2.6 3.2 C5.6 0 8.4 0 20 0 Z")?.cast()?;
            Ok(Self {
                rt,
                fac,
                dw,
                brush,
                stroke,
                badge,
                icon_mask: Default::default(),
                fonts: RefCell::default(),
                layouts: Default::default(),
                atlas: Default::default(),
                strips: Default::default(),
                optics: RefCell::default(),
                bitmaps: Default::default(),
                shapes,
                w,
                h,
                dpi,
            })
        }
    }
    fn ink(&self, c: u32, a: f32) -> &ID2D1SolidColorBrush {
        unsafe {
            self.brush.SetColor(&rgb(c, a));
        }
        &self.brush
    }
    pub fn rect(&self, b: R, rad: f32, c: u32) {
        self.tint(b, rad, c, 1.)
    }
    pub fn tint(&self, b: R, rad: f32, c: u32, a: f32) {
        unsafe {
            self.rt
                .FillRoundedRectangle(&rounded(b, rad), self.ink(c, a))
        }
    }
    pub fn rim(&self, b: R, rad: f32, c: u32, a: f32, d: f32) {
        unsafe {
            self.rt
                .DrawRoundedRectangle(&rounded(b, rad), self.ink(c, a), d, None)
        }
    }
    pub fn edge(&self, b: R, rad: f32, stroke: f32, degrees: f32, stops: &[(f32, u32, f32)]) {
        let inset = stroke / 2.;
        let inner = R {
            left: b.left + inset,
            right: b.right - inset,
            top: b.top + inset,
            bottom: b.bottom - inset,
        };
        if let Ok(p) = self.gradient(b, degrees, stops) {
            unsafe {
                self.rt
                    .DrawRoundedRectangle(&rounded(inner, rad - inset), &p, stroke, None)
            }
        }
    }
    pub fn rule(&self, x: f32, y: f32, x2: f32, y2: f32, c: u32, d: f32) {
        unsafe {
            self.rt
                .DrawLine(pt(x, y), pt(x2, y2), self.ink(c, 1.), d, None)
        }
    }
    pub fn line(&self, x: f32, y: f32, x2: f32, y2: f32, c: u32, d: f32) {
        unsafe {
            self.rt
                .DrawLine(pt(x, y), pt(x2, y2), self.ink(c, 1.), d, &self.stroke)
        }
    }
    pub fn dot(&self, x: f32, y: f32, rad: f32, c: u32) {
        self.rect(r(x - rad, y - rad, rad * 2., rad * 2.), rad, c)
    }
    pub fn glow(&self, x: f32, y: f32, rx: f32, ry: f32, color: u32, strength: f32) {
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.,
                    color: rgb(color, strength),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.,
                    color: rgb(0xffffff, 0.),
                },
            ];
            if let Ok(s) =
                self.rt
                    .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            {
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: pt(x, y),
                    gradientOriginOffset: pt(0., 0.),
                    radiusX: rx,
                    radiusY: ry,
                };
                if let Ok(b) = self.rt.CreateRadialGradientBrush(&props, None, &s) {
                    self.rt
                        .FillRectangle(&r(x - rx, y - ry, 2. * rx, 2. * ry), &b)
                }
            }
        }
    }
    // Match the brush endpoints in relative bounding-box coordinates.
    fn gradient(
        &self,
        b: R,
        degrees: f32,
        keys: &[(f32, u32, f32)],
    ) -> Result<ID2D1LinearGradientBrush> {
        unsafe {
            let stops: Vec<_> = keys
                .iter()
                .map(|&(position, color, alpha)| D2D1_GRADIENT_STOP {
                    position,
                    color: rgb(color, alpha),
                })
                .collect();
            let stop = self.rt.CreateGradientStopCollection(
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let (s, c) = degrees.to_radians().sin_cos();
            let dx = c * (b.right - b.left).max(0.001);
            let dy = s * (b.bottom - b.top).max(0.001);
            self.rt.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: pt(b.left, b.top),
                    endPoint: pt(b.left + dx, b.top + dy),
                },
                None,
                &stop,
            )
        }
    }
    pub fn angled(&self, b: R, rad: f32, angle: f32, colors: &[(f32, u32, f32)]) {
        if let Ok(p) = self.gradient(b, angle, colors) {
            unsafe { self.rt.FillRoundedRectangle(&rounded(b, rad), &p) }
        }
    }
    pub fn gauge(&self, x: f32, y: f32, k: f32, f: f32) -> Result<()> {
        unsafe {
            let radius = 122. * k;
            let point = |t: f32| {
                let (s, c) = (125. + 290. * t).to_radians().sin_cos();
                pt(x + radius * c, y + radius * s)
            };
            for (progress, active) in [(1., false), (f, true)] {
                if progress <= 0.00001 {
                    continue;
                }
                let shape = self.fac.CreatePathGeometry()?;
                let writer = shape.Open()?;
                writer.BeginFigure(point(0.), D2D1_FIGURE_BEGIN_HOLLOW);
                writer.AddArc(&D2D1_ARC_SEGMENT {
                    point: point(progress),
                    size: D2D_SIZE_F {
                        width: radius,
                        height: radius,
                    },
                    rotationAngle: 0.,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: if progress > 180. / 290. {
                        D2D1_ARC_SIZE_LARGE
                    } else {
                        D2D1_ARC_SIZE_SMALL
                    },
                });
                writer.EndFigure(D2D1_FIGURE_END_OPEN);
                writer.Close()?;
                if active {
                    // A hollow arc has no fill bounds on the software device.
                    let start = point(0.);
                    let end = point(progress);
                    let bounds = R {
                        left: if progress >= 55. / 290. {
                            x - radius
                        } else {
                            end.x
                        },
                        top: if progress >= 145. / 290. {
                            y - radius
                        } else {
                            end.y
                        },
                        right: if progress >= 235. / 290. {
                            x + radius
                        } else {
                            start.x.max(end.x)
                        },
                        bottom: start.y,
                    };
                    let brush = self.gradient(
                        bounds,
                        -46.,
                        &[
                            (0., 0xffcf55, 1.),
                            (0.46, 0xff9664, 1.),
                            (0.79, 0xff6974, 1.),
                            (1., 0xff5b8b, 1.),
                        ],
                    )?;
                    self.rt.DrawGeometry(&shape, &brush, 16. * k, &self.stroke);
                } else {
                    self.rt
                        .DrawGeometry(&shape, self.ink(0x352831, 1.), 16. * k, &self.stroke);
                }
            }
            Ok(())
        }
    }
    pub fn series(&self, points: &[Pt], base: f32, color: u32) -> Result<()> {
        unsafe {
            if points.len() < 2 {
                return Ok(());
            }
            let geo = self.fac.CreatePathGeometry()?;
            let s = geo.Open()?;
            s.BeginFigure(pt(points[0].x, base), D2D1_FIGURE_BEGIN_FILLED);
            s.SetSegmentFlags(D2D1_PATH_SEGMENT_FORCE_UNSTROKED);
            s.AddLine(points[0]);
            s.SetSegmentFlags(D2D1_PATH_SEGMENT_FORCE_ROUND_LINE_JOIN);
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let dx = (b.x - a.x) * 0.45;
                s.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: pt(a.x + dx, a.y),
                    point2: pt(b.x - dx, b.y),
                    point3: b,
                });
            }
            s.SetSegmentFlags(D2D1_PATH_SEGMENT_FORCE_UNSTROKED);
            s.AddLine(pt(points.last().unwrap().x, base));
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            s.Close()?;
            let brush = self.gradient(
                geo.GetBounds(None)?,
                90.,
                &[(0., color, 98. / 255.), (1., color, 0.)],
            )?;
            self.rt.FillGeometry(&geo, &brush, None);
            self.rt.DrawGeometry(&geo, self.ink(color, 1.), 2.35, None);
            Ok(())
        }
    }
    pub fn grad(&self, b: R, rad: f32, a: u32, z: u32, vertical: bool) {
        self.fade(b, rad, (a, 1.), (z, 1.), vertical)
    }
    pub fn fade(&self, b: R, rad: f32, a: (u32, f32), z: (u32, f32), vertical: bool) {
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.,
                    color: rgb(a.0, a.1),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.,
                    color: rgb(z.0, z.1),
                },
            ];
            if let Ok(col) =
                self.rt
                    .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: pt(b.left, b.top),
                    endPoint: if vertical {
                        pt(b.left, b.bottom)
                    } else {
                        pt(b.right, b.top)
                    },
                };
                if let Ok(br) = self.rt.CreateLinearGradientBrush(&props, None, &col) {
                    self.rt.FillRoundedRectangle(&rounded(b, rad), &br)
                }
            }
        }
    }
    fn font(&self, size: f32, weight: i32) -> IDWriteTextFormat {
        self.fonts
            .borrow_mut()
            .entry(((size * 10.) as i32, weight))
            .or_insert_with(|| unsafe {
                let fam = if weight == 2 {
                    "Segoe Fluent Icons"
                } else {
                    "Segoe UI Variable Text"
                };
                let f = self
                    .dw
                    .CreateTextFormat(
                        PCWSTR(wide(fam).as_ptr()),
                        None,
                        if weight == 1 {
                            DWRITE_FONT_WEIGHT_SEMI_BOLD
                        } else {
                            DWRITE_FONT_WEIGHT_NORMAL
                        },
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        w!("pt-BR"),
                    )
                    .unwrap();
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                f
            })
            .clone()
    }
    fn layout(
        &self,
        s: &str,
        size: f32,
        weight: i32,
        align: i32,
        w: f32,
        h: f32,
    ) -> Option<IDWriteTextLayout> {
        if w <= 0. || h <= 0. {
            return None;
        }
        let key = (
            s.to_owned(),
            size.to_bits(),
            weight,
            align,
            w.to_bits(),
            h.to_bits(),
        );
        let mut cache = self.layouts.borrow_mut();
        if let Some(it) = cache.0.get(&key) {
            return Some(it.clone());
        }
        let f = self.font(size, weight);
        let layout = unsafe {
            let _ = f.SetTextAlignment(match align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            });
            self.dw
                .CreateTextLayout(&s.encode_utf16().collect::<Vec<_>>(), &f, w, h)
                .ok()?
        };
        if s.len() <= 180 {
            // Evict a single layout, never all the text in a busy frame.
            if cache.0.len() >= 320 {
                if let Some(first) = cache.1.pop_front() {
                    cache.0.remove(&first);
                }
            }
            cache.1.push_back(key.clone());
            cache.0.insert(key, layout.clone());
        }
        Some(layout)
    }
    pub fn measure(&self, s: &str, size: f32, bold: bool) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        if let Some(layout) = self.layout(s, size, bold as i32, 0, 100000., 64.) {
            unsafe {
                let _ = layout.GetMetrics(&mut m);
            }
        }
        m.widthIncludingTrailingWhitespace
    }
    pub fn text(&self, s: &str, b: R, size: f32, c: u32, weight: i32, align: i32) {
        if s.is_empty() || b.bottom < -50. || b.top > self.h + 50. {
            return;
        }
        if let Some(layout) =
            self.layout(s, size, weight, align, b.right - b.left, b.bottom - b.top)
        {
            unsafe {
                self.rt.DrawTextLayout(
                    D2D_POINT_2F {
                        x: b.left,
                        y: b.top,
                    },
                    &layout,
                    self.ink(c, 1.),
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
    }
    pub fn label(&self, s: &str, x: f32, y: f32, size: f32, c: u32, bold: bool) {
        self.text(
            s,
            r(x, y - size, self.w - x, size * 2.),
            size,
            c,
            bold as i32,
            0,
        )
    }
    pub fn center(&self, s: &str, b: R, size: f32, c: u32) {
        self.text(s, b, size, c, 1, 1)
    }
    pub fn right(&self, s: &str, x: f32, y: f32, size: f32, c: u32, bold: bool) {
        self.text(s, r(0., y - size, x, size * 2.), size, c, bold as i32, 2)
    }
    pub fn glyph(&self, id: u32, x: f32, y: f32, size: f32, c: u32) {
        self.text(
            &char::from_u32(id).unwrap().to_string(),
            r(x - size, y - size, size * 2., size * 2.),
            size,
            c,
            2,
            1,
        )
    }
    pub fn download_art(&self, x: f32, y: f32, k: f32) {
        unsafe {
            let mut old = Matrix3x2::default();
            self.rt.GetTransform(&mut old);
            self.rt.SetTransform(&Matrix3x2 {
                M11: k,
                M22: k,
                M31: x,
                M32: y,
                ..Default::default()
            });
            let b = r(1., 1., 78., 78.);
            self.angled(b, 23., 78., &[(0., 0x50c9ff, 1.), (1., 0x1653e9, 1.)]);
            self.rim_light(b, 23., 1.);
            let back = &self.shapes[self.shapes.len() - 2];
            self.rt
                .FillGeometry(back, self.ink(0x345ac3, 85. / 255.), None);
            self.line(40., 17., 40., 46., TEXT, 5.5);
            self.line(29., 35., 40., 46., TEXT, 5.5);
            self.line(40., 46., 51., 35., TEXT, 5.5);
            let tray = &self.shapes[self.shapes.len() - 1];
            if let Ok(fill) = self.gradient(
                r(14., 50., 52., 15.),
                90.,
                &[(0., 0xffffff, 232. / 255.), (1., 0xbdffff, 114. / 255.)],
            ) {
                self.rt.FillGeometry(tray, &fill, None);
            }
            self.rt
                .DrawGeometry(tray, self.ink(0xffffff, 187. / 255.), 0.9, &self.stroke);
            self.rt.SetTransform(&old);
        }
    }
    pub fn rim_light(&self, b: R, radius: f32, stroke: f32) {
        self.edge(
            b,
            radius,
            stroke,
            68.,
            &[
                (0., 0xffffff, 124. / 255.),
                (0.27, 0xffffff, 7. / 255.),
                (0.79, 0xffffff, 26. / 255.),
                (1., 0xffffff, 69. / 255.),
            ],
        );
    }
    pub fn folder_art(&self, x: f32, y: f32, k: f32, top: u32, bottom: u32, id: usize) {
        unsafe {
            let mut old = Matrix3x2::default();
            self.rt.GetTransform(&mut old);
            self.rt.SetTransform(&Matrix3x2 {
                M11: k * old.M11,
                M22: k * old.M22,
                M31: x * old.M11 + old.M31,
                M32: y * old.M22 + old.M32,
                ..Default::default()
            });
            let stops = [(0., top, 1.), (1., bottom, 1.)];
            if let Ok(p) = self.gradient(r(2., 6., 50., 37.), 90., &stops) {
                self.rt
                    .FillGeometry(&self.shapes[self.shapes.len() - 4], &p, None);
            }
            self.tint(r(6., 14., 42., 15.), 3., 0xffffff, 207. / 255.);
            let sheet = &self.shapes[self.shapes.len() - 3];
            let box_ = r(2., 16., 50., 28.);
            if let Ok(p) = self.gradient(box_, 90., &stops) {
                self.rt.FillGeometry(sheet, &p, None);
            }
            if let Ok(edge) = self.gradient(
                box_,
                90.,
                &[(0., 0xffffff, 189. / 255.), (1., 0xffffff, 17. / 255.)],
            ) {
                self.rt.DrawGeometry(sheet, &edge, 0.75, &self.stroke)
            }
            self.symbol(id, 27., 30., 18., TEXT, 2.1);
            self.rt.SetTransform(&old)
        }
    }
    pub fn symbol(&self, id: usize, x: f32, y: f32, sz: f32, c: u32, d: f32) {
        unsafe {
            let mut old = Matrix3x2::default();
            self.rt.GetTransform(&mut old);
            let k = sz / 24.;
            self.rt.SetTransform(&Matrix3x2 {
                M11: k * old.M11,
                M22: k * old.M22,
                M31: (x - sz / 2.) * old.M11 + old.M31,
                M32: (y - sz / 2.) * old.M22 + old.M32,
                ..Default::default()
            });
            self.rt
                .DrawGeometry(&self.shapes[id], self.ink(c, 1.), d, &self.stroke);
            self.rt.SetTransform(&old);
        }
    }
    // Use the exact eight cubic segments of the catalogue's 40 DIP outline.
    // A single small mask also clips full-bleed icons at fractional DPI.
    pub fn app_icon(&self, id: &str, x: f32, y: f32, side: f32, top: u32, bottom: u32) {
        if y + 42. < 0. || y > self.h + 2. {
            return;
        }
        unsafe {
            let mut old = Matrix3x2::default();
            self.rt.GetTransform(&mut old);
            self.rt.SetTransform(&Matrix3x2 {
                M31: x * old.M11 + old.M31,
                M32: y * old.M22 + old.M32,
                ..old
            });
            let bounds = r(0., 0., 40., 40.);
            let mut cache = self.icon_mask.borrow_mut();
            if cache.is_none() {
                *cache = self
                    .rt
                    .CreateLayer(Some(&D2D_SIZE_F {
                        width: 44.,
                        height: 44.,
                    }))
                    .ok();
            }
            if let Some(layer) = cache.as_ref() {
                let mut opt = D2D1_LAYER_PARAMETERS {
                    contentBounds: bounds,
                    geometricMask: std::mem::ManuallyDrop::new(Some(self.badge.clone())),
                    maskTransform: Matrix3x2 {
                        M11: 1.,
                        M22: 1.,
                        ..Default::default()
                    },
                    opacity: 1.,
                    ..Default::default()
                };
                self.rt.PushLayer(&opt, layer);
                std::mem::ManuallyDrop::drop(&mut opt.geometricMask);
            }
            if let Ok(p) = self.gradient(bounds, 85., &[(0., top, 1.), (1., bottom, 1.)]) {
                self.rt.FillGeometry(&self.badge, &p, None);
            }
            let inset = (40. - side) / 2.;
            self.icon(
                id,
                r((x + inset).round() - x, (y + inset).round() - y, side, side),
                1.,
            );
            if let Ok(edge) = self.gradient(
                bounds,
                84.,
                &[(0., 0xffffff, 88. / 255.), (1., 0xffffff, 22. / 255.)],
            ) {
                self.rt.DrawGeometry(&self.badge, &edge, 1.1, None);
            }
            if cache.is_some() {
                self.rt.PopLayer();
            }
            self.rt.SetTransform(&old);
        }
    }
    pub fn icon(&self, id: &str, b: R, a: f32) {
        self.ensure_bitmap(id, b, a, true);
    }
    pub fn preload(&self, id: &str, side: f32) {
        self.ensure_bitmap(id, r(0., 0., side, side), 0., false);
    }
    fn ensure_bitmap(&self, id: &str, b: R, a: f32, draw: bool) {
        unsafe {
            let mut cache = self.bitmaps.borrow_mut();
            let small = id.is_empty() && b.right - b.left <= 35.;
            // The launch texture is 1254 x 1254. Once the logo has arrived
            // at the title bar, retain only its independently sampled icon.
            if draw && small && cache.contains_key("") {
                cache.remove("");
            }
            let key = if small { "logo_34" } else { id };
            if !cache.contains_key(key) {
                let raw = source(id);
                let mut img = match image::load_from_memory(raw).or_else(|err| {
                    if !raw.starts_with(&[0, 0, 1, 0]) {
                        return Err(err);
                    }
                    let mut best = None;
                    for i in 0..raw[4] as usize {
                        let ent = &raw[6 + 16 * i..];
                        let n = u32::from_le_bytes(ent[8..12].try_into().unwrap()) as usize;
                        let p = u32::from_le_bytes(ent[12..16].try_into().unwrap()) as usize;
                        if raw[p] == 137 && best.is_none_or(|old: &[u8]| old.len() < n) {
                            best = Some(&raw[p..p + n])
                        }
                    }
                    image::load_from_memory(best.ok_or(err)?)
                }) {
                    Ok(i) => i.into_rgba8(),
                    Err(e) => {
                        eprintln!("{id} {e}");
                        return;
                    }
                };
                if small || !id.is_empty() {
                    let side = ((b.right - b.left) * self.dpi / 96.).round().max(1.) as u32;
                    img = image::imageops::thumbnail(&img, side, side);
                }
                let (w, h) = img.dimensions();
                for p in img.pixels_mut() {
                    p.0.swap(0, 2);
                    let a = p[3] as u32;
                    for k in 0..3 {
                        p[k] = ((p[k] as u32 * a + 127) / 255) as u8
                    }
                }
                let props = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                };
                let Ok(bmp) = self.rt.CreateBitmap(
                    D2D_SIZE_U {
                        width: w,
                        height: h,
                    },
                    Some(img.as_ptr().cast()),
                    4 * w,
                    &props,
                ) else {
                    return;
                };
                cache.insert(key.into(), bmp);
            }
            if !draw {
                return;
            }
            let bitmap = &cache[key];
            let sz = bitmap.GetSize();
            let scale = ((b.right - b.left) / sz.width).min((b.bottom - b.top) / sz.height);
            let w = sz.width * scale;
            let h = sz.height * scale;
            self.rt.DrawBitmap(
                bitmap,
                Some(&r(
                    (b.right + b.left - w) / 2.,
                    (b.bottom + b.top - h) / 2.,
                    w,
                    h,
                )),
                a,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            )
        }
    }
    pub fn transform(&self, x: f32, y: f32, k: f32) {
        unsafe {
            self.rt.SetTransform(&Matrix3x2 {
                M11: k,
                M22: k,
                M31: x,
                M32: y,
                ..Default::default()
            })
        }
    }
    pub fn clip(&self, b: R) {
        unsafe { self.rt.PushAxisAlignedClip(&b, D2D1_ANTIALIAS_MODE_ALIASED) }
    }
    pub fn pop(&self) {
        unsafe { self.rt.PopAxisAlignedClip() }
    }
    pub fn clear(&self) {
        unsafe { self.rt.Clear(Some(&rgb(INK, 1.))) }
    }
    #[cfg(feature = "checks")]
    pub fn count(&self) -> usize {
        self.bitmaps.borrow().len()
    }
}
// Decode the original path commands in their 24-unit symbol grid once at startup.
unsafe fn path(f: &ID2D1Factory, s: &str) -> Result<ID2D1PathGeometry> {
    let geom = f.CreatePathGeometry()?;
    let sink = geom.Open()?;
    let mut src = String::new();
    for ch in s.chars() {
        if ch.is_alphabetic() {
            src.push(' ');
            src.push(ch);
            src.push(' ')
        } else {
            src.push(ch)
        }
    }
    let mut it = src.split_whitespace();
    let mut pen = pt(0., 0.);
    let mut open = false;
    while let Some(cmd) = it.next() {
        let mut n = || it.next().unwrap().parse::<f32>().unwrap();
        match cmd {
            "M" => {
                if open {
                    sink.EndFigure(D2D1_FIGURE_END_OPEN)
                }
                pen = pt(n(), n());
                sink.BeginFigure(pen, D2D1_FIGURE_BEGIN_FILLED);
                open = true;
            }
            "C" => {
                let point1 = pt(n(), n());
                let point2 = pt(n(), n());
                pen = pt(n(), n());
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1,
                    point2,
                    point3: pen,
                });
            }
            "Z" => {
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                open = false;
            }
            "Q" => {
                let c = pt(n(), n());
                pen = pt(n(), n());
                sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                    point1: c,
                    point2: pen,
                })
            }
            "A" => {
                let size = D2D_SIZE_F {
                    width: n(),
                    height: n(),
                };
                let angle = n();
                let large = n();
                let sweep = n();
                pen = pt(n(), n());
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: pen,
                    size,
                    rotationAngle: angle,
                    sweepDirection: D2D1_SWEEP_DIRECTION(sweep as i32),
                    arcSize: D2D1_ARC_SIZE(large as i32),
                })
            }
            "H" => {
                pen.x = n();
                sink.AddLine(pen)
            }
            "V" => {
                pen.y = n();
                sink.AddLine(pen)
            }
            "L" => {
                pen = pt(n(), n());
                sink.AddLine(pen)
            }
            _ => unreachable!(),
        }
    }
    if open {
        sink.EndFigure(D2D1_FIGURE_END_OPEN)
    }
    sink.Close()?;
    Ok(geom)
}
pub fn factory() -> Result<ID2D1Factory> {
    unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
}
// Resize the existing GPU surface. The brush, factory, shaped glyphs,
// textures and lens maps stay in the same Direct2D resource domain.
pub fn resize(screen: &mut (ID2D1HwndRenderTarget, Canvas), w: u32, h: u32) -> Result<()> {
    let (target, c) = screen;
    unsafe {
        target.Resize(&D2D_SIZE_U {
            width: w,
            height: h,
        })?;
    }
    c.w = w as f32 * 96. / c.dpi;
    c.h = h as f32 * 96. / c.dpi;
    c.keep_strips(0);
    c.optics.get_mut().viewport_changed();
    Ok(())
}

pub fn screen(hwnd: HWND, w: u32, h: u32, dpi: f32) -> Result<(ID2D1HwndRenderTarget, Canvas)> {
    unsafe {
        let f = factory()?;
        let rt = f.CreateHwndRenderTarget(
            &D2D1_RENDER_TARGET_PROPERTIES {
                // Prefer hardware on every display. Direct2D can fall back
                // to its software rasterizer. The window already owns a frame clock.
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                ..Default::default()
            },
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                presentOptions: D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS
                    | D2D1_PRESENT_OPTIONS_IMMEDIATELY,
            },
        )?;
        let c = Canvas::new(
            f,
            rt.cast()?,
            w as f32 * 96. / dpi,
            h as f32 * 96. / dpi,
            dpi,
        )?;
        Ok((rt, c))
    }
}
#[cfg(feature = "checks")]
pub unsafe fn snapshot(
    f: ID2D1Factory,
    dpi: f32,
    w: i32,
    h: i32,
    paint: impl FnOnce(&Canvas) -> Result<()>,
    file: &str,
) -> Result<()> {
    let rt = f.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_IGNORE,
        },
        ..Default::default()
    })?;
    let dc = CreateCompatibleDC(None);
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
    let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    let old = SelectObject(dc, dib);
    rt.BindDC(
        dc,
        &RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        },
    )?;
    let canvas = Canvas::new(
        f,
        rt.cast()?,
        w as f32 * 96. / dpi,
        h as f32 * 96. / dpi,
        dpi,
    )?;
    paint(&canvas)?;
    let px = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255
    }
    image::save_buffer(file, px, w as u32, h as u32, image::ColorType::Rgba8).unwrap();
    SelectObject(dc, old);
    let _ = DeleteObject(dib);
    let _ = DeleteDC(dc);
    Ok(())
}
