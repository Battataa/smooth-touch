//! Windows as cards that stand behind each other: where each of them is and how it is turned. Measured in the width of a card.
//! The geometry comes from basarersek's edition of Smooth.

/// How many cards there are to each side of the chosen one.
pub const SIDE: usize = 4;
/// How far away the eye is.
pub const DISTANCE: f32 = 2.2;
const TURN: f32 = 48.0;
const FIRST: f32 = 0.9;
const STEP: f32 = 0.3;
const BACK: f32 = 0.8;
const DEEPER: f32 = 0.15;
const SHADE: (f32, f32) = (0.14, 0.1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub z: f32,
    pub turn: f32,
    pub shade: f32,
    pub alpha: f32,
}

/// The card that is so many places to the right of the chosen one.
pub fn pose(away: isize) -> Pose {
    let n = away.unsigned_abs().min(SIDE + 1);
    if n == 0 {
        return Pose { x: 0.0, z: 0.0, turn: 0.0, shade: 0.0, alpha: 1.0 };
    }
    let (side, more) = (away.signum() as f32, (n - 1) as f32);
    Pose { x: side * (FIRST + STEP * more), z: -(BACK + DEEPER * more), turn: -side * TURN, shade: SHADE.0 + SHADE.1 * more, alpha: (n <= SIDE) as u8 as f32 }
}

/// How far from the middle the outer edge of such a card is seen, and how large that edge looks.
pub fn edge(n: usize) -> (f32, f32) {
    let p = pose(n as isize);
    let (sin, cos) = p.turn.abs().to_radians().sin_cos();
    let near = DISTANCE / (DISTANCE - p.z - sin / 2.0);
    ((p.x + cos / 2.0) * near, near)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_sides_are_alike_and_every_card_shows_its_edge() {
        for n in 1..=SIDE as isize {
            let (l, r) = (pose(-n), pose(n));
            assert_eq!((l.x, l.z, l.turn, l.shade), (-r.x, r.z, -r.turn, r.shade));
            assert!(edge(n as usize).0 > edge(n as usize - 1).0, "{n} is not behind the one before");
        }
        assert_eq!((pose(SIDE as isize).alpha, pose(SIDE as isize + 1).alpha), (1.0, 0.0));
    }
}
