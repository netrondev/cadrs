//! The stage: how the headset's tracked space (metres, Y up, as OpenXR gives it) sits in the
//! model's world (millimetres, Z up). The model is never moved or scaled: the tracking root is.
//!
//! A stage point `q` (m) is at `world = anchor + R · (s · q)` in the world, with `R` a turn
//! about the world's Z (`yaw`) after the turn that stands OpenXR's Y up on the world's Z, and
//! `s` the millimetres one stage metre covers: [`LIFE_SIZE`] at life size, more on a table top
//! (the model looks smaller).

use bevy::math::{Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

/// Millimetres in a metre: the stage's scale at life size.
pub const LIFE_SIZE: f32 = 1000.0;

/// The stage in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// Where the stage's origin (the floor's centre) is in the world (mm).
    pub anchor: Vec3,
    /// Its turn about the world's Z (radians).
    pub yaw: f32,
    /// Millimetres per stage metre.
    pub scale: f32,
}

impl Default for Stage {
    fn default() -> Self {
        Stage {
            anchor: Vec3::ZERO,
            yaw: 0.0,
            scale: LIFE_SIZE,
        }
    }
}

/// OpenXR's Y up stood on the world's Z: Y goes to Z, Z (backwards) to −Y.
pub fn y_up_to_z_up() -> Quat {
    Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)
}

impl Stage {
    /// The stage's turn in the world.
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_z(self.yaw) * y_up_to_z_up()
    }

    /// The tracking root's transform: the stage's frame in the world.
    pub fn root(&self) -> Transform {
        Transform {
            translation: self.anchor,
            rotation: self.rotation(),
            scale: Vec3::splat(self.scale),
        }
    }

    /// A stage point (m) in the world (mm).
    pub fn to_world(&self, q: Vec3) -> Vec3 {
        self.anchor + self.rotation() * (self.scale * q)
    }

    /// A world point (mm) on the stage (m).
    pub fn to_stage(&self, w: Vec3) -> Vec3 {
        self.rotation().inverse() * (w - self.anchor) / self.scale
    }

    /// A stage direction in the world (unit stays unit).
    pub fn dir_to_world(&self, d: Vec3) -> Vec3 {
        self.rotation() * d
    }

    /// The stage that shows `centre` (world mm) at the stage point `at` (m), with `size` (mm,
    /// the model's largest extent) filling `room` metres: a table top when the model is larger
    /// than the room given, never larger than life.
    pub fn fit(centre: Vec3, size: f32, at: Vec3, room: f32, yaw: f32) -> Stage {
        let scale = (size / room).max(LIFE_SIZE);
        let mut s = Stage {
            anchor: Vec3::ZERO,
            yaw,
            scale,
        };
        s.anchor = centre - s.rotation() * (scale * at);
        s
    }

    /// Life size, with the stage point `at` (m) on the world point `centre` (mm).
    pub fn life_size(centre: Vec3, at: Vec3, yaw: f32) -> Stage {
        let mut s = Stage {
            anchor: Vec3::ZERO,
            yaw,
            scale: LIFE_SIZE,
        };
        s.anchor = centre - s.rotation() * (LIFE_SIZE * at);
        s
    }

    /// Turned by `angle` about the vertical through the stage point `pivot` (the head): what
    /// the user sees turns about them.
    pub fn turned(&self, angle: f32, pivot: Vec3) -> Stage {
        let w = self.to_world(pivot);
        let mut s = Stage {
            yaw: self.yaw + angle,
            ..*self
        };
        // The pivot stays where it was in the world.
        s.anchor = w - s.rotation() * (s.scale * pivot);
        s
    }

    /// Moved so the stage point `from` (the head, on the floor) is at the world point `to`.
    pub fn teleported(&self, from: Vec3, to: Vec3) -> Stage {
        let floor = Vec3::new(from.x, 0.0, from.z);
        Stage {
            anchor: self.anchor + (to - self.to_world(floor)),
            ..*self
        }
    }

    /// Dragged by a hand: the world point the hand held at `grabbed` (stage m, when the grip
    /// closed, on the stage `start`) is under the hand at `now`.
    pub fn dragged(start: &Stage, grabbed: Vec3, now: Vec3) -> Stage {
        let held = start.to_world(grabbed);
        Stage {
            anchor: held - start.rotation() * (start.scale * now),
            ..*start
        }
    }

    /// Two hands pulled apart (`k` > 1: the model grows) about the stage point `between`, which
    /// keeps the world point it shows. Clamped so the model is never larger than life.
    pub fn zoomed(&self, k: f32, between: Vec3) -> Stage {
        let w = self.to_world(between);
        let scale = (self.scale / k).max(LIFE_SIZE);
        let mut s = Stage { scale, ..*self };
        s.anchor = w - s.rotation() * (scale * between);
        s
    }

    /// Both hands grabbing, from where they were (`from`, room m, on the stage `start`) to where
    /// they are: the world point between them stays between them, turned about the vertical as
    /// the line between the hands turns, and scaled as they pull apart (the model grows), never
    /// past life size.
    pub fn two_handed(start: &Stage, from: (Vec3, Vec3), to: (Vec3, Vec3)) -> Stage {
        let (m0, m1) = ((from.0 + from.1) / 2.0, (to.0 + to.1) / 2.0);
        let held = start.to_world(m0);
        let level = |v: Vec3| Vec2::new(v.x, v.z);
        let (d0, d1) = (level(from.1 - from.0), level(to.1 - to.0));
        // Hands together (or one above the other): no line to turn or stretch by, only drag.
        if d0.length_squared() <= f32::EPSILON || d1.length_squared() <= f32::EPSILON {
            return Stage::dragged(start, m0, m1);
        }
        // The turn about the room's Y (up) taking d0 to d1: a turn about Y by θ takes (x, z)
        // to (x cos θ + z sin θ, −x sin θ + z cos θ), whose angle in this plane is −θ.
        let theta = -d0.angle_to(d1);
        let k = (to.1 - to.0).length() / (from.1 - from.0).length();
        let mut s = Stage {
            anchor: Vec3::ZERO,
            // The world turns with the hands: R' R_y(θ) = R, and R_y stands on the world's Z.
            yaw: start.yaw - theta,
            scale: (start.scale / k).max(LIFE_SIZE),
        };
        s.anchor = held - s.rotation() * (s.scale * m1);
        s
    }
}

/// A snap turn's angle from a thumbstick's x: none until it passes `threshold`, then `step`
/// one way or the other (radians).
pub fn snap_turn(stick: Vec2, threshold: f32, step: f32) -> Option<f32> {
    if stick.x > threshold {
        Some(-step)
    } else if stick.x < -threshold {
        Some(step)
    } else {
        None
    }
}

/// The world size (mm) a pixel covers at `distance` (mm) from the eye, for a view `fov`
/// radians tall drawn `pixels` high: what a pick tolerance or a glyph's size follows in a
/// perspective view (the angle a pixel subtends, times the distance).
pub fn pixel_size_at(distance: f32, fov: f32, pixels: f32) -> f32 {
    2.0 * distance * (fov / 2.0).tan() / pixels.max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-3 * (1.0 + b.length())
    }

    #[test]
    fn the_stage_stands_y_up_on_z_up_at_a_thousand_mm_per_metre() {
        let s = Stage::default();
        // A head 1.6 m up is 1600 mm up the world's Z; a step forward (−Z on the stage) is +Y.
        assert!(near(s.to_world(Vec3::new(0.0, 1.6, 0.0)), Vec3::new(0.0, 0.0, 1600.0)));
        assert!(near(s.to_world(Vec3::new(0.0, 0.0, -1.0)), Vec3::new(0.0, 1000.0, 0.0)));
        // The root's transform maps as `to_world` does.
        let p = Vec3::new(0.3, 1.2, -0.7);
        assert!(near(s.root().transform_point(p), s.to_world(p)));
    }

    #[test]
    fn to_stage_undoes_to_world() {
        let s = Stage {
            anchor: Vec3::new(10.0, -20.0, 5.0),
            yaw: 0.7,
            scale: 4000.0,
        };
        let q = Vec3::new(0.2, 1.1, -0.4);
        assert!(near(s.to_stage(s.to_world(q)), q));
    }

    #[test]
    fn a_large_model_fits_the_table_and_a_small_one_stays_life_size() {
        let centre = Vec3::new(100.0, 200.0, 300.0);
        let at = Vec3::new(0.0, 1.0, -0.6);
        // A 4 m car on a 0.8 m table: 5000 mm per stage metre, its centre on the table.
        let car = Stage::fit(centre, 4000.0, at, 0.8, 0.0);
        assert!((car.scale - 5000.0).abs() < 1e-3);
        assert!(near(car.to_world(at), centre));
        // A 100 mm part is never blown up past life size.
        assert_eq!(Stage::fit(centre, 100.0, at, 0.8, 0.0).scale, LIFE_SIZE);
    }

    #[test]
    fn a_snap_turn_keeps_the_head_where_it_is() {
        let s = Stage {
            anchor: Vec3::new(50.0, 0.0, 0.0),
            yaw: 0.2,
            scale: 2000.0,
        };
        let head = Vec3::new(0.4, 1.7, 0.3);
        let t = s.turned(std::f32::consts::FRAC_PI_4, head);
        assert!(near(t.to_world(head), s.to_world(head)));
        assert!((t.yaw - s.yaw - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    }

    #[test]
    fn teleport_puts_the_feet_on_the_target() {
        let s = Stage::default();
        let head = Vec3::new(0.5, 1.7, 0.2);
        let to = Vec3::new(1000.0, 2000.0, 0.0);
        let t = s.teleported(head, to);
        assert!(near(t.to_world(Vec3::new(head.x, 0.0, head.z)), to));
    }

    #[test]
    fn a_dragged_point_follows_the_hand() {
        let s = Stage {
            anchor: Vec3::ZERO,
            yaw: 0.3,
            scale: 3000.0,
        };
        let grabbed = Vec3::new(0.1, 1.0, -0.4);
        let now = Vec3::new(0.3, 1.2, -0.5);
        let d = Stage::dragged(&s, grabbed, now);
        assert!(near(d.to_world(now), s.to_world(grabbed)));
    }

    #[test]
    fn zooming_keeps_the_point_between_the_hands_and_stops_at_life_size() {
        let s = Stage {
            anchor: Vec3::new(5.0, 6.0, 7.0),
            yaw: 0.0,
            scale: 8000.0,
        };
        let between = Vec3::new(0.0, 1.1, -0.5);
        let z = s.zoomed(2.0, between);
        assert!((z.scale - 4000.0).abs() < 1e-3);
        assert!(near(z.to_world(between), s.to_world(between)));
        assert_eq!(s.zoomed(100.0, between).scale, LIFE_SIZE);
    }

    #[test]
    fn two_hands_carry_the_points_they_hold() {
        let start = Stage {
            anchor: Vec3::new(10.0, 20.0, 30.0),
            yaw: 0.4,
            scale: 6000.0,
        };
        let from = (Vec3::new(-0.15, 1.0, -0.5), Vec3::new(0.15, 1.0, -0.5));
        // Pulled apart to twice the span, turned 40° about the vertical and carried aside.
        let turn = Quat::from_rotation_y(0.7);
        let mid = Vec3::new(0.1, 1.1, -0.4);
        let to = (mid + turn * Vec3::new(-0.3, 0.0, 0.0), mid + turn * Vec3::new(0.3, 0.0, 0.0));
        let s = Stage::two_handed(&start, from, to);
        assert!((s.scale - 3000.0).abs() < 1e-2);
        // Each hand still holds the world point it grabbed.
        assert!(near(s.to_world(to.0), start.to_world(from.0)));
        assert!(near(s.to_world(to.1), start.to_world(from.1)));
    }

    #[test]
    fn snap_turns_need_the_stick_past_the_threshold() {
        assert_eq!(snap_turn(Vec2::new(0.3, 0.0), 0.7, 0.5), None);
        assert_eq!(snap_turn(Vec2::new(0.9, 0.0), 0.7, 0.5), Some(-0.5));
        assert_eq!(snap_turn(Vec2::new(-0.9, 0.0), 0.7, 0.5), Some(0.5));
    }

    #[test]
    fn a_pixel_covers_the_angle_it_subtends_times_the_distance() {
        // A 90° view 1000 px tall: at 500 mm the view is 1000 mm tall, a pixel 1 mm.
        let s = pixel_size_at(500.0, std::f32::consts::FRAC_PI_2, 1000.0);
        assert!((s - 1.0).abs() < 1e-4);
        // Twice as far, twice as large.
        assert!((pixel_size_at(1000.0, std::f32::consts::FRAC_PI_2, 1000.0) - 2.0 * s).abs() < 1e-4);
    }
}
