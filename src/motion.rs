//! Closed-form damped oscillators. Both glass tracks share the same step.
#[derive(Default, Copy, Clone)]
#[repr(C)]
pub struct Spring {
    pub value: f64,
    pub speed: f64,
}

impl Spring {
    fn step(&mut self, target: f64, h: f64, frequency: f64, damping: f64) {
        let delta = self.value - target;
        let a = frequency * damping;
        let b = frequency * (1. - damping * damping).sqrt();
        let decay = (-a * h).exp();
        let cos = (b * h).cos();
        let sin = (b * h).sin() / b;
        self.value = target + decay * (delta * cos + (self.speed + a * delta) * sin);
        self.speed =
            decay * (self.speed * cos - (a * self.speed + frequency * frequency * delta) * sin);
    }
    fn near(&self, target: f64, tol: f64) -> bool {
        (self.value - target).abs() < tol && self.speed.abs() < 24. * tol
    }
}
pub extern "system" fn advance(
    travel: &mut Spring,
    lift: &mut Spring,
    stretch: &mut Spring,
    target: f64,
    rise: f64,
    dt: f64,
    holding: i32,
) -> i32 {
    let steps = ((dt * 180.).ceil() as i32).max(1);
    let h = dt / steps as f64;
    for _ in 0..steps {
        travel.step(target, h, if holding != 0 { 35. } else { 25. }, 0.79);
        lift.step(rise, h, 27., 0.68);
        stretch.step(0.228 * (travel.speed.abs() / 790.).tanh(), h, 39., 0.55);
    }
    (travel.near(target, 0.08) && lift.near(rise, 0.002) && stretch.near(0., 0.0009)) as i32
}
#[test]
fn reversal_retains_velocity() {
    let [mut x, mut l, mut s] = [Spring::default(); 3];
    advance(&mut x, &mut l, &mut s, 380., 1., 0.04, 0);
    let before = x.value;
    advance(&mut x, &mut l, &mut s, 0., 0., 0.001, 0);
    assert!(x.value > before);
    assert_eq!(advance(&mut x, &mut l, &mut s, 0., 0., 1., 0), 1);
}
