//! Contact coordinates are DIPs. Velocities are DIPs per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    Pending,
    Horizontal,
    Vertical,
}

pub struct Gesture {
    pub axis: Axis,
    pub dy: f32,
    pub speed: f32,
    ms: u32,
    moved: u32,
}

impl Gesture {
    pub fn new(ms: u32) -> Self {
        Self { axis: Axis::Pending, dy: 0., speed: 0., ms, moved: ms }
    }
    /// Displacement from contact, returning incremental vertical travel.
    pub fn sample(&mut self, x: f32, y: f32, ms: u32) -> f32 {
        let dt = ms.wrapping_sub(self.ms);
        let step = y - self.dy;
        self.speed = match dt {
            0 => self.speed,
            _ if step == 0. && ms.wrapping_sub(self.moved) > 65 => 0.,
            1..=35 if step == 0. => self.speed,
            1..=90 => 0.35 * self.speed + 0.65 * (step * 1000. / dt as f32).clamp(-4500., 4500.),
            _ => 0.,
        };
        if step != 0. {
            self.moved = ms;
        }
        self.ms = ms;
        self.dy = y;
        if self.axis == Axis::Pending && x.hypot(y) > 10. {
            self.axis = if x.abs() > y.abs() { Axis::Horizontal } else { Axis::Vertical };
        }
        step
    }
    pub fn dismiss(&self, direction: f32) -> bool {
        let distance = self.dy * direction;
        self.axis == Axis::Vertical && (distance >= 80. || distance >= 22. && self.speed * direction >= 750.)
    }
}

/// Integrate exactly so irregular timer intervals don't change the throw.
pub fn coast(speed: &mut f32, seconds: f32) -> f32 {
    let before = *speed;
    *speed *= (-5.5 * seconds).exp();
    (before - *speed) / 5.5
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slop_and_lock() {
        let mut g = Gesture::new(0);
        g.sample(6., 8., 12);
        assert_eq!(g.axis, Axis::Pending);
        g.sample(11., 8., 20);
        g.sample(0., 90., 40);
        assert_eq!(g.axis, Axis::Horizontal);
        assert!(!g.dismiss(1.));
    }
    #[test]
    fn pull_flick_and_pause() {
        let mut g = Gesture::new(u32::MAX - 9);
        g.sample(0., -19., 0);
        assert!(!g.dismiss(-1.));
        g.sample(0., -38., 10);
        assert!(g.dismiss(-1.));
        assert!(!g.dismiss(1.));
        g.sample(0., -38., 200);
        assert_eq!(g.speed, 0.);
        assert!(!g.dismiss(-1.));
        g.sample(0., -80., 600);
        assert!(g.dismiss(-1.));
    }
    #[test]
    fn release_preserves_a_recent_flick() {
        let mut g = Gesture::new(0);
        g.sample(0., 32., 16);
        g.sample(0., 32., 24);
        assert!(g.dismiss(1.));
        for ms in (32..=150).step_by(8) {
            g.sample(0., 32., ms);
        }
        assert!(!g.dismiss(1.));
    }
    #[test]
    fn momentum() {
        let mut a = 1000.;
        let mut b = a;
        let d = coast(&mut a, 0.1);
        assert!(a > 0. && a < 1000.);
        assert!((d - coast(&mut b, 0.05) - coast(&mut b, 0.05)).abs() < 0.001);
        coast(&mut a, 2.);
        assert!(a < 1.);
    }
}
