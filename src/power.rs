//! The picker owns only presentation. The worker reads live Windows plans,
//! checks the expected active plan and verifies activation before enabling Undo.
use crate::{
    model::{App, Event, A},
    os,
    system::{self, Guid},
};
pub type Plans = Vec<(Guid, String)>;
#[derive(Default)]
pub struct Picker {
    pub open: bool,
    pub pending: bool,
    pub applying: bool,
    from: f32,
    at: f32,
    duration: f32,
    last_frame: Option<f32>,
    pub revision: u64,
}
impl Picker {
    pub fn fraction(&self, now: f32, motion: bool) -> f32 {
        let target = self.open as u8 as f32;
        if !motion || self.duration <= 0. {
            return target;
        }
        let u = ((now - self.at) / self.duration).clamp(0., 1.);
        target + (self.from - target) * (1. - u).powi(3)
    }
    // Frame time is normally wall time. After a long scheduler stall do
    // not spend the entire reveal on a frame the user could never see.
    pub fn advance_frame(&mut self, now: f32, period: f32) {
        let Some(previous) = self.last_frame else {
            return;
        };
        let gap = (now - previous).max(0.);
        let limit = (period * 2.5).max(0.040);
        if gap > limit {
            let step = if previous == self.at {
                period
            } else {
                period * 2.
            };
            self.at += (gap - step.min(limit)).max(0.);
        }
        self.last_frame = (now - self.at < self.duration).then_some(now);
    }
    pub fn moving(&self, now: f32) -> bool {
        self.duration > 0. && now - self.at < self.duration
    }
    pub fn show(&mut self, open: bool, now: f32, motion: bool) {
        self.from = self.fraction(now, motion);
        self.at = now;
        self.duration = if !motion {
            0.
        } else {
            (if open { 0.265 } else { 0.215 }) * ((open as u8 as f32 - self.from).abs()).sqrt()
        };
        self.open = open;
        self.last_frame = (self.duration > 0.).then_some(now);
    }
}
pub struct Reply {
    list: Plans,
    result: Result<Option<Guid>, &'static str>,
}
fn collect(
    request: Option<(Guid, Guid)>,
    read: impl Fn() -> Plans,
    activate: impl Fn(&Guid) -> u32,
) -> Reply {
    let mut list = read();
    let result = if let Some((previous, wanted)) = request {
        if list.first().map(|p| p.0) != Some(previous) || !list.iter().any(|p| p.0 == wanted) {
            Err("Os planos mudaram no Windows. Revise a lista e escolha o plano novamente.")
        } else if activate(&wanted) != 0 {
            Err("O Windows não permitiu a alteração do plano de energia.")
        } else {
            list = read();
            if list.first().map(|p| p.0) == Some(wanted) {
                Ok(Some(previous))
            } else {
                Err("O Windows não confirmou a mudança do plano. Confira em Energia e bateria.")
            }
        }
    } else {
        Ok(None)
    };
    Reply { list, result }
}
impl App {
    pub fn request_plans(&mut self, request: Option<(Guid, Guid)>) {
        if self.power.pending || self.popup.is_some() {
            return;
        }
        self.power.pending = true;
        self.power.applying = request.is_some();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let reply = collect(request, os::plans, |id| system::activate(id));
            let _ = tx.send(Event::Power(reply));
        });
    }
    pub fn receive_plans(&mut self, reply: Reply) {
        self.power.pending = false;
        self.power.applying = false;
        self.power.revision = self.power.revision.wrapping_add(1);
        self.plans = reply.list;
        if !self.plans.iter().skip(1).any(|p| Some(p.0) == self.undo) {
            self.undo = None;
        }
        if self.plans.len() < 2 {
            self.power.show(false, self.now, false);
        }
        match reply.result {
            Err(msg) => {
                if self.popup.is_none() {
                    self.alert(msg)
                } else {
                    self.note(msg.into())
                }
            }
            Ok(Some(previous)) => {
                self.undo = Some(previous);
                self.power.show(false, self.now, self.anim());
                if let Some((_, name)) = self.plans.first() {
                    self.note(format!("Plano ativo · {name}"))
                }
            }
            _ => {}
        }
    }
    pub fn plan_choice(&mut self, a: A, confirmed: bool) {
        if self.power.pending {
            return;
        }
        let i = match a {
            A::Plan(i) => i,
            A::Undo => self
                .plans
                .iter()
                .position(|p| Some(p.0) == self.undo)
                .unwrap_or(0),
            _ => return,
        };
        if i == 0 {
            return;
        }
        if let Some((id, name)) = self.plans.get(i) {
            if confirmed {
                self.request_plans(Some((self.plans[0].0, *id)));
            } else {
                let message=format!("Ativar “{}” no lugar de “{}”?\n\nA mudança pode afetar o desempenho e o consumo de energia do PC.",crate::cleanup::shorten(name,46),crate::cleanup::shorten(&self.plans[0].1,46));
                self.ask_confirm(
                    "Mudar plano de energia?",
                    &message,
                    if a == A::Undo { "Desfazer" } else { "Ativar" },
                    a,
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stalled_first_frame_keeps_reveal_and_normal_timing() {
        let mut p = Picker::default();
        p.show(true, 1., true);
        let dt = 1. / 75.;
        p.advance_frame(1.258, dt);
        let f = p.fraction(1.258, true);
        assert!(f > 0. && f < 0.16);
        for i in 1..=20 {
            p.advance_frame(1.258 + i as f32 * dt, dt);
        }
        assert_eq!(p.fraction(1.55, true), 1.);
        p.show(false, 2., true);
        p.advance_frame(2.016, dt);
        p.advance_frame(2.25, dt);
        assert!(p.fraction(2.25, true) > 0.);
        p.show(true, 2.25, false);
        assert_eq!(p.fraction(2.25, false), 1.);
        for hz in [30., 60., 75., 120., 144., 240.] {
            let mut p = Picker::default();
            let mut reference = Picker::default();
            p.show(true, 1., true);
            reference.show(true, 1., true);
            for i in 0..100 {
                let t = 1. + i as f32 / hz;
                p.advance_frame(t, 1. / hz);
                assert_eq!(p.fraction(t, true), reference.fraction(t, true));
            }
            p.advance_frame(5., 1. / hz);
            assert_eq!(p.fraction(5., true), 1.);
        }
    }
    #[test]
    fn picker_reverses_without_jumps() {
        let mut p = Picker::default();
        p.show(true, 1., true);
        let v = p.fraction(1.057, true);
        assert!(v > 0. && v < 1.);
        p.show(false, 1.057, true);
        assert_eq!(v, p.fraction(1.057, true));
        assert_eq!(p.fraction(1.5, true), 0.);
        p.show(true, 2., false);
        assert_eq!(p.fraction(2., false), 1.);
        assert!(!p.moving(2.));
    }
    #[test]
    fn rejects_stale_choice_and_verifies_changes() {
        let old = Guid::default();
        let new = crate::system::test_scheme(1);
        let plans = || vec![(old, "A".into()), (new, "B".into())];
        assert!(collect(Some((new, old)), plans, |_| panic!())
            .result
            .is_err());
        assert!(collect(Some((old, new)), plans, |_| 5).result.is_err());
        assert!(collect(Some((old, new)), plans, |_| 0).result.is_err());
        let state = std::cell::Cell::new(false);
        let r = collect(
            Some((old, new)),
            || {
                let mut p = plans();
                if state.get() {
                    p.reverse()
                }
                p
            },
            |_| {
                state.set(true);
                0
            },
        );
        assert!(r.result == Ok(Some(old)) && r.list[0].0 == new);
    }
}
