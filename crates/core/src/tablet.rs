//! Input policy. Distances are in device independent pixels.
use crate::config::TabletMode;
use crate::Rect;

pub fn active(mode: TabletMode, touch: bool, slate: bool) -> bool {
    match mode {
        TabletMode::Auto => touch && slate,
        TabletMode::On => true,
        TabletMode::Off => false,
    }
}
pub fn target(r: Rect, scale: f32) -> Rect {
    let size = 46. / scale;
    r.inset(-((size - r.w) * 0.5).max(0.), -((size - r.h) * 0.5).max(0.))
}
pub fn palm(w: f32, h: f32, pen: Option<(u32, f32)>) -> bool {
    w.max(h) >= 46. || w * h >= 900. || pen.is_some_and(|(ms, d)| ms <= 650 && d <= 210.)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reveal {
    Cancel,
    Bar,
    Switcher,
}
pub fn reveal(inward: f32) -> Reveal {
    if inward >= 128. {
        Reveal::Switcher
    } else if inward >= 26. {
        Reveal::Bar
    } else {
        Reveal::Cancel
    }
}
pub fn cycle(index: usize, count: usize, dx: f32) -> Option<usize> {
    if count < 2 || dx.abs() < 52. {
        return None;
    }
    Some((index + if dx < 0. { 1 } else { count - 1 }) % count)
}
pub fn scrub(start: f32, dx: f32) -> f32 {
    (start + dx / 220.).clamp(0., 1.)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Card {
    Cancel,
    Close,
    Snap(bool),
}
pub fn card(dx: f32, dy: f32, x: f32, width: f32) -> Card {
    if dy <= -110. && -dy > dx.abs() * 1.6 {
        Card::Close
    } else if dx.abs() >= 76. && dx.abs() > dy.abs() && (dx < 0. && x <= 36. || dx > 0. && x >= width - 36.) {
        Card::Snap(dx > 0.)
    } else {
        Card::Cancel
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mode_and_metrics() {
        for (mode, device, slate, on) in [
            (TabletMode::Auto, true, true, true),
            (TabletMode::Auto, true, false, false),
            (TabletMode::Auto, false, true, false),
            (TabletMode::On, false, false, true),
            (TabletMode::Off, true, true, false),
        ] {
            assert_eq!(active(mode, device, slate), on);
        }
        let r = crate::rect(0., 0., 20., 80.);
        for k in [0.85, 1., 1.5] {
            let b = target(r, k);
            assert!((b.w * k - 46.).abs() < 0.001);
            assert_eq!(b.h, r.h);
            assert_eq!(b.cx(), r.cx())
        }
    }
    #[test]
    fn palms() {
        assert!(palm(30., 32., None));
        assert!(palm(48., 8., None));
        assert!(palm(8., 8., Some((50, 140.))));
        assert!(!palm(8., 8., Some((670, 10.))));
        assert!(!palm(9., 10., Some((0, 220.))))
    }
    #[test]
    fn handle() {
        assert_eq!(reveal(-100.), Reveal::Cancel);
        assert_eq!(reveal(25.), Reveal::Cancel);
        assert_eq!(reveal(26.), Reveal::Bar);
        assert_eq!(reveal(128.), Reveal::Switcher)
    }
    #[test]
    fn switching() {
        assert_eq!(cycle(0, 0, -80.), None);
        assert_eq!(cycle(0, 4, 50.), None);
        assert_eq!(cycle(0, 4, 60.), Some(3));
        assert_eq!(cycle(3, 4, -60.), Some(0))
    }
    #[test]
    fn sliders() {
        assert_eq!(scrub(0.5, 110.), 1.);
        assert_eq!(scrub(0.5, -300.), 0.);
        assert_eq!(scrub(0.25, 55.), 0.5)
    }
    #[test]
    fn release_only_at_intentional_targets() {
        for (x, y, at, want) in [
            (0., -109., 10., Card::Cancel),
            (0., -120., 100., Card::Close),
            (0., 150., 50., Card::Cancel),
            (100., -110., 300., Card::Cancel),
            (100., 0., 990., Card::Snap(true)),
            (-90., 0., 10., Card::Snap(false)),
            (5., 0., 996., Card::Cancel),
        ] {
            assert_eq!(card(x, y, at, 1000.), want)
        }
    }
    #[test]
    fn persistence() {
        use crate::config::*;
        let c = Config::parse("[touch]\ntablet_mode='on'\npalm_rejection=false\n[look]\nmaterial='glass'");
        assert_eq!(c.look.material, Material::Glass);
        assert!(c.touch.compact_bar && !c.touch.palm_rejection && c.touch.direct_scrub_sliders && c.touch.tablet_utility_island);
        assert_eq!(c.touch.tablet_mode, TabletMode::On);
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()), c);
        let off = Config::parse("[touch]\ncompact_bar=false");
        assert!(!off.touch.compact_bar);
        assert_eq!(Config::parse(&toml::to_string(&off).unwrap()), off);
    }
}
