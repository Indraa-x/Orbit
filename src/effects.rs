//! Interactive controls use independent clocks. Retarget from the interpolated
//! value instead of starting over when the user changes direction.
use crate::model::{App, A};
fn progress(t: f32, d: f32) -> f32 {
    if d <= 0. {
        1.
    } else {
        (t / d).clamp(0., 1.)
    }
}
fn cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}
fn quad(t: f32) -> f32 {
    1. - (1. - t).powi(2)
}
fn back(t: f32) -> f32 {
    let q = 1. - t;
    1. - (q * q * q - 1.12 * q * (q * std::f32::consts::PI).sin())
}
fn mix(x: f32, y: f32, p: f32) -> f32 {
    x + (y - x) * p
}
#[derive(Default, Clone, Copy)]
pub struct Response {
    pub hover: f32,
    pub ink: f32,
    pub scale: f32,
    pub y: f32,
    pub arrow: f32,
}
#[derive(Clone, Copy, Default)]
pub struct Feedback {
    from: Response,
    at: f32,
    pressed: bool,
    hover: bool,
    changed: f32,
    scale: f32,
    y: f32,
}
impl Feedback {
    pub fn recent(&self, now: f32) -> bool {
        now - self.at < 0.27 || now - self.changed < 0.27
    }
    fn at(&self, now: f32, animate: bool) -> Response {
        let on = self.hover as u8 as f32;
        let down = self.pressed as u8 as f32;
        let ms = if self.pressed {
            0.060
        } else if self.hover {
            0.115
        } else {
            0.155
        };
        let td = progress(now - self.at, if animate { ms } else { 0. });
        let key = if !animate {
            1.
        } else if self.pressed {
            cubic(progress(now - self.changed, 0.095))
        } else {
            back(progress(now - self.changed, 0.245))
        };
        Response {
            hover: mix(self.from.hover, on, quad(td)),
            ink: mix(self.from.ink, down, quad(td)),
            scale: mix(self.scale, down, key),
            y: mix(self.y, down * 1.35, key),
            arrow: if animate {
                mix(
                    self.from.arrow,
                    if self.pressed { 3.5 } else { 2. * on },
                    cubic(td),
                )
            } else {
                0.
            },
        }
    }
    fn retarget(&mut self, now: f32, hover: bool, pressed: bool) {
        if self.pressed == pressed && self.hover == hover {
            return;
        }
        self.from = self.at(now, true);
        self.at = now;
        self.hover = hover;
        if self.pressed != pressed {
            self.changed = now;
            self.scale = self.from.scale;
            self.y = self.from.y;
            if !pressed && self.y < 0.65 {
                self.y = 0.65;
                self.scale = 0.5;
            }
            self.pressed = pressed
        }
    }
}
#[derive(Default, Clone, Copy)]
pub struct Slide {
    pub from: f32,
    pub to: usize,
    pub at: f32,
    pub inited: bool,
}
impl Slide {
    fn pos(&self, value: usize, now: f32, animate: bool) -> f32 {
        if !self.inited || value != self.to || !animate {
            return value as f32;
        }
        mix(
            self.from,
            value as f32,
            cubic(progress(now - self.at, 0.265)),
        )
    }
}
pub fn rail(a: A) -> Option<usize> {
    match a {
        A::Installed(_) => Some(0),
        A::Mode(_) => Some(1),
        A::Kind(_) => Some(2),
        A::Format(_) => Some(3),
        A::Drive(_) => Some(4),
        _ => None,
    }
}
impl App {
    pub fn page_animating(&self) -> bool {
        self.responses.iter().any(|(id, v)| {
            !matches!(id, A::Nav(_) | A::Cat(_))
                && (self.now - v.at < 0.18 || self.now - v.changed < 0.26)
        })
    }
    pub fn feedback(&mut self, id: A) {
        if id == A::None || matches!(id, A::Cat(_) | A::Field) {
            return;
        }
        let hover = self.hover == id;
        let pressed = hover && self.press == id;
        self.responses
            .retain(|_, v| v.hover || self.now - v.at < 0.26);
        self.responses
            .entry(id)
            .or_default()
            .retarget(self.now, hover, pressed)
    }
    pub fn response(&self, id: A) -> Response {
        self.responses
            .get(&id)
            .map(|v| v.at(self.now, self.anim()))
            .unwrap_or_default()
    }
    pub fn retarget(&mut self, id: A, old: usize, new: usize) {
        if old == new {
            return;
        }
        let Some(i) = rail(id) else { return };
        self.slides[i] = Slide {
            at: self.now,
            from: self.slides[i].pos(old, self.now, self.anim()),
            to: new,
            inited: true,
        };
    }
    pub fn slide(&self, id: A, index: usize) -> f32 {
        rail(id)
            .map(|i| self.slides[i].pos(index, self.now, self.anim()))
            .unwrap_or(index as f32)
    }
    pub fn advance_lenses(&mut self) {
        let dt = self.now - self.last_lens;
        self.last_lens = self.now;
        if dt > 0. {
            self.dock.step(dt, self.drag.is_some());
            self.categories.step(dt, false)
        }
    }
    pub fn fade_lens(&mut self) -> bool {
        let visible = self.page < 5 || self.in_dock() || self.drag.is_some();
        let target = visible as u8 as f32;
        if self.bar_to != target {
            self.bar_from = self.bar_alpha;
            self.bar_to = target;
            self.bar_start = self.now;
            self.bar_duration = if self.drag.is_some() {
                0.075
            } else if self.page >= 5 && visible {
                0.125
            } else {
                0.14
            };
        }
        let changed = self.bar_alpha != target;
        if changed {
            let p = progress(self.now - self.bar_start, self.bar_duration);
            self.bar_alpha = if !self.anim() || p == 1. {
                target
            } else {
                mix(self.bar_from, target, cubic(p))
            };
        }
        changed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quick_press_and_release() {
        let mut f = Feedback::default();
        f.retarget(1., true, true);
        f.retarget(1.01, true, false);
        assert!((f.at(1.01, true).y - 0.65).abs() <= f32::EPSILON);
        assert!(f.at(1.15, true).y < 0.);
        assert_eq!(f.at(1.26, true).scale, 0.);
        assert_eq!(f.at(1.02, false).scale, 0.);
    }
    #[test]
    fn retarget_midway() {
        let a = Slide {
            from: 0.,
            to: 4,
            at: 1.,
            inited: true,
        };
        let p = a.pos(4, 1.088, true);
        assert!(p > 0. && p < 4.);
        let b = Slide {
            from: p,
            to: 1,
            at: 1.088,
            inited: true,
        };
        assert_eq!(b.pos(1, 1.088, true), p);
        assert_eq!(b.pos(1, 1.36, true), 1.);
    }
}

// Wheel notches travel briefly. High-resolution touchpad input already
// supplies intermediate samples and is left at its original resolution.
#[derive(Clone, Copy)]
pub struct Glide {
    from: f32,
    to: f32,
    at: f32,
}
impl Glide {
    pub fn new(current: f32, old: Option<Self>, amount: f32, max: f32, now: f32) -> Self {
        // The wheel can interrupt a glide several times between two
        // paint deadlines. Do not throw away the elapsed part of it.
        let current = old.map_or(current, |g| g.frame(now, max).0);
        let base = old
            .filter(|g| (g.to - current) * amount > 0.)
            .map_or(current, |g| g.to);
        Self {
            from: current,
            to: (base + amount).clamp(0., max),
            at: now,
        }
    }
    pub fn destination(self) -> f32 {
        self.to
    }
    pub fn frame(self, now: f32, limit: f32) -> (f32, bool) {
        let p = progress(now - self.at, 0.164);
        let x = mix(self.from, self.to, cubic(p)).clamp(0., limit);
        if p >= 1. || (x - self.to).abs() < 0.15 {
            (self.to.clamp(0., limit), false)
        } else {
            (x, true)
        }
    }
}
#[test]
fn wheel_follows_input_and_reverses() {
    let first = Glide::new(0., None, 96., 300., 1.);
    let (part, on) = first.frame(1.06, 300.);
    assert!(on && part > 0. && part < 96.);
    let second = Glide::new(part, Some(first), 96., 300., 1.06);
    assert_eq!(second.frame(2., 300.), (192., false));
    let reverse = Glide::new(part, Some(second), -96., 300., 1.06);
    assert!(reverse.frame(1.07, 300.).0 < part);
    assert_eq!(reverse.frame(2., 300.), (0., false));
}

#[test]
fn wheel_burst_progresses_between_paints() {
    let mut g = Glide::new(0., None, 48., 1000., 0.);
    for i in 1..8 {
        let now = i as f32 * 0.003;
        let position = g.frame(now, 1000.).0;
        g = Glide::new(0., Some(g), 48., 1000., now);
        assert_eq!(position, g.frame(now, 1000.).0);
        assert!(position > 0.);
    }
    assert_eq!(g.frame(1., 1000.), (384., false));
}
