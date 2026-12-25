//! A steady ray. A hand held out trembles by a few tenths of a degree, about the size of a
//! sketch point seen at arm's length, and pulling a trigger nudges it further. So:
//! - the ray is smoothed as much as the hand is at rest and hardly at all while it sweeps (the
//!   One Euro filter: Casiez, Roussel and Vogel, 2012), so it neither shakes nor lags;
//! - a click is where the hand pointed when the finger began to pull the trigger ([`Steady`]);
//! - it stays there, a click and not a drag, until the ray has moved by [`DRAG_ANGLE`];
//! - a second click soon after, as near, is on the same spot: a double click;
//! - on its way to a button it crosses the board, and that is no pointing at all: what was
//!   pointed at is where it last stood still ([`Rest`]).

use std::collections::VecDeque;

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

/// The time (s) a ray's speed is told over: longer than a tremor's swing to and fro.
pub const SPEED_TIME: f32 = 0.1;
/// How many times slower one speed is than another to be told from it: a hand stood still where
/// it was so much slower than on the way it then went, and not so much faster than at its
/// stillest. (No speed alone tells: an unhurried hand crosses the board as slowly as another
/// one's tremor.)
pub const STILL: f32 = 4.0;
/// How long (s) a way to a button is at the very most.
pub const LONGEST_WAY: f32 = 10.0;

/// What a ray pointed at when it last stood still.
#[derive(Clone, Debug)]
pub struct Rest<T> {
    /// When, which way and at what, since the last click.
    lately: VecDeque<(f32, Vec3, T)>,
    clicked: Option<T>,
}

impl<T> Default for Rest<T> {
    fn default() -> Self {
        Rest {
            lately: VecDeque::new(),
            clicked: None,
        }
    }
}

impl<T: Clone> Rest<T> {
    /// The ray points along `d` at `at`, `now` (s).
    pub fn point(&mut self, now: f32, d: Vec3, at: T) {
        self.lately.push_back((now, d, at));
        while self
            .lately
            .front()
            .is_some_and(|(t, ..)| now - t > LONGEST_WAY)
        {
            self.lately.pop_front();
        }
    }

    /// The trigger was pulled there, which is pointing if anything is.
    pub fn clicked(&mut self, at: T) {
        self.lately.clear();
        self.clicked = Some(at);
    }

    /// Where it last stood still before the way it is on now; where it clicked if it has not
    /// stopped since.
    pub fn at(&self) -> Option<&T> {
        // How far it turned within [`SPEED_TIME`] up to each moment, and what it left then.
        let mut from = 0;
        let mut turned = Vec::with_capacity(self.lately.len());
        for (now, d, _) in &self.lately {
            while self
                .lately
                .get(from + 1)
                .is_some_and(|(t, ..)| now - t >= SPEED_TIME)
            {
                from += 1;
            }
            let (then, was, at) = &self.lately[from];
            if now - then >= SPEED_TIME {
                turned.push((was.angle_between(*d), at));
            }
        }
        let stillest = turned.iter().map(|(a, _)| *a).fold(f32::INFINITY, f32::min);
        // (What is left of a tremor is still, however much stiller it was once.)
        let still = (stillest * STILL).clamp(DRAG_ANGLE / STILL, DRAG_ANGLE);
        let mut peak = 0.0_f32;
        for (a, at) in turned.into_iter().rev() {
            if a <= still && a * STILL <= peak {
                return Some(at);
            }
            peak = peak.max(a);
        }
        self.clicked.as_ref()
    }

    pub fn forget(&mut self) {
        *self = Rest::default();
    }
}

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

    /// A ray that stands still, then sweeps off, was pointing where it stood, whether the way is
    /// quick or slow; straight off after a click, it was pointing where it clicked.
    #[test]
    fn a_sweep_is_no_pointing() {
        let dt = 1.0 / 72.0;
        let along = |deg: f32| Quat::from_rotation_y(deg.to_radians()) * Vec3::NEG_Z;
        for speed in [8.0, 30.0, 120.0] {
            let mut rest = Rest::default();
            let mut now = 0.0;
            let mut go = |rest: &mut Rest<f32>, deg: f32| {
                now += dt;
                rest.point(now, along(deg), deg);
            };
            let sweep = |go: &mut dyn FnMut(&mut Rest<f32>, f32), rest: &mut Rest<f32>, a: f32| {
                let mut deg = a;
                while deg < 45.0 {
                    deg += speed * dt;
                    go(rest, deg);
                }
            };
            rest.clicked(-5.0);
            sweep(&mut go, &mut rest, -5.0);
            assert_eq!(rest.at(), Some(&-5.0));
            rest.clicked(-5.0);
            for i in 0..20 {
                // (What the filter leaves of a tremor.)
                go(&mut rest, 10.0 + 0.03 * (i as f32 * 2.1).sin());
            }
            sweep(&mut go, &mut rest, 10.0);
            // (A quarter of its speed over the time that is told over is still standing.)
            let left = rest.at().unwrap() - 10.0;
            assert!(left.abs() <= 0.1, "{speed}°/s: {left}");
        }
        // Steadily over the board, slowly or not, then in one bound to the button.
        for speed in [5.0, 20.0] {
            let mut rest = Rest::default();
            let mut now = 0.0;
            rest.clicked(-5.0);
            for i in 0..120 {
                now += dt;
                let deg = 10.0 + speed * dt * (i as f32 - 40.0).max(0.0);
                rest.point(now, along(deg), deg);
            }
            for deg in [50.0, 70.0] {
                now += dt;
                rest.point(now, along(deg), deg);
            }
            assert!((rest.at().unwrap() - 10.0).abs() <= 0.2, "{speed}°/s");
        }
        // A second stop, less still than the first, is the one that counts.
        let mut rest = Rest::default();
        for i in 0..200 {
            let deg = match i {
                0..60 => 10.0,
                60..90 => 10.0 + (i - 60) as f32,
                90..150 => 40.0 + 0.05 * (i as f32 * 0.7).sin(),
                _ => 40.0 + (i - 150) as f32,
            };
            rest.point(i as f32 * dt, along(deg), deg);
        }
        assert!((rest.at().unwrap() - 40.0).abs() <= 0.3);
    }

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
