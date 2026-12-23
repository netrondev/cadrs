//! A steady ray. A hand held out trembles by a few tenths of a degree, about the size of a
//! sketch point seen at arm's length, and pulling a trigger nudges it further. So:
//! - the ray is smoothed as much as the hand is at rest and hardly at all while it sweeps (the
//!   One Euro filter: Casiez, Roussel and Vogel, 2012), so it neither shakes nor lags;
//! - a click is where the hand pointed when the finger began to pull the trigger ([`Steady`]);
//! - it stays there, a click and not a drag, until the ray has moved by [`DRAG_ANGLE`];
//! - a second click soon after, as near, is on the same spot: a double click.

use bevy::prelude::*;

use super::input::Aim;

/// The filter's cutoff (Hz) for a hand at rest: well under a tremor's 8 to 12 Hz.
pub const REST_CUTOFF: f32 = 1.2;
/// How much the cutoff rises with the ray's speed (Hz per rad/s): a hand crossing the board in
/// a second (1 rad/s) is followed within a frame or two.
pub const CUTOFF_PER_SPEED: f32 = 40.0;
/// The cutoff (Hz) the speed itself is smoothed at, so that a tremor, back and forth, hardly
/// counts as moving.
pub const SPEED_CUTOFF: f32 = 1.0;
/// How far out (m) the board and panels are: a hand moving sideways turns what it points at
/// by its travel over this.
pub const POINTING_REACH: f32 = 0.6;
/// How far (radians) pulling the trigger may nudge the ray and still be the same aim: 1.5°.
pub const NUDGE_ANGLE: f32 = 0.026;
/// How far (radians) the ray moves, the trigger held, before a click is a drag: 0.6°.
pub const DRAG_ANGLE: f32 = 0.0105;

/// A hand's smoothed ray, and what it pointed at when the trigger began to be pulled.
#[derive(Component, Clone, Debug, Default)]
pub struct Steady {
    /// The smoothed ray (origin, unit direction), the last raw one, and the raw ray's speeds.
    now: Option<Filter>,
    pub pulled: Option<(Aim, Vec3)>,
}

#[derive(Clone, Copy, Debug)]
struct Filter {
    ray: (Vec3, Vec3),
    raw: (Vec3, Vec3),
    speed: (Vec3, Vec3),
}

/// The share of the way a first-order low-pass at `cutoff` Hz goes in `dt` seconds.
fn share(cutoff: f32, dt: f32) -> f32 {
    let r = std::f32::consts::TAU * cutoff * dt;
    r / (r + 1.0)
}

impl Steady {
    /// The smoothed ray after the raw one (`o`, unit `d`) `dt` seconds after the last.
    pub fn follow(&mut self, o: Vec3, d: Vec3, dt: f32) -> (Vec3, Vec3) {
        let next = match self.now {
            Some(f) if dt > 0.0 => {
                let k = share(SPEED_CUTOFF, dt);
                let speed = (
                    f.speed.0.lerp((o - f.raw.0) / dt, k),
                    f.speed.1.lerp((d - f.raw.1) / dt, k),
                );
                let turning = speed.1.length() + speed.0.length() / POINTING_REACH;
                let a = share(REST_CUTOFF + CUTOFF_PER_SPEED * turning, dt);
                Filter {
                    ray: (
                        f.ray.0.lerp(o, a),
                        f.ray.1.lerp(d, a).try_normalize().unwrap_or(d),
                    ),
                    raw: (o, d),
                    speed,
                }
            }
            Some(f) => f,
            None => Filter {
                ray: (o, d),
                raw: (o, d),
                speed: (Vec3::ZERO, Vec3::ZERO),
            },
        };
        self.now = Some(next);
        next.ray
    }

    /// The smoothed ray.
    pub fn ray(&self) -> Option<(Vec3, Vec3)> {
        self.now.map(|f| f.ray)
    }

    /// The hand is not tracked: the next ray starts afresh.
    pub fn lost(&mut self) {
        *self = Steady::default();
    }

    /// What a click is on: what the hand pointed at as the trigger began to be pulled, if the
    /// pull only nudged it since; else what it points at now.
    pub fn click(&self, now: Aim) -> Aim {
        match (self.pulled, self.ray()) {
            (Some((aim, d)), Some((_, e))) if d.angle_between(e) < NUDGE_ANGLE => aim,
            _ => now,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 72.0;

    fn tilted(angle: f32) -> Vec3 {
        Quat::from_rotation_y(angle) * Vec3::NEG_Z
    }

    /// A hand at rest with a 10 Hz tremor of 0.3°: the ray keeps under a third of it.
    #[test]
    fn a_tremor_is_taken_out() {
        let mut s = Steady::default();
        let amplitude = 0.3f32.to_radians();
        let mut most = 0.0f32;
        for i in 0..300 {
            let t = i as f32 * FRAME;
            let raw = tilted(amplitude * (std::f32::consts::TAU * 10.0 * t).sin());
            let (_, d) = s.follow(Vec3::ZERO, raw, FRAME);
            if i > 150 {
                most = most.max(d.angle_between(Vec3::NEG_Z));
            }
        }
        assert!(most < amplitude / 3.0, "{} of {amplitude}", most);
    }

    /// Swung 20° in a fifth of a second and stopped, the ray is there a tenth of a second
    /// later, to within a sketch point's reach (0.3°); and it settles exactly.
    #[test]
    fn a_swing_is_followed() {
        let mut s = Steady::default();
        let end = 20f32.to_radians();
        let swing = (0.2 / FRAME) as usize;
        for i in 0..=swing {
            s.follow(Vec3::ZERO, tilted(end * i as f32 / swing as f32), FRAME);
        }
        let mut d = Vec3::ZERO;
        for _ in 0..(0.1 / FRAME) as usize {
            d = s.follow(Vec3::ZERO, tilted(end), FRAME).1;
        }
        assert!(d.angle_between(tilted(end)) < 0.3f32.to_radians());
        for _ in 0..200 {
            d = s.follow(Vec3::ZERO, tilted(end), FRAME).1;
        }
        assert!(d.distance(tilted(end)) < 1e-5);
    }

    /// The trigger's pull nudges the ray by a degree: the click is where it pointed before.
    /// Swept on by ten, it is where it points now.
    #[test]
    fn a_click_is_where_the_pull_began() {
        let panel = Entity::from_raw_u32(1).unwrap();
        let at = |x: f32| Aim::Panel {
            panel,
            pixel: Vec2::new(x, 0.0),
            at: Vec3::ZERO,
        };
        let mut s = Steady::default();
        s.follow(Vec3::ZERO, tilted(0.0), FRAME);
        s.pulled = Some((at(10.0), tilted(0.0)));
        for _ in 0..200 {
            s.follow(Vec3::ZERO, tilted(1f32.to_radians()), FRAME);
        }
        assert_eq!(s.click(at(20.0)), at(10.0));
        for _ in 0..200 {
            s.follow(Vec3::ZERO, tilted(10f32.to_radians()), FRAME);
        }
        assert_eq!(s.click(at(90.0)), at(90.0));
    }
}
