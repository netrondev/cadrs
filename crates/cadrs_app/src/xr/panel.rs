//! A flat panel in 3D (the virtual monitor, the wrist panel) and where a ray meets it.

use bevy::math::{Vec2, Vec3};

/// A rectangle in space: its centre, its right and up directions (unit, at right angles) and
/// its size along them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    pub centre: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub size: Vec2,
}

/// Where a ray from `origin` along `dir` meets the quad's front: the distance along the ray
/// (in `dir`'s units) and the point on the panel as fractions (0,0 top left, 1,1 bottom right,
/// as an image's pixels run). None when it misses, runs parallel, or comes from behind.
pub fn ray_quad(origin: Vec3, dir: Vec3, q: &Quad) -> Option<(f32, Vec2)> {
    let normal = q.right.cross(q.up);
    let facing = dir.dot(normal);
    // From behind (or along the panel): the panel shows its front only.
    if facing >= 0.0 {
        return None;
    }
    let t = (q.centre - origin).dot(normal) / facing;
    if t < 0.0 {
        return None;
    }
    let local = origin + dir * t - q.centre;
    let uv = Vec2::new(
        local.dot(q.right) / q.size.x + 0.5,
        0.5 - local.dot(q.up) / q.size.y,
    );
    ((0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y)).then_some((t, uv))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor() -> Quad {
        // 2 × 1 facing +Z (towards a viewer at z > 0).
        Quad {
            centre: Vec3::new(0.0, 1.0, 0.0),
            right: Vec3::X,
            up: Vec3::Y,
            size: Vec2::new(2.0, 1.0),
        }
    }

    #[test]
    fn a_ray_at_the_centre_hits_the_middle() {
        let (t, uv) = ray_quad(Vec3::new(0.0, 1.0, 3.0), -Vec3::Z, &monitor()).unwrap();
        assert!((t - 3.0).abs() < 1e-6);
        assert!((uv - Vec2::splat(0.5)).length() < 1e-6);
    }

    #[test]
    fn the_top_left_corner_is_zero_zero() {
        let (_, uv) = ray_quad(Vec3::new(-0.99, 1.49, 1.0), -Vec3::Z, &monitor()).unwrap();
        assert!(uv.x < 0.01 && uv.y < 0.02);
    }

    #[test]
    fn misses_back_sides_and_rays_pointing_away() {
        // Beside it.
        assert!(ray_quad(Vec3::new(1.5, 1.0, 1.0), -Vec3::Z, &monitor()).is_none());
        // From behind.
        assert!(ray_quad(Vec3::new(0.0, 1.0, -1.0), Vec3::Z, &monitor()).is_none());
        // In front, looking away.
        assert!(ray_quad(Vec3::new(0.0, 1.0, 1.0), Vec3::Z, &monitor()).is_none());
        // Along it.
        assert!(ray_quad(Vec3::new(0.0, 1.0, 1.0), Vec3::X, &monitor()).is_none());
    }
}
