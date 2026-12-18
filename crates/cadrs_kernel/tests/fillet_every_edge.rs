//! Every edge of a convex solid rounded in one call leaves what the balls inside it reach, at a
//! corner of more than three faces too, where no one ball may touch them all.

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point3, Vector3};
use std::f64::consts::PI;

/// The pyramid on a 2`w` × 2`d` base at z = 0, its apex `h` up, with every edge rounded by `r`:
/// its volume, area and face count. Sound.
fn rounded_pyramid(w: f64, d: f64, h: f64, r: f64) -> (f64, f64, usize) {
    let mut k = NativeKernel::new();
    let pyramid = k
        .loft_with(&LoftSpec {
            body: BodyKind::Solid,
            sections: vec![
                LoftSection::Profile(Profile::with_holes(
                    Plane::xy(0.0),
                    Loop::rectangle(-w, -d, w, d),
                    vec![],
                )),
                LoftSection::Point(Point3::new(0.0, 0.0, h)),
            ],
            start: LoftEnd::default(),
            end: LoftEnd::default(),
            source: 0,
        })
        .unwrap()
        .bodies[0];
    let edges: Vec<EdgeId> = k.edges(pyramid).unwrap().iter().map(|e| e.id).collect();
    let out = k.fillet(pyramid, &edges, r).unwrap().bodies[0];
    let problems = k.get(out).unwrap().check();
    assert!(problems.is_empty(), "{problems:?}");
    let m = k.mass_properties(out).unwrap();
    (m.volume, m.surface_area, k.faces(out).unwrap().len())
}

/// Steiner's formula over the pyramid moved in by `r`, a hip roof with its ridge along x:
/// V' + S'r + M'r² + 4πr³/3 and S' + 2M'r + 4πr², M' half the sum of each edge's length times
/// its faces' turn.
fn steiner(w: f64, d: f64, h: f64, r: f64) -> (f64, f64) {
    // The sides' slopes out of the base, and how far in each is at height z, moved by r.
    let (lx, ly) = (h.hypot(w), h.hypot(d));
    let x = |z: f64| w - (z * w + r * lx) / h;
    let y = |z: f64| d - (z * d + r * ly) / h;
    // The ridge, where the y sides meet.
    let (z0, z1) = (r, h - r * ly / d);
    let (a, b, ridge) = (x(z0), y(z0), x(z1));
    assert!(ridge > 0.0);
    let t = z1 - z0;
    let volume = 4.0 * b * t * (a / 2.0 - (a - ridge) / 6.0);
    let area = 4.0 * a * b + 2.0 * (a + ridge) * b.hypot(t) + 2.0 * b * (a - ridge).hypot(t);
    let (nx, ny) = (Vector3::new(h, 0.0, w) / lx, Vector3::new(0.0, h, d) / ly);
    let hip = Vector3::new(a - ridge, b, t).norm();
    let turn = |p: Vector3<f64>, q: Vector3<f64>| p.dot(&q).acos();
    let down = -Vector3::z();
    let m = 0.5
        * (4.0 * b * turn(down, nx)
            + 4.0 * a * turn(down, ny)
            + 4.0 * hip * turn(nx, ny)
            + 2.0 * ridge * turn(ny, Vector3::new(0.0, -h, d) / ly));
    (
        volume + area * r + m * r * r + 4.0 / 3.0 * PI * r.powi(3),
        area + 2.0 * m * r + 4.0 * PI * r * r,
    )
}

#[test]
fn a_rectangular_pyramids_apex_rounds_to_a_ridge() {
    for (w, d, h, r) in [
        (10.0, 6.0, 12.0, 1.0),
        (10.0, 6.0, 12.0, 0.25),
        (5.0, 2.5, 10.0, 1.0),
    ] {
        let (volume, area, faces) = rounded_pyramid(w, d, h, r);
        let (v, a) = steiner(w, d, h, r);
        assert!((volume - v).abs() < 1e-6 * v, "{volume}, want {v}");
        assert!((area - a).abs() < 1e-6 * a, "{area}, want {a}");
        // 5 faces, 8 edges, 4 corners, and the apex's two balls and the tube between them.
        assert_eq!(faces, 20);
    }
}

/// On a square the four sides still meet in one point, moved in: one ball there.
#[test]
fn a_square_pyramids_apex_rounds_to_one_ball() {
    assert_eq!(rounded_pyramid(6.0, 6.0, 12.0, 1.0).2, 18);
}

/// A cube rounded a hair under half its side: what's left of its faces is as wide as two points
/// the kernel still tells apart, and the solid the ball, near enough.
#[test]
fn a_cube_rounds_a_hair_under_half_its_side() {
    let mut k = NativeKernel::new();
    let square = Profile::with_holes(Plane::xy(0.0), Loop::rectangle(0.0, 0.0, 6.0, 6.0), vec![]);
    let cube = k.extrude(&square, Extent::Blind(6.0)).unwrap().bodies[0];
    let edges: Vec<EdgeId> = k.edges(cube).unwrap().iter().map(|e| e.id).collect();
    let out = k.fillet(cube, &edges, 3.0 - 5e-8).unwrap().bodies[0];
    let v = k.mass_properties(out).unwrap().volume;
    assert!((v - 36.0 * PI).abs() < 1e-5, "{v}");
}

/// The volume of a w × d plate 6 thick with every edge rounded at `r` ≤ 3, by Steiner's formula:
/// its outline inset by r, from r to 6 − r, swelled by a ball of radius r.
fn rounded_plate_volume(w: f64, d: f64, r: f64) -> f64 {
    let (a, c, t) = (w - 2.0 * r, d - 2.0 * r, 6.0 - 2.0 * r);
    a * c * t
        + r * 2.0 * (a * c + (a + c) * t)
        + r * r * PI * (a + c + t)
        + 4.0 / 3.0 * PI * r.powi(3)
}

/// Plates 6 thick with every edge rounded a hair under half the thickness, within the band in
/// which the side faces' rounds meet across them (a full round): the round at half, each side
/// one cylinder of radius 3 touching both the top and the bottom, Steiner's volume at 3.
/// Regression: the full rounds were built at the radius as sent about the middle of the sides,
/// touching neither the top nor the bottom.
#[test]
fn a_plate_rounded_a_hair_under_half_its_thickness_is_the_round_at_half() {
    for (w, d, r) in [
        (34.13534993885784, 21.167415748018946, 3.0 - 2e-7),
        (27.759929383536402, 15.848099939408534, 3.0 - 1e-6),
    ] {
        let mut k = NativeKernel::new();
        let outline = Profile::with_holes(Plane::xy(0.0), Loop::rectangle(0.0, 0.0, w, d), vec![]);
        let plate = k.extrude(&outline, Extent::Blind(6.0)).unwrap().bodies[0];
        let edges: Vec<EdgeId> = k.edges(plate).unwrap().iter().map(|e| e.id).collect();
        let out = k.fillet(plate, &edges, r).unwrap().bodies[0];
        let v = k.mass_properties(out).unwrap().volume;
        let want = rounded_plate_volume(w, d, 3.0);
        assert!(
            (v - want).abs() < 1e-9 * want,
            "{w} × {d} at {r}: {v}, not {want}"
        );
    }
}

/// Every edge of the cube of side 6, and of a plate 6 thick, rounded past half the thickness by
/// more than the band of a full round: the rounds on a side's opposite edges overlap, no ball of
/// the radius fits, and the fillet is refused. Regression: the cube's local fillet built the
/// strips across each other into a near ball.
#[test]
fn rounds_past_half_the_thickness_are_refused() {
    for (w, d) in [(6.0, 6.0), (21.113273608532076, 16.54373053291686)] {
        for over in [2e-5, 1e-4] {
            let mut k = NativeKernel::new();
            let outline =
                Profile::with_holes(Plane::xy(0.0), Loop::rectangle(0.0, 0.0, w, d), vec![]);
            let plate = k.extrude(&outline, Extent::Blind(6.0)).unwrap().bodies[0];
            let edges: Vec<EdgeId> = k.edges(plate).unwrap().iter().map(|e| e.id).collect();
            assert!(
                k.fillet(plate, &edges, 3.0 + over).is_err(),
                "{w} × {d}: rounded at 3 + {over}"
            );
        }
    }
}

/// A cylinder's top rim rounded a hair under its radius R: the balls' centres run round a circle
/// ε = R − r about the axis, the top keeps a disc that wide, and the round is the outer side of a
/// spindle torus. Its volume is πR²H less the spandrel turned, 2π(R − x̄)·r²(1 − π/4), x̄ =
/// r(10 − 3π)/(3(4 − π)) the spandrel's centroid in from the wall. Regression: a ring under
/// 1e-6·(1 + r) was taken for none, and the round built as a sphere of the radius as sent,
/// standing ε in from the wall it should touch.
#[test]
fn a_cylinder_rim_rounded_a_hair_under_its_radius_keeps_its_ring() {
    for (big, h, under) in [
        (6.030245198622939, 14.062730750841116, 1e-7),
        (9.922820520536622, 22.26379363590665, 1e-7),
        (5.0, 12.0, 5e-7),
    ] {
        let r = big * (1.0 - under);
        let mut k = NativeKernel::new();
        let c = k
            .primitive(&Primitive::Cylinder {
                base: Point3::origin(),
                axis: nalgebra::Unit::new_normalize(Vector3::z()),
                radius: big,
                height: h,
            })
            .unwrap()
            .bodies[0];
        let top: Vec<EdgeId> = k
            .edges(c)
            .unwrap()
            .iter()
            .filter(|e| (e.mid.z - h).abs() < 1e-9)
            .map(|e| e.id)
            .collect();
        let out = k.fillet(c, &top, r).unwrap().bodies[0];
        let xbar = r * (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI));
        let want = PI * big * big * h - 2.0 * PI * (big - xbar) * r * r * (1.0 - PI / 4.0);
        let v = k.mass_properties(out).unwrap().volume;
        assert!(
            (v - want).abs() < 1e-10 * want,
            "R {big}, r {r}: {v}, not {want}"
        );
    }
}

/// A box's uprights rounded at ρ, then its top loop at a hair under ρ: each corner of the top is
/// the outer side of a spindle torus whose ring is ε = ρ − r round, its rail on the top a circle
/// that small, which the rounds take to one point. The solid is the points within ρ of the
/// rectangle R₀ inset ρ up to h − r, and within ε + √(r² − s²) of it at s above that: a grid
/// round the corners is classified so, and the top is R₀ grown by ε. Regression: a loop whose
/// next coedge started elsewhere in (u, v) (the torus's ends of its collapsed rail, π/2 apart)
/// was closed straight across the face, a corner's half lost to classify; and Green's theorem
/// weighed the top's micron gaps at its corners by its whole width (1e-5 of its area).
#[test]
fn a_top_loop_rounded_a_hair_under_its_corners_keeps_their_rings() {
    let (w, d, h, rho) = (
        7.035173653726643,
        4.067449576364462,
        7.4802315456746795,
        1.0,
    );
    for eps in [1e-6, 5e-7] {
        let r: f64 = rho - eps;
        let mut k = NativeKernel::new();
        let outline = Profile::with_holes(Plane::xy(0.0), Loop::rectangle(0.0, 0.0, w, d), vec![]);
        let b = k.extrude(&outline, Extent::Blind(h)).unwrap().bodies[0];
        let up: Vec<EdgeId> = k
            .edges(b)
            .unwrap()
            .iter()
            .filter(|e| (e.start.z - e.end.z).abs() > 1.0)
            .map(|e| e.id)
            .collect();
        let b = k.fillet(b, &up, rho).unwrap().bodies[0];
        let top: Vec<EdgeId> = k
            .edges(b)
            .unwrap()
            .iter()
            .filter(|e| (e.mid.z - h).abs() < 1e-9)
            .map(|e| e.id)
            .collect();
        let out = k.fillet(b, &top, r).unwrap().bodies[0];
        // How far inside the solid a point is (negative outside).
        let depth = |p: &Point3<f64>| {
            let (dx, dy) = (
                (rho - p.x).max(p.x - (w - rho)).max(0.0),
                (rho - p.y).max(p.y - (d - rho)).max(0.0),
            );
            let off = dx.hypot(dy);
            let s = p.z - (h - r);
            let reach = if s <= 0.0 {
                rho
            } else if s < r {
                eps + (r * r - s * s).sqrt()
            } else {
                -1.0
            };
            (reach - off).min(p.z).min(h - p.z)
        };
        let n = 24;
        let mut wrong = Vec::new();
        for (cx, cy) in [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)] {
            for i in 0..n {
                for j in 0..n {
                    for l in 0..n {
                        let f = |m: usize| (m as f64 + 0.5) / n as f64;
                        let p = Point3::new(
                            cx + (if cx == 0.0 { 1.0 } else { -1.0 }) * 1.2 * rho * f(i),
                            cy + (if cy == 0.0 { 1.0 } else { -1.0 }) * 1.2 * rho * f(j),
                            h - 1.2 * rho * f(l),
                        );
                        let want = depth(&p);
                        if want.abs() < 1e-4 {
                            continue;
                        }
                        let got = k.classify(out, p, 1e-7).unwrap();
                        if (got == PointClass::Inside) != (want > 0.0) {
                            wrong.push(p);
                        }
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "ε {eps}: {} points placed wrongly, e.g. {:?}",
            wrong.len(),
            &wrong[..wrong.len().min(3)]
        );
        let body = k.get(out).unwrap();
        let top_face = (0..body.faces.len())
            .find(|&fi| matches!(&body.faces[fi].surf, cadrs_kernel::native::surface::Surface::Plane { f } if (f.o.z - h).abs() < 1e-9))
            .unwrap();
        let (area, _) = cadrs_kernel::native::mass::face_area(&body, top_face);
        let want =
            (w - 2.0 * rho) * (d - 2.0 * rho) + 2.0 * eps * (w + d - 4.0 * rho) + PI * eps * eps;
        assert!(
            (area - want).abs() < 1e-12 * w * d,
            "ε {eps}: top {area}, not {want}"
        );
    }
}
