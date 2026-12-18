//! Generated solids whose volume and area follow from a formula, so every case is its own
//! oracle and no reference kernel or stored number is needed:
//!
//! - a convex prism grown by a ball (a rounded offset): Steiner's formula, V + S d + M d² +
//!   4π/3 d³ and S + 2 M d + 4π d², where M = π (h + P / 2) is the prism's mean breadth term;
//! - the same prism with its faces moved out or in and its edges kept sharp: the polygon's
//!   offset, A + P d + d² Σ tan(turn / 2), on a height h + 2 d;
//! - the prism with every edge rounded to ρ: the prism moved in by ρ, grown by a ball of ρ
//!   (the corners are balls' pieces between three rounds that meet at any angles);
//! - a prism on a convex polygon with rounded corners (lines and arcs), grown by a ball:
//!   Steiner again, with the outline's A + P ρ + π ρ² and P + 2π ρ;
//! - a polygon revolved part or all of a turn: Pappus, V = φ ∫ x dA and S = φ Σ len · x̄, with
//!   the two end caps where the turn is partial;
//! - the prism with its upright edges rounded, then grown; a rounded outline revolved (Pappus
//!   along lines and arcs); the prism less its own inset (a void: both their areas);
//! - the prism's sides drafted (its polygon's offsets stacked: A h − P t h²/2 + Σ tan · t² h³/3),
//!   its upright edges chamfered (a triangle a corner), shelled open at its top, and its rounds
//!   deleted again (the prism);
//! - a boolean made again at another size and place: the same by the size's cube and square;
//! - the prism's sides drafted (its polygon's offsets stacked: A h − P t h²/2 + Σ tan · t² h³/3),
//!   its upright edges chamfered (a triangle a corner), shelled open at its top, and its rounds
//!   deleted again (the prism);
//! - a boolean made again at another size and place: the same by the size's cube and square;
//! - histories of features one on another (rounds, chamfers, holes, bosses, a draft, a growth,
//!   a shell), checked by what any solid keeps under a plane's cut and a second solid;
//! - three solids: inclusion and exclusion of their volumes; a solid cut by a plane: its halves'
//!   volumes sum to it and their areas to its area and the section's twice;
//! - two overlapping solids in general position (blocks, cylinders, cones, balls and tori): with ∂A cut by B and ∂B cut by A, the volumes
//!   and the areas of A ∪ B and A ∩ B sum to A's and B's, and so do those of A − B and B − A
//!   (areas) and A − B and A ∩ B (volume).
//!
//! `CADRS_PROC_CASES` sets the cases of each kind (default 12), `CADRS_PROC_SEED` the seed
//! (`random` for a fresh one, printed), `CADRS_PROC_CASE=i` runs case i alone. A failure prints
//! its seed, case and numbers.

use std::f64::consts::{PI, TAU};

use crate::meta_common::{self, Rng, env_num};

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Matrix3, Point2, Point3, Rotation3, Unit, Vector3};

/// Relative tolerance on volume and area: every surface made is exact, so only rounding.
const REL: f64 = 1e-9;

fn cases() -> usize {
    env_num("CADRS_PROC_CASES", 12)
}

fn seed() -> u64 {
    match std::env::var("CADRS_PROC_SEED") {
        Ok(s) if s == "random" => {
            let s = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |d| d.as_nanos() as u64);
            eprintln!("CADRS_PROC_SEED={s}");
            s
        }
        Ok(s) => s.parse().expect("CADRS_PROC_SEED is a number or `random`"),
        Err(_) => 20261208,
    }
}

/// A strictly convex polygon of 3 to 8 corners, counter-clockwise, about `at`: corners on an
/// ellipse at angles at least 0.35 rad apart.
fn convex(r: &mut Rng, at: [f64; 2]) -> Vec<Point2<f64>> {
    let n = 3 + r.below(6);
    let (a, b) = (r.range(3.0, 8.0), r.range(3.0, 8.0));
    let slack = TAU - 0.35 * n as f64;
    let mut cuts: Vec<f64> = (0..n).map(|_| r.unit()).collect();
    let total: f64 = cuts.iter().sum();
    // (No gap over 0.8 of a half turn, so the centre stays inside.)
    cuts.iter_mut().for_each(|c| *c = 0.35 + slack * *c / total);
    if cuts.iter().any(|c| *c > 0.8 * PI) {
        return convex(r, at);
    }
    let mut angle = r.range(0.0, TAU);
    cuts.iter()
        .map(|c| {
            angle += c;
            Point2::new(at[0] + a * angle.cos(), at[1] + b * angle.sin())
        })
        .collect()
}

fn polygon(p: &[Point2<f64>]) -> Loop {
    Loop {
        curves: (0..p.len())
            .map(|i| Curve2::Line {
                a: p[i],
                b: p[(i + 1) % p.len()],
                source: None,
            })
            .collect(),
    }
}

fn region(p: &[Point2<f64>]) -> Region {
    Region {
        outer: polygon(p),
        holes: vec![],
        source: None,
    }
}

/// A polygon's area, perimeter and Σ tan(turn / 2) over its corners.
fn measures(p: &[Point2<f64>]) -> (f64, f64, f64) {
    let n = p.len();
    let (mut area, mut around, mut tans) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        area += (a.x * b.y - b.x * a.y) / 2.0;
        around += (b - a).norm();
        let (u, v) = ((b - a).normalize(), (c - b).normalize());
        tans += ((u.x * v.y - u.y * v.x).atan2(u.dot(&v)) / 2.0).tan();
    }
    (area, around, tans)
}

fn measured(k: &NativeKernel, bodies: &[BodyId]) -> (f64, f64) {
    bodies.iter().fold((0.0, 0.0), |(v, s), &b| {
        let m = k.mass_properties(b).unwrap();
        (v + m.volume, s + m.surface_area)
    })
}

fn off(got: f64, want: f64) -> bool {
    (got - want).abs() > REL * want.abs().max(1.0)
}

/// The seconds a generated case may take before [`run`] names it (`CADRS_PROC_SLOW` for another).
fn slow_case() -> f64 {
    std::env::var("CADRS_PROC_SLOW")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(5.0)
}

/// Runs `case` for each generated case and fails with every one that returned a complaint.
fn run(what: &str, case: impl Fn(&mut Rng) -> Option<String>) {
    let seed = seed();
    let only: Option<usize> = std::env::var("CADRS_PROC_CASE")
        .ok()
        .and_then(|c| c.parse().ok());
    let slow = slow_case();
    let failed: Vec<String> = (0..cases())
        .filter(|i| only.is_none_or(|c| c == *i))
        .filter_map(|i| {
            let mut r = Rng::new(seed ^ (i as u64).wrapping_mul(0x9e37_79b9));
            let began = std::time::Instant::now();
            if std::env::var_os("CADRS_PROC_TRACE").is_some() {
                eprintln!("trace: case {i}");
            }
            let why = case(&mut r);
            let took = began.elapsed().as_secs_f64();
            if std::env::var_os("CADRS_PROC_TRACE").is_some() {
                eprintln!("trace: took {took:.2}");
            }
            if took > slow {
                eprintln!("{what}, seed {seed}: case {i} took {took:.1} s");
            }
            why.map(|why| format!("case {i}: {why}"))
        })
        .collect();
    assert!(
        failed.is_empty(),
        "{what}, seed {seed}: {} of {} failed\n{}",
        failed.len(),
        cases(),
        failed.join("\n")
    );
}

/// Compares a result's volume and area with a formula's and checks it is a valid solid.
fn compare(
    k: &NativeKernel,
    made: Result<OpResult>,
    want: (f64, f64),
    about: &str,
) -> Option<String> {
    let made = match made {
        Ok(made) => made,
        Err(e) => return Some(format!("{about}: {e}")),
    };
    if let Some(why) = meta_common::invalid(k, &made.bodies) {
        return Some(format!("{about}: {why}"));
    }
    let got = measured(k, &made.bodies);
    (off(got.0, want.0) || off(got.1, want.1)).then(|| {
        format!(
            "{about}: volume {} against {} ({:e}), area {} against {} ({:e})",
            got.0,
            want.0,
            got.0 / want.0 - 1.0,
            got.1,
            want.1,
            got.1 / want.1 - 1.0
        )
    })
}

fn prism(k: &mut NativeKernel, p: &[Point2<f64>], h: f64) -> BodyId {
    k.extrude(
        &Profile::new(Plane::top(), vec![region(p)]),
        Extent::Blind(h),
    )
    .unwrap()
    .bodies[0]
}

#[test]
fn a_convex_prism_grown_by_a_ball_keeps_steiners_formula() {
    run("grown prisms", |r| {
        let p = convex(r, [0.0, 0.0]);
        let (h, d) = (r.range(2.0, 12.0), r.range(0.2, 3.0));
        let (a, around, _) = measures(&p);
        let want = grown(a, around, h, d);
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let spec = OffsetSpec {
            distance: d,
            faces: vec![],
            sharp: false,
        };
        let made = k.offset(body, &spec);
        compare(
            &k,
            made,
            want,
            &format!("{} corners, h {h}, d {d}", p.len()),
        )
    });
}

/// The convex polygon `p` grown by a disc of `rho`: each side moved out, then the arc about
/// its end corner through the corner's turn.
fn rounded(p: &[Point2<f64>], rho: f64) -> Region {
    let n = p.len();
    let mut curves = Vec::new();
    for i in 0..n {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        let (u, v) = ((b - a).normalize(), (c - b).normalize());
        let out = nalgebra::Vector2::new(u.y, -u.x);
        curves.push(Curve2::Line {
            a: a + out * rho,
            b: b + out * rho,
            source: None,
        });
        curves.push(Curve2::Arc {
            center: b,
            radius: rho,
            start_angle: out.y.atan2(out.x),
            sweep: (u.x * v.y - u.y * v.x).atan2(u.dot(&v)),
            source: None,
        });
    }
    Region {
        outer: Loop { curves },
        holes: vec![],
        source: None,
    }
}

/// The most every edge of `p` can lose at its two corners to a round of radius 1: the radius
/// at which an edge vanishes.
fn widest_round(p: &[Point2<f64>]) -> f64 {
    let n = p.len();
    let half = |i: usize| {
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (u, v) = ((b - a).normalize(), (c - b).normalize());
        ((u.x * v.y - u.y * v.x).atan2(u.dot(&v)) / 2.0).tan()
    };
    (0..n)
        .map(|i| (p[(i + 1) % n] - p[i]).norm() / (half(i) + half((i + 1) % n)))
        .fold(f64::INFINITY, f64::min)
}

/// Steiner's formula for a prism of base area `a`, outline `around` and height `h`, grown by
/// a ball of `d`: its volume and area.
fn grown(a: f64, around: f64, h: f64, d: f64) -> (f64, f64) {
    let (v, s, m) = (a * h, 2.0 * a + around * h, PI * (h + around / 2.0));
    (
        v + s * d + m * d * d + 4.0 / 3.0 * PI * d.powi(3),
        s + 2.0 * m * d + 4.0 * PI * d * d,
    )
}

#[test]
fn a_convex_prism_with_every_edge_rounded_is_its_inset_grown() {
    run("rounded prisms", |r| {
        let p = convex(r, [0.0, 0.0]);
        let n = p.len();
        let h = r.range(4.0, 12.0);
        // A radius no edge vanishes at: each edge loses rho (tan + tan) of its corners' turns.
        let half = |i: usize| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let (u, v) = ((b - a).normalize(), (c - b).normalize());
            ((u.x * v.y - u.y * v.x).atan2(u.dot(&v)) / 2.0).tan()
        };
        let most = (0..n)
            .map(|i| (p[(i + 1) % n] - p[i]).norm() / (half(i) + half((i + 1) % n)))
            .fold(h / 2.0, f64::min);
        let rho = most * r.range(0.1, 0.6);
        let (a, around, tans) = measures(&p);
        let want = grown(
            a - around * rho + rho * rho * tans,
            around - 2.0 * rho * tans,
            h - 2.0 * rho,
            rho,
        );
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let edges: Vec<EdgeId> = k.edges(body).unwrap().iter().map(|e| e.id).collect();
        let made = k.fillet(body, &edges, rho);
        compare(&k, made, want, &format!("{n} corners, h {h}, rho {rho}"))
    });
}

#[test]
fn a_prism_on_a_rounded_outline_grown_by_a_ball_keeps_steiners_formula() {
    run("grown rounded outlines", |r| {
        let p = convex(r, [0.0, 0.0]);
        let n = p.len();
        let (h, rho, d) = (r.range(2.0, 12.0), r.range(0.3, 2.0), r.range(0.2, 3.0));
        let outline = rounded(&p, rho);
        let (a, around, _) = measures(&p);
        let want = grown(a + around * rho + PI * rho * rho, around + TAU * rho, h, d);
        let mut k = NativeKernel::new();
        let body = k
            .extrude(&Profile::new(Plane::top(), vec![outline]), Extent::Blind(h))
            .unwrap()
            .bodies[0];
        let spec = OffsetSpec {
            distance: d,
            faces: vec![],
            sharp: false,
        };
        let made = k.offset(body, &spec);
        compare(
            &k,
            made,
            want,
            &format!("{n} corners, h {h}, rho {rho}, d {d}"),
        )
    });
}

#[test]
fn a_convex_prisms_faces_moved_keep_the_polygons_offset() {
    run("offset prisms", |r| {
        let p = convex(r, [0.0, 0.0]);
        let h = r.range(4.0, 12.0);
        // Out, or in by less than any edge can vanish at.
        let d = if r.below(2) == 0 {
            r.range(0.2, 3.0)
        } else {
            -r.range(0.05, 0.3)
        };
        let (a, around, tans) = measures(&p);
        let (a2, around2, h2) = (
            a + around * d + d * d * tans,
            around + 2.0 * d * tans,
            h + 2.0 * d,
        );
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let spec = OffsetSpec {
            distance: d,
            faces: vec![],
            sharp: true,
        };
        let made = k.offset(body, &spec);
        let want = (a2 * h2, 2.0 * a2 + around2 * h2);
        compare(
            &k,
            made,
            want,
            &format!("{} corners, h {h}, d {d}", p.len()),
        )
    });
}

#[test]
fn a_revolved_polygon_keeps_pappus() {
    run("revolved polygons", |r| {
        // (Clear of the axis: x from 1 at least.)
        let at = [r.range(9.5, 14.0), r.range(-3.0, 3.0)];
        let p = convex(r, at);
        let whole = r.below(3) == 0;
        let phi = if whole { TAU } else { r.range(0.3, 6.0) };
        let n = p.len();
        let (a, _, _) = measures(&p);
        let (mut moment, mut swept) = (0.0, 0.0);
        for i in 0..n {
            let (s, e) = (p[i], p[(i + 1) % n]);
            moment += (s.x + e.x) * (s.x * e.y - e.x * s.y) / 6.0;
            swept += (e - s).norm() * (s.x + e.x) / 2.0;
        }
        let want = (
            phi * moment,
            phi * swept + if whole { 0.0 } else { 2.0 * a },
        );
        // Sketch x is model x and sketch y model z: the plane through the z axis.
        let plane = Plane {
            origin: Point3::origin(),
            x_dir: Vector3::x_axis(),
            normal: -Vector3::y_axis(),
        };
        let axis = Axis {
            origin: Point3::origin(),
            dir: Vector3::z_axis(),
        };
        let mut k = NativeKernel::new();
        let made = k.revolve(&Profile::new(plane, vec![region(&p)]), axis, phi);
        compare(&k, made, want, &format!("{n} corners turned {phi}"))
    });
}

#[test]
fn a_prism_with_its_upright_edges_rounded_then_grown_keeps_steiners_formula() {
    run("rounded then grown prisms", |r| {
        let p = convex(r, [0.0, 0.0]);
        let (h, d) = (r.range(2.0, 12.0), r.range(0.2, 3.0));
        let rho = widest_round(&p) * r.range(0.1, 0.6);
        let (a, around, tans) = measures(&p);
        // The polygon moved in by rho and grown by a disc of rho.
        let inner = (
            a - around * rho + rho * rho * tans,
            around - 2.0 * rho * tans,
        );
        let want = grown(
            inner.0 + inner.1 * rho + PI * rho * rho,
            inner.1 + TAU * rho,
            h,
            d,
        );
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let upright: Vec<EdgeId> = k
            .edges(body)
            .unwrap()
            .iter()
            .filter(|e| (e.end.z - e.start.z).abs() > h / 2.0)
            .map(|e| e.id)
            .collect();
        let about = format!("{} corners, h {h}, rho {rho}, d {d}", p.len());
        let round = match k.fillet(body, &upright, rho) {
            Ok(round) => round.bodies[0],
            Err(e) => return Some(format!("{about}: the rounds: {e}")),
        };
        let spec = OffsetSpec {
            distance: d,
            faces: vec![],
            sharp: false,
        };
        let made = k.offset(round, &spec);
        compare(&k, made, want, &about)
    });
}

#[test]
fn a_revolved_rounded_outline_keeps_pappus() {
    run("revolved rounded outlines", |r| {
        let at = [r.range(11.0, 14.0), r.range(-3.0, 3.0)];
        let p = convex(r, at);
        let rho = r.range(0.3, 2.0);
        let whole = r.below(3) == 0;
        let phi = if whole { TAU } else { r.range(0.3, 6.0) };
        let outline = rounded(&p, rho);
        // ∫ x dA = ½ ∮ x² dy and ∫ x ds, along each line and arc.
        let (mut moment, mut swept) = (0.0, 0.0);
        for c in &outline.outer.curves {
            match *c {
                Curve2::Line { a, b, .. } => {
                    moment += (b.y - a.y) * (a.x * a.x + a.x * b.x + b.x * b.x) / 6.0;
                    swept += (b - a).norm() * (a.x + b.x) / 2.0;
                }
                Curve2::Arc {
                    center,
                    radius,
                    start_angle,
                    sweep,
                    ..
                } => {
                    let f = |t: f64| {
                        let (s, c) = t.sin_cos();
                        center.x * center.x * s
                            + center.x * radius * (t + s * c)
                            + radius * radius * (s - s.powi(3) / 3.0)
                    };
                    let (t0, t1) = (start_angle, start_angle + sweep);
                    moment += radius / 2.0 * (f(t1) - f(t0));
                    swept += radius * (center.x * sweep + radius * (t1.sin() - t0.sin()));
                }
                _ => unreachable!(),
            }
        }
        let (a, around, _) = measures(&p);
        let caps = if whole {
            0.0
        } else {
            2.0 * (a + around * rho + PI * rho * rho)
        };
        let plane = Plane {
            origin: Point3::origin(),
            x_dir: Vector3::x_axis(),
            normal: -Vector3::y_axis(),
        };
        let axis = Axis {
            origin: Point3::origin(),
            dir: Vector3::z_axis(),
        };
        let mut k = NativeKernel::new();
        let made = k.revolve(&Profile::new(plane, vec![outline]), axis, phi);
        let about = format!("{} corners, rho {rho}, turned {phi}", p.len());
        compare(&k, made, (phi * moment, phi * swept + caps), &about)
    });
}

#[test]
fn a_prism_hollowed_by_its_own_inset_has_both_their_areas() {
    run("hollowed prisms", |r| {
        let p = convex(r, [0.0, 0.0]);
        let h = r.range(4.0, 12.0);
        let t = (widest_round(&p).min(h / 2.0) * r.range(0.1, 0.6)).min(1.5);
        let (a, around, tans) = measures(&p);
        let (a2, around2, h2) = (
            a - around * t + t * t * tans,
            around - 2.0 * t * tans,
            h - 2.0 * t,
        );
        let want = (
            a * h - a2 * h2,
            2.0 * a + around * h + 2.0 * a2 + around2 * h2,
        );
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let spec = OffsetSpec {
            distance: -t,
            faces: vec![],
            sharp: true,
        };
        let about = format!("{} corners, h {h}, wall {t}", p.len());
        let inner = match k.offset(body, &spec) {
            Ok(inner) => inner.bodies[0],
            Err(e) => return Some(format!("{about}: the inset: {e}")),
        };
        let made = k.boolean(BoolOp::Subtract, body, &[inner]);
        compare(&k, made, want, &about)
    });
}

/// A block, a cylinder, a cone, a ball or a torus about the origin, turned any way and moved a little, so no face of
/// one lies on a face of another.
fn placed(k: &mut NativeKernel, r: &mut Rng) -> (BodyId, String) {
    let z = |h: f64| Point3::new(0.0, 0.0, -h / 2.0);
    let made = match r.below(5) {
        0 => {
            let half = Vector3::new(r.range(2.0, 5.0), r.range(2.0, 5.0), r.range(2.0, 5.0));
            Primitive::block(Point3::origin() - half, Point3::origin() + half)
        }
        1 => {
            let (radius, h) = (r.range(1.5, 4.0), r.range(4.0, 10.0));
            Primitive::cylinder(z(h), Vector3::z(), radius, h)
        }
        2 => {
            let (r0, r1, h) = (r.range(2.0, 4.5), r.range(0.0, 2.0), r.range(4.0, 10.0));
            Primitive::cone(z(h), Vector3::z(), r0, r1, h)
        }
        3 => Primitive::ball(Point3::origin(), r.range(2.0, 4.5)),
        _ => Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            r.range(3.0, 5.0),
            r.range(0.8, 2.0),
        ),
    };
    let body = k.primitive(&made).unwrap().bodies[0];
    let axis = Unit::new_normalize(Vector3::new(
        r.range(-1.0, 1.0),
        r.range(-1.0, 1.0),
        r.range(0.2, 1.0),
    ));
    let turn: Matrix3<f64> = *Rotation3::from_axis_angle(&axis, r.range(0.1, 3.0)).matrix();
    let shift = Vector3::new(r.range(-1.5, 1.5), r.range(-1.5, 1.5), r.range(-1.5, 1.5));
    let said = format!("{made:?} turned {turn:?} moved {shift:?}");
    (
        k.transform_affine(body, turn, shift).unwrap().bodies[0],
        said,
    )
}

#[test]
fn booleans_of_two_solids_keep_their_volumes_and_areas() {
    run("booleans", |r| {
        let mut k = NativeKernel::new();
        let ((a, said_a), (b, said_b)) = (placed(&mut k, r), placed(&mut k, r));
        let (va, sa) = measured(&k, &[a]);
        let (vb, sb) = measured(&k, &[b]);
        let mut op =
            |op: BoolOp, x: BodyId, y: BodyId| -> std::result::Result<(f64, f64), String> {
                let made = match k.boolean(op, x, &[y]) {
                    // (One inside the other, or apart.)
                    Err(KernelError::EmptyResult(_)) => return Ok((0.0, 0.0)),
                    made => made.map_err(|e| format!("{op:?}: {e}"))?,
                };
                match meta_common::invalid(&k, &made.bodies) {
                    Some(why) => Err(format!("{op:?}: {why}")),
                    None => Ok(measured(&k, &made.bodies)),
                }
            };
        let all = (|| {
            Ok::<_, String>([
                op(BoolOp::Union, a, b)?,
                op(BoolOp::Intersect, a, b)?,
                op(BoolOp::Subtract, a, b)?,
                op(BoolOp::Subtract, b, a)?,
            ])
        })();
        let [join, both, less, rest] = match all {
            Ok(all) => all,
            Err(why) => return Some(format!("{why}\n  A: {said_a}\n  B: {said_b}")),
        };
        let wrong = [
            ("union + common volume", join.0 + both.0, va + vb),
            ("union + common area", join.1 + both.1, sa + sb),
            ("A − B + common volume", less.0 + both.0, va),
            ("B − A + common volume", rest.0 + both.0, vb),
            ("A − B + B − A area", less.1 + rest.1, sa + sb),
        ]
        .iter()
        .filter(|(_, got, want)| off(*got, *want))
        .map(|(what, got, want)| format!("{what}: {got} against {want} ({:e})", got / want - 1.0))
        .collect::<Vec<_>>();
        (!wrong.is_empty()).then(|| format!("{}\n  A: {said_a}\n  B: {said_b}", wrong.join("; ")))
    });
}

/// `made` turned by the matrix of `columns` and moved by `shift`, as [`placed`] prints its cases.
fn placed_as(
    k: &mut NativeKernel,
    made: Primitive,
    columns: [[f64; 3]; 3],
    shift: [f64; 3],
) -> BodyId {
    let body = k.primitive(&made).unwrap().bodies[0];
    k.transform_affine(body, Matrix3::from(columns), Vector3::from(shift))
        .unwrap()
        .bodies[0]
}

/// The union and the common part of `a` and `b` are valid solids whose volumes and areas sum to
/// the two's.
fn union_and_common_sum(k: &mut NativeKernel, a: BodyId, b: BodyId) {
    let (va, sa) = measured(k, &[a]);
    let (vb, sb) = measured(k, &[b]);
    let mut op = |op: BoolOp| {
        let made = k
            .boolean(op, a, &[b])
            .unwrap_or_else(|e| panic!("{op:?}: {e}"));
        assert_eq!(meta_common::invalid(k, &made.bodies), None, "{op:?}");
        measured(k, &made.bodies)
    };
    let (join, both) = (op(BoolOp::Union), op(BoolOp::Intersect));
    assert!(!off(join.0 + both.0, va + vb), "volume {join:?} {both:?}");
    assert!(!off(join.1 + both.1, sa + sb), "area {join:?} {both:?}");
}

/// A cylinder passing a cone's apex 0.002 mm off (seed 2's case 278 of 500): their curve
/// turns within that gap, beyond the cone's small end.
#[test]
fn cylinder_past_a_cone_apex() {
    let z = |h: f64| Point3::new(0.0, 0.0, -h / 2.0);
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cylinder(
            z(8.760267040293092),
            Vector3::z(),
            2.26709183397418,
            8.760267040293092,
        ),
        [
            [
                0.9940887950194681,
                0.1082440432682922,
                -0.008408014847394799,
            ],
            [
                -0.10844686368715253,
                0.9862893822327322,
                -0.12438863393170499,
            ],
            [
                -0.005171592903746562,
                0.12456517005932133,
                0.9921979505294951,
            ],
        ],
        [0.4288783590457941, -0.765632619709634, 1.034168096788083],
    );
    let b = placed_as(
        &mut k,
        Primitive::cone(
            z(7.169373840721184),
            Vector3::z(),
            2.546913796040145,
            0.23441003939608196,
            7.169373840721184,
        ),
        [
            [0.946154168706689, 0.2882170720667809, 0.14738795204563498],
            [
                -0.2907720901834406,
                0.9567823130399751,
                -0.004381440884966333,
            ],
            [
                -0.14228099173574627,
                -0.03871078432591314,
                0.9890690544990097,
            ],
        ],
        [-0.9718867948279251, 1.0872839820284863, 1.4295728279576352],
    );
    union_and_common_sum(&mut k, a, b);
}

/// A cone whose apex lies 0.002 mm off another (seed 1's case 77 of 500): their curve turns
/// there, where the first's rulings come together.
#[test]
fn cone_past_its_own_apex() {
    let z = |h: f64| Point3::new(0.0, 0.0, -h / 2.0);
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cone(
            z(8.014675129844992),
            Vector3::z(),
            2.5092431691269743,
            0.0427221965717246,
            8.014675129844992,
        ),
        [
            [
                -0.21840214797983204,
                0.15316896181623318,
                -0.963763337595871,
            ],
            [-0.8383352879345726, 0.4760575416633366, 0.265637275300583],
            [0.4994941909186259, 0.8659725666333765, 0.024434956045580325],
        ],
        [0.3127510055534004, 1.3912234405794837, -0.9260887152798593],
    );
    let b = placed_as(
        &mut k,
        Primitive::cone(
            z(9.137483272872286),
            Vector3::z(),
            2.9210561402949793,
            1.598291392396791,
            9.137483272872286,
        ),
        [
            [0.276630655003158, 0.11691628353274902, 0.9538375455796515],
            [
                -0.9608556200039811,
                0.017920869505397702,
                0.2764693833735223,
            ],
            [
                0.015230174630941395,
                -0.9929800728519482,
                0.11729712997192515,
            ],
        ],
        [-0.25711122117261587, -0.20505417693951, 1.1296821432815363],
    );
    union_and_common_sum(&mut k, a, b);
}

/// A torus and a cone whose one curve comes back within 0.17 mm of itself (seed 1's case 378
/// of 500): a march stepping 0.4 mm crossed to the stretch alongside.
#[test]
fn torus_and_cone_curve_passing_itself() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            4.874322936926728,
            1.930001580069962,
        ),
        [
            [
                -0.07050828193113964,
                0.17626698160623377,
                -0.9818138995627158,
            ],
            [-0.837969272199352, 0.5234899915929998, 0.1541613685449421],
            [0.5411433091416794, 0.8335995320880338, 0.11079593437398322],
        ],
        [-0.6409106757666081, -0.9617469669270838, 0.6438920846635727],
    );
    let b = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -4.945479121970404),
            Vector3::z(),
            3.9507231769279385,
            1.6132297492914354,
            9.890958243940808,
        ),
        [
            [
                -0.003203372119330583,
                0.9996590636708259,
                0.025913217242027664,
            ],
            [
                -0.6251644122425132,
                0.018223152072024296,
                -0.7802803178307349,
            ],
            [
                -0.7804865124219239,
                -0.018699549441826224,
                0.6248928954453993,
            ],
        ],
        [1.1744239389875029, 0.9618116553202332, -1.0714208891687136],
    );
    union_and_common_sum(&mut k, a, b);
}

/// [`cylinder_past_a_cone_apex`] with the cone whole and the cylinder longer, so the curve's
/// turn by the apex lies on both faces.
#[test]
fn cylinder_past_a_whole_cones_apex() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cylinder(
            Point3::new(0.0, 0.0, -4.380133520146546),
            Vector3::z(),
            2.26709183397418,
            11.0,
        ),
        [
            [
                0.9940887950194681,
                0.1082440432682922,
                -0.008408014847394799,
            ],
            [
                -0.10844686368715253,
                0.9862893822327322,
                -0.12438863393170499,
            ],
            [
                -0.005171592903746562,
                0.12456517005932133,
                0.9921979505294951,
            ],
        ],
        [0.4288783590457941, -0.765632619709634, 1.034168096788083],
    );
    let b = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -3.584686920360592),
            Vector3::z(),
            2.546913796040145,
            0.0,
            7.8961070188274824,
        ),
        [
            [0.946154168706689, 0.2882170720667809, 0.14738795204563498],
            [
                -0.2907720901834406,
                0.9567823130399751,
                -0.004381440884966333,
            ],
            [
                -0.14228099173574627,
                -0.03871078432591314,
                0.9890690544990097,
            ],
        ],
        [-0.9718867948279251, 1.0872839820284863, 1.4295728279576352],
    );
    union_and_common_sum(&mut k, a, b);
}

/// A boolean's bodies' volume and area, nothing for an empty result; an invalid body is an
/// error.
fn op(
    k: &mut NativeKernel,
    op: BoolOp,
    x: BodyId,
    y: BodyId,
) -> std::result::Result<(Vec<BodyId>, (f64, f64)), String> {
    let made = match k.boolean(op, x, &[y]) {
        Err(KernelError::EmptyResult(_)) => return Ok((vec![], (0.0, 0.0))),
        made => made.map_err(|e| format!("{op:?}: {e}"))?,
    };
    match meta_common::invalid(k, &made.bodies) {
        Some(why) => Err(format!("{op:?}: {why}")),
        None => {
            let m = measured(k, &made.bodies);
            Ok((made.bodies, m))
        }
    }
}

#[test]
fn three_solids_keep_inclusion_and_exclusion() {
    run("three solids", |r| {
        let mut k = NativeKernel::new();
        let placed: Vec<(BodyId, String)> = (0..3).map(|_| placed(&mut k, r)).collect();
        let said = placed
            .iter()
            .map(|(_, s)| format!("\n  {s}"))
            .collect::<String>();
        let [a, b, c] = [placed[0].0, placed[1].0, placed[2].0];
        let all = (|| {
            let v = |k: &NativeKernel, x: BodyId| measured(k, &[x]).0;
            let singles = v(&k, a) + v(&k, b) + v(&k, c);
            let (ab, vab) = op(&mut k, BoolOp::Intersect, a, b)?;
            let vac = op(&mut k, BoolOp::Intersect, a, c)?.1;
            let vbc = op(&mut k, BoolOp::Intersect, b, c)?.1;
            // (A common part in several pieces, or a union in several, isn't taken further.)
            let abc = match ab[..] {
                [] => 0.0,
                [ab] => op(&mut k, BoolOp::Intersect, ab, c)?.1.0,
                _ => return Ok(None),
            };
            let (join, _) = op(&mut k, BoolOp::Union, a, b)?;
            let [join] = join[..] else {
                return Ok(None);
            };
            let all = op(&mut k, BoolOp::Union, join, c)?.1;
            Ok::<_, String>(Some((all.0, singles - vab.0 - vac.0 - vbc.0 + abc)))
        })();
        match all {
            Err(why) => Some(format!("{why}{said}")),
            Ok(Some((got, want))) if off(got, want) => Some(format!(
                "the union's volume {got} against {want} ({:e}){said}",
                got / want - 1.0
            )),
            Ok(_) => None,
        }
    });
}

#[test]
fn a_plane_cuts_a_solid_into_its_volume_and_its_area_with_the_cut_twice() {
    run("plane cuts", |r| {
        let mut k = NativeKernel::new();
        let (a, said) = placed(&mut k, r);
        let n = Vector3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(0.2, 1.0)).normalize();
        let at = Point3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0));
        // The half space past the plane, as a block standing on it.
        let half = k
            .primitive(&Primitive::block(
                Point3::new(-60.0, -60.0, 0.0),
                Point3::new(60.0, 60.0, 120.0),
            ))
            .unwrap()
            .bodies[0];
        let turn = Rotation3::rotation_between(&Vector3::z(), &n).unwrap();
        let half = k
            .transform_affine(half, *turn.matrix(), at.coords)
            .unwrap()
            .bodies[0];
        let whole = measured(&k, &[a]);
        let all = (|| {
            let past = op(&mut k, BoolOp::Intersect, a, half)?.1;
            let before = op(&mut k, BoolOp::Subtract, a, half)?.1;
            let cut = k
                .section_area(a, at, n)
                .map_err(|e| format!("the section: {e}"))?;
            Ok::<_, String>((past, before, cut))
        })();
        let (past, before, cut) = match all {
            Ok(all) => all,
            Err(why) => return Some(format!("{why}\n  {said}\n  cut at {at:?} square to {n:?}")),
        };
        let wrong = [
            ("volume", past.0 + before.0, whole.0),
            ("area", past.1 + before.1, whole.1 + 2.0 * cut),
        ]
        .iter()
        .filter(|(_, got, want)| off(*got, *want))
        .map(|(what, got, want)| format!("{what}: {got} against {want} ({:e})", got / want - 1.0))
        .collect::<Vec<_>>();
        (!wrong.is_empty()).then(|| {
            format!(
                "{}\n  {said}\n  cut at {at:?} square to {n:?}",
                wrong.join("; ")
            )
        })
    });
}

/// A plane's two halves of `a` are valid solids whose volumes sum to its and whose areas sum to
/// its and the section's twice; the section's area is returned.
fn halves_sum(k: &mut NativeKernel, a: BodyId, at: [f64; 3], n: [f64; 3]) -> f64 {
    let (at, n) = (Point3::from(at), Vector3::from(n));
    let half = k
        .primitive(&Primitive::block(
            Point3::new(-60.0, -60.0, 0.0),
            Point3::new(60.0, 60.0, 120.0),
        ))
        .unwrap()
        .bodies[0];
    let turn = Rotation3::rotation_between(&Vector3::z(), &n).unwrap();
    let half = k
        .transform_affine(half, *turn.matrix(), at.coords)
        .unwrap()
        .bodies[0];
    let whole = measured(k, &[a]);
    let past = op(k, BoolOp::Intersect, a, half).unwrap().1;
    let before = op(k, BoolOp::Subtract, a, half).unwrap().1;
    let cut = k.section_area(a, at, n).unwrap();
    assert!(
        !off(past.0 + before.0, whole.0),
        "volume {past:?} {before:?} of {whole:?}"
    );
    assert!(
        !off(past.1 + before.1, whole.1 + 2.0 * cut),
        "area {past:?} {before:?} of {whole:?} cut {cut}"
    );
    cut
}

/// A cone cut by a plane in a hyperbola whose rational pieces' weights fall to a fifteenth
/// toward its asymptotes (seed 2's case 213 of 400): the cut's area, 15.0027177666688 by the
/// polygon of 2e7 points along it, was integrated 7.7e-4 short with 16 points a piece.
#[test]
fn plane_cuts_a_cone_toward_its_asymptote() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -2.0599224061759083),
            Vector3::z(),
            3.7291105021898585,
            0.2155202909560361,
            4.1198448123518165,
        ),
        [
            [0.7153344847509598, 0.30387055537437546, -0.6292529384139158],
            [
                -0.631310823393585,
                -0.10501595602257635,
                -0.7683868122545948,
            ],
            [-0.2995717262897024, 0.9469077751064953, 0.11671523572642381],
        ],
        [
            -0.36635921690434103,
            -1.1347372040614028,
            0.18674683356457544,
        ],
    );
    let cut = halves_sum(
        &mut k,
        a,
        [0.3272614098358462, 0.6920131862736945, 0.5959533210959898],
        [-0.3128171262027648, -0.5529232972615602, 0.7722831559082768],
    );
    assert!(!off(cut, 15.002717766668782), "the cut's area {cut}");
}

/// A cone and a block (seed 7's case 209 of 500): the block's faces cut the cone in
/// hyperbolas, as in [`plane_cuts_a_cone_toward_its_asymptote`].
#[test]
fn block_cuts_a_cone_toward_its_asymptotes() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -2.0723846834923663),
            Vector3::z(),
            3.3806494102235765,
            0.15289796900872088,
            4.1447693669847325,
        ),
        [
            [0.6307149024881207, 0.27447143432703414, 0.7258540786672352],
            [
                -0.7642336497833734,
                0.057326973464091054,
                0.6423866021736687,
            ],
            [
                0.13470575458451778,
                -0.9598849148996497,
                0.24591728249537007,
            ],
        ],
        [-0.16264159812618173, -1.296129828855158, 1.2300498284544386],
    );
    let b = placed_as(
        &mut k,
        Primitive::block(
            Point3::new(
                -3.1464660420930057,
                -3.3290180972101293,
                -3.9784657696257177,
            ),
            Point3::new(3.1464660420930057, 3.3290180972101293, 3.9784657696257177),
        ),
        [
            [
                -0.14705026528720622,
                -0.2887669173075548,
                0.9460390514918791,
            ],
            [
                -0.9876510502322675,
                0.09513130941709486,
                -0.12448066895581883,
            ],
            [
                -0.05405203468937464,
                -0.9526613781597746,
                -0.29919003343804385,
            ],
        ],
        [1.3095287355264702, 0.41551474388534126, -0.2151425540242502],
    );
    union_and_common_sum(&mut k, a, b);
}

/// A torus and a ball whose fitted curve crosses the ball's seam three times (seed 6's case
/// 423 of 500): the ball's face was integrated along the curve itself, which ends 1e-9 off
/// the loop's corners on the seam, and the torus less the ball and their common part came to
/// 1.6e-7 mm³ over the torus.
#[test]
fn torus_less_a_ball_and_their_common_part_sum() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            4.919518239698657,
            1.254260277812309,
        ),
        [
            [0.417291687732187, 0.514871807886311, 0.7488488958351376],
            [-0.9020480731865443, 0.3347284253608679, 0.27251817355155755],
            [
                -0.11034908703775415,
                -0.7892172721749795,
                0.6041185117926935,
            ],
        ],
        [
            -0.47876299331768535,
            -0.9357897405927398,
            -0.4598731497795554,
        ],
    );
    let b = placed_as(
        &mut k,
        Primitive::ball(Point3::origin(), 4.377548778942804),
        [
            [0.8327358319181825, 0.5296289454933141, -0.16138219956108238],
            [-0.49736845030419735, 0.5875105553623227, -0.638322780401778],
            [-0.24326047537882925, 0.6118206660725801, 0.7526618189366128],
        ],
        [
            -0.33925513665729135,
            -1.4781409584677399,
            0.6927162982686919,
        ],
    );
    union_and_common_sum(&mut k, a, b);
    let (va, vb) = (measured(&k, &[a]).0, measured(&k, &[b]).0);
    let both = op(&mut k, BoolOp::Intersect, a, b).unwrap().1.0;
    let a_less = op(&mut k, BoolOp::Subtract, a, b).unwrap().1.0;
    let b_less = op(&mut k, BoolOp::Subtract, b, a).unwrap().1.0;
    assert!(!off(a_less + both, va), "{a_less} + {both} against {va}");
    assert!(!off(b_less + both, vb), "{b_less} + {both} against {vb}");
}

/// A torus and a cylinder whose curve crosses the torus's seam twice 0.11 mm apart at 0.016
/// rad to it (seed 10's case 419 of 500): the closed curve's start, solved for from the step
/// holding one crossing, landed on the other, a step on, and the curve doubled back there.
#[test]
fn cylinder_curve_grazing_a_torus_seam() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            3.623121652246339,
            1.722893816787832,
        ),
        [
            [
                0.30069052408555386,
                0.9513073074545262,
                -0.06782046526509788,
            ],
            [-0.5341481068103773, 0.2268925295970852, 0.8143743488125872],
            [0.7901082259513849, -0.20864847662193758, 0.5763634309073573],
        ],
        [-1.3040111947906128, -1.1151196527418556, 0.6100164173578282],
    );
    let b = placed_as(
        &mut k,
        Primitive::cylinder(
            Point3::new(0.0, 0.0, -4.760768842433475),
            Vector3::z(),
            3.2077157521643214,
            9.52153768486695,
        ),
        [
            [
                0.34985045184243463,
                0.9292368834158158,
                -0.11884223090007251,
            ],
            [
                -0.030967265314576997,
                0.13826099035113998,
                0.989911575357142,
            ],
            [0.936293591681894, -0.3426407930278935, 0.07714659505535706],
        ],
        [
            -1.0674125708699953,
            -0.5106934436619999,
            -0.7492410325520106,
        ],
    );
    union_and_common_sum(&mut k, a, b);
}

/// A torus and a cone meeting in two closed curves that pass 0.07 mm from each other (seed
/// 6's case 310 of 500): a march stepping 0.2 mm went straight on from the one to the other
/// and round that for ever.
#[test]
fn torus_and_cone_curves_passing_each_other() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            3.1127961264956374,
            1.6892657067419503,
        ),
        [
            [0.3999854474612381, 0.5785874122419494, -0.7108081655512952],
            [0.037615680215430214, 0.7645331931999374, 0.6434858639453067],
            [0.9157492573959116, -0.2841225138750389, 0.28403819230547966],
        ],
        [-0.8491570778990163, 0.2946901084699216, -0.5224552016516498],
    );
    let b = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -3.5028808920030934),
            Vector3::z(),
            2.434085047339336,
            1.8664113734079804,
            7.005761784006187,
        ),
        [
            [
                0.9939570401216093,
                0.07742633955667984,
                -0.07781108105882516,
            ],
            [
                -0.08676391122449921,
                0.9883771762685598,
                -0.12483020924606195,
            ],
            [0.06724155041130865, 0.1308270590292471, 0.9891222646993856],
        ],
        [-1.4815691249985738, 1.0539306042384764, -1.1735854345248118],
    );
    union_and_common_sum(&mut k, a, b);
}

/// A cone and a torus whose union keeps a band of the torus with a hole in it (seed 5's case
/// 380 of 500): the band's pieces merged, the hole stayed two turns from the band's new loop.
#[test]
fn torus_band_merged_round_its_hole() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -2.5190207635351425),
            Vector3::z(),
            3.9390432711491945,
            1.631817281903928,
            5.038041527070285,
        ),
        [
            [
                0.08179714923467685,
                -0.3608792546771023,
                -0.9290185089226044,
            ],
            [
                -0.9346558795985356,
                -0.3513971211103209,
                0.05420747187672875,
            ],
            [-0.34601678154241, 0.8638785949536414, -0.3660411999651876],
        ],
        [0.2264809851488936, 1.0390805610626908, -1.169000558341257],
    );
    let b = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            3.4194677824842152,
            1.8723158696632507,
        ),
        [
            [0.7810682046642919, 0.1578355217742873, -0.6041691880001319],
            [
                -0.5288341422014227,
                -0.3473123890642986,
                -0.7744085190934659,
            ],
            [-0.3320646167609335, 0.9243711659656461, -0.1878058514176985],
        ],
        [0.8988003003413869, 0.3249970406293312, 0.6427304203721542],
    );
    union_and_common_sum(&mut k, a, b);
    let join = k.boolean(BoolOp::Union, a, &[b]).unwrap().bodies[0];
    let tori = k
        .get(join)
        .unwrap()
        .faces
        .iter()
        .filter(|f| matches!(f.surf.kind(), SurfaceKind::Torus))
        .count();
    assert_eq!(tori, 1);
}

/// A ball with a cone through it joined to a block (seed 2's case 8 of 400, three solids): the
/// ball's pieces merge round a boundary that meets one meridian three times, and the new seam
/// ran from the lowest meeting through the highest.
#[test]
fn ball_merged_with_its_seam_clear_of_its_boundary() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -2.1783971424474786),
            Vector3::z(),
            2.004486536825365,
            1.623303686841847,
            4.356794284894957,
        ),
        [
            [0.8338747637396855, 0.49245160063863447, 0.24928758377931845],
            [
                -0.14566071569500194,
                0.6319716987281656,
                -0.7611798262630562,
            ],
            [-0.5323869216099355, 0.5984172399213477, 0.5987161035612895],
        ],
        [0.20996271575310965, 0.7898310534180788, 0.7550137295021364],
    );
    let b = placed_as(
        &mut k,
        Primitive::ball(Point3::origin(), 4.333843671050006),
        [
            [-0.12336434696611692, 0.9173203385680753, 0.3785559857497638],
            [
                -0.3237297195555456,
                -0.39780182217952287,
                0.8584595383284754,
            ],
            [0.9380726552746921, -0.01664652276011752, 0.3460384179623492],
        ],
        [
            0.026517997396163784,
            -0.5474911473713865,
            -0.19431999831361568,
        ],
    );
    let c = placed_as(
        &mut k,
        Primitive::block(
            Point3::new(-2.890857399635862, -3.8556287558956646, -3.7291036075429145),
            Point3::new(2.890857399635862, 3.8556287558956646, 3.7291036075429145),
        ),
        [
            [0.8069809438928286, 0.2980486682144652, 0.509851691739297],
            [-0.581578349429262, 0.5511912807679459, 0.5982932353624991],
            [-0.10270530496997057, -0.779329945132981, 0.6181395125293725],
        ],
        [
            -0.5780515434143646,
            -1.2126000295809636,
            -0.7128505527141968,
        ],
    );
    let join = k.boolean(BoolOp::Union, a, &[b]).unwrap().bodies[0];
    union_and_common_sum(&mut k, join, c);
}

/// Three cylinders joined (seed 1's case 396 of 400, three solids): the first two's merged side
/// reaches past its seam's line below the seam, and a cut from the seam was laid there, a
/// turn from its other end.
#[test]
fn cut_from_a_seam_on_a_face_reaching_past_it() {
    let mut k = NativeKernel::new();
    let mut put = |base: f64, radius: f64, height: f64, turned, moved| {
        placed_as(
            &mut k,
            Primitive::cylinder(Point3::new(0.0, 0.0, base), Vector3::z(), radius, height),
            turned,
            moved,
        )
    };
    let a = put(
        -3.5627160247580707,
        2.070793546797627,
        7.125432049516141,
        [
            [
                -0.4997351725662934,
                -0.050494559383233606,
                -0.8647051848883698,
            ],
            [-0.753518609308043, -0.4669846858115181, 0.4627472405579425],
            [
                -0.42717029710246646,
                0.8828225204933382,
                0.19532008238575832,
            ],
        ],
        [-1.422192092066075, 0.1163357921457786, 0.626660751892588],
    );
    let b = put(
        -2.591064699452034,
        2.085441336499655,
        5.182129398904068,
        [
            [
                0.44034827710878194,
                -0.0406976764849688,
                -0.8969041721254574,
            ],
            [
                -0.2911667888762084,
                -0.9514546330783434,
                -0.09977966851654878,
            ],
            [
                -0.8493028293269984,
                0.30508651284919114,
                -0.43082122020006813,
            ],
        ],
        [-0.8269912721791934, -0.7637867614093627, 1.002646108782986],
    );
    let c = put(
        -3.008136515089494,
        2.539032050256022,
        6.016273030178988,
        [
            [0.9503574020622958, 0.29825082623389293, 0.08869753658475407],
            [
                -0.26897759284549744,
                0.9307473173402604,
                -0.24771048789050196,
            ],
            [
                -0.15643485191109238,
                0.21155584585330864,
                0.9647653917885144,
            ],
        ],
        [-1.115196360540153, 0.4343564060944338, 0.4295513555153876],
    );
    let join = k.boolean(BoolOp::Union, a, &[b]).unwrap().bodies[0];
    union_and_common_sum(&mut k, join, c);
}

/// The prism's faces with these normals' z: its sides (0), its top (1) or its bottom (−1).
fn faces_facing(k: &NativeKernel, body: BodyId, z: f64) -> Vec<FaceId> {
    k.faces(body)
        .unwrap()
        .iter()
        .filter(|f| f.plane.is_some_and(|p| (p.normal.z - z).abs() < 0.5))
        .map(|f| f.id)
        .collect()
}

fn upright_edges(k: &NativeKernel, body: BodyId, h: f64) -> Vec<EdgeId> {
    k.edges(body)
        .unwrap()
        .iter()
        .filter(|e| (e.end.z - e.start.z).abs() > h / 2.0)
        .map(|e| e.id)
        .collect()
}

#[test]
fn a_prism_with_its_sides_drafted_is_its_polygons_offsets_stacked() {
    run("drafted prisms", |r| {
        let p = convex(r, [0.0, 0.0]);
        let h = r.range(3.0, 12.0);
        // In by less than any edge can vanish at by the top, or out.
        let most = (widest_round(&p) * 0.6 / h).min(0.36);
        let t = if r.below(3) == 0 {
            -r.range(0.02, 0.3)
        } else {
            most * r.range(0.1, 1.0)
        };
        let (a, around, tans) = measures(&p);
        let top = a - around * t * h + tans * (t * h).powi(2);
        let want = (
            a * h - around * t * h * h / 2.0 + tans * t * t * h.powi(3) / 3.0,
            a + top + (around * h - tans * t * h * h) * (1.0 + t * t).sqrt(),
        );
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let spec = DraftSpec {
            faces: faces_facing(&k, body, 0.0),
            angle: t.atan(),
            pull: Vector3::z_axis(),
            neutral: Point3::origin(),
            neutral_normal: None,
            tangent_propagation: false,
        };
        let made = k.draft(body, &spec);
        compare(
            &k,
            made,
            want,
            &format!("{} corners, h {h}, slope {t}", p.len()),
        )
    });
}

#[test]
fn a_prism_with_its_upright_edges_chamfered_loses_a_triangle_a_corner() {
    run("chamfered prisms", |r| {
        let p = convex(r, [0.0, 0.0]);
        let n = p.len();
        let h = r.range(2.0, 12.0);
        let shortest = (0..n)
            .map(|i| (p[(i + 1) % n] - p[i]).norm())
            .fold(f64::INFINITY, f64::min);
        let d = shortest * r.range(0.05, 0.45);
        let (mut a, mut around, _) = measures(&p);
        for i in 0..n {
            let (x, y, z) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let inside = PI - (y - x).angle(&(z - y));
            a -= d * d * inside.sin() / 2.0;
            around += 2.0 * d * (inside / 2.0).sin() - 2.0 * d;
        }
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let edges = upright_edges(&k, body, h);
        let made = k.chamfer(body, &edges, ChamferSpec::EqualDistance(d));
        let want = (a * h, 2.0 * a + around * h);
        compare(&k, made, want, &format!("{n} corners, h {h}, d {d}"))
    });
}

#[test]
fn a_prism_shelled_open_at_its_top_is_less_its_inset_to_the_floor() {
    run("shelled prisms", |r| {
        let p = convex(r, [0.0, 0.0]);
        let h = r.range(4.0, 12.0);
        let t = (widest_round(&p).min(h) * r.range(0.1, 0.6)).min(1.5);
        let (a, around, tans) = measures(&p);
        let (a2, around2) = (a - around * t + t * t * tans, around - 2.0 * t * tans);
        // Outside: the bottom and the sides; the rim; inside: the floor and the walls.
        let want = (
            a * h - a2 * (h - t),
            a + around * h + (a - a2) + a2 + around2 * (h - t),
        );
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let top = faces_facing(&k, body, 1.0);
        let made = k.shell(body, &top, t);
        compare(
            &k,
            made,
            want,
            &format!("{} corners, h {h}, wall {t}", p.len()),
        )
    });
}

#[test]
fn a_prisms_rounds_deleted_leave_the_prism() {
    run("rounds deleted", |r| {
        let p = convex(r, [0.0, 0.0]);
        let h = r.range(2.0, 12.0);
        let rho = widest_round(&p) * r.range(0.1, 0.6);
        let (a, around, _) = measures(&p);
        let mut k = NativeKernel::new();
        let body = prism(&mut k, &p, h);
        let edges = upright_edges(&k, body, h);
        let about = format!("{} corners, h {h}, rho {rho}", p.len());
        let round = match k.fillet(body, &edges, rho) {
            Ok(round) => round.bodies[0],
            Err(e) => return Some(format!("{about}: the rounds: {e}")),
        };
        let rounds: Vec<FaceId> = k
            .faces(round)
            .unwrap()
            .iter()
            .filter(|f| f.kind == SurfaceKind::Cylinder)
            .map(|f| f.id)
            .collect();
        let made = k.delete_faces(round, &rounds);
        compare(&k, made, (a * h, 2.0 * a + around * h), &about)
    });
}

#[test]
fn a_boolean_at_another_size_and_place_is_the_same_boolean() {
    run("booleans at other sizes", |r| {
        let mut k = NativeKernel::new();
        let ((a, said_a), (b, said_b)) = (placed(&mut k, r), placed(&mut k, r));
        // From a hundredth to a hundred times the size, up to a hundred sizes away.
        let scale = 10f64.powf(r.range(-2.0, 2.0));
        let shift = Vector3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0))
            * (100.0 * scale);
        let said = format!("\n  A: {said_a}\n  B: {said_b}\n  at {scale} times, moved {shift:?}");
        let mut moved = |x: BodyId| {
            k.transform_affine(x, Matrix3::identity() * scale, shift)
                .unwrap()
                .bodies[0]
        };
        let (a2, b2) = (moved(a), moved(b));
        let which = [BoolOp::Union, BoolOp::Intersect, BoolOp::Subtract][r.below(3)];
        let both =
            (|| Ok::<_, String>((op(&mut k, which, a, b)?.1, op(&mut k, which, a2, b2)?.1)))();
        let (here, there) = match both {
            Ok(both) => both,
            Err(why) => return Some(format!("{why}{said}")),
        };
        let wrong = [
            ("volume", there.0, here.0 * scale.powi(3)),
            ("area", there.1, here.1 * scale * scale),
        ]
        .iter()
        .filter(|(_, got, want)| (got - want).abs() > REL * want.abs())
        .map(|(what, got, want)| format!("{what}: {got} against {want} ({:e})", got / want - 1.0))
        .collect::<Vec<_>>();
        (!wrong.is_empty()).then(|| format!("{which:?}: {}{said}", wrong.join("; ")))
    });
}

/// The boolean of `a` and `b` made again at `scale` times their size has its volume by the
/// scale's cube and its area by its square.
fn same_at_size(k: &mut NativeKernel, which: BoolOp, a: BodyId, b: BodyId, scale: f64) {
    let mut sized = |x: BodyId| {
        k.transform_affine(x, Matrix3::identity() * scale, Vector3::zeros())
            .unwrap()
            .bodies[0]
    };
    let (a2, b2) = (sized(a), sized(b));
    let here = op(k, which, a, b).unwrap().1;
    let there = op(k, which, a2, b2).unwrap().1;
    let (volume, area) = (here.0 * scale.powi(3), here.1 * scale * scale);
    assert!(
        (there.0 - volume).abs() <= REL * volume,
        "volume {} against {volume} ({:e})",
        there.0,
        there.0 / volume - 1.0
    );
    assert!(
        (there.1 - area).abs() <= REL * area,
        "area {} against {area} ({:e})",
        there.1,
        there.1 / area - 1.0
    );
}

/// A ball and a torus 0.3 mm across (seed 1's case 62 of 400): their curve, 0.14 mm long, was
/// fitted to 1e-9 mm whatever its size, and their common part's volume came out 1.5e-8 off.
#[test]
fn small_ball_and_torus_curve_fitted_to_its_size() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::ball(Point3::origin(), 2.333027067924303),
        [
            [-0.4946520208964725, 0.43397606063914634, 0.7529835038134394],
            [
                -0.7129553026854256,
                0.29284116057175186,
                -0.6371332600388422,
            ],
            [
                -0.49700514544194513,
                -0.8520028365370138,
                0.16455106179272594,
            ],
        ],
        [
            0.9342612787919236,
            -0.08913338059854681,
            -0.5499615918844434,
        ],
    );
    let b = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            4.748032587866234,
            1.625095276983297,
        ),
        [
            [0.07023536358560079, -0.3049043207254501, 0.9497896340268988],
            [
                -0.9973757369865464,
                -0.0382333319758521,
                0.06148049769290814,
            ],
            [
                0.017567952998054692,
                -0.9516152413286454,
                -0.30678950356634116,
            ],
        ],
        [
            0.1947417669812388,
            -1.3316737288241038,
            -0.24665351775950972,
        ],
    );
    same_at_size(&mut k, BoolOp::Intersect, a, b, 0.03);
}

/// A cone less a block 0.3 mm across (seed 2's case 28 of 400): the block's faces cut the cone
/// in conics whose p-curves on it were fitted to 1e-9 mm whatever their size, and the rest's
/// volume came out 3.3e-9 off.
#[test]
fn small_cone_and_block_p_curves_fitted_to_their_size() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -4.653056164451185),
            Vector3::z(),
            2.440506161367216,
            1.091291402389517,
            9.30611232890237,
        ),
        [
            [0.9822103439639074, 0.15162365251553428, 0.11078406116473256],
            [-0.1337771605532866, 0.9789991921992098, -0.1538318984723093],
            [-0.1317820607085914, 0.13627490477392826, 0.9818669150166197],
        ],
        [
            -0.45656726278196835,
            1.1495822085510508,
            -0.5718417938321104,
        ],
    );
    let half = Vector3::new(4.394581387558126, 3.397705124082343, 4.783355655337998);
    let b = placed_as(
        &mut k,
        Primitive::block(Point3::origin() - half, Point3::origin() + half),
        [
            [0.18718340687148505, 0.4909811631295774, -0.8508230542503601],
            [-0.7377859300955149, 0.6421159155315758, 0.2082284139452205],
            [0.6485632533107932, 0.5887483744970964, 0.48243243877453607],
        ],
        [0.547108420389347, 1.3181555861463208, 0.05216315944514838],
    );
    same_at_size(&mut k, BoolOp::Subtract, a, b, 0.03);
}

/// A block and a cylinder 0.2 mm across, a face of the block 0.3 degrees off the cylinder's
/// axis (seed 2's case 182 of 400): the long ellipse they meet in was taken for its chords,
/// 6.5e-7 mm off it, and their union's volume came out 1.5e-6 off after a wider run.
#[test]
fn small_cylinder_cut_by_a_plane_nearly_along_it() {
    let mut k = NativeKernel::new();
    let half = Vector3::new(2.4835423786606623, 2.4566221916385995, 2.6359057658435887);
    let a = placed_as(
        &mut k,
        Primitive::block(Point3::origin() - half, Point3::origin() + half),
        [
            [0.5667441921465342, 0.8197097736466318, 0.08292712256167889],
            [
                -0.008427191552222713,
                -0.09487991736515813,
                0.9954530545049942,
            ],
            [
                0.8238507165201194,
                -0.5648660799419349,
                -0.04686479083829728,
            ],
        ],
        [1.3925348777503497, -0.2898175151298896, 0.8783939840133694],
    );
    let b = placed_as(
        &mut k,
        Primitive::cylinder(
            Point3::new(0.0, 0.0, -3.8746978988848415),
            Vector3::z(),
            2.4000359561223976,
            7.749395797769683,
        ),
        [
            [0.566704261463161, -0.2730383020775844, 0.7773650144160611],
            [
                -0.47775098932756344,
                -0.8775821031124464,
                0.04004553025332322,
            ],
            [0.6712676606511201, -0.394080877353019, -0.6277738365595108],
        ],
        [0.9646777532102475, -1.3061989819140811, -0.3173060623389321],
    );
    same_at_size(&mut k, BoolOp::Union, a, b, 0.02);
}

/// What a refusal says when the step asked for what its body has no room for, not for what
/// the kernel failed to build.
const DECLINED: [&str; 3] = [
    "tangent: nothing to blend",
    "larger than the edge's curve",
    "A degenerate edge or a seam",
];

/// One step of a generated history, as it is said in a failure.
type Step = (&'static str, String);

/// A history of features on a generated base, each fed the last one's body: rounds and
/// chamfers on edges picked at random, holes drilled and bosses joined at any angle, a
/// draft, a growth, a shell. `Err`: the step the kernel refused, with the history up to it.
fn history(
    k: &mut NativeKernel,
    r: &mut Rng,
) -> std::result::Result<(BodyId, Vec<Step>), Vec<Step>> {
    let p = convex(r, [0.0, 0.0]);
    let h = r.range(4.0, 10.0);
    let mut said: Vec<Step> = Vec::new();
    let mut body = if r.below(3) == 0 {
        let rho = r.range(0.3, 1.5);
        said.push(("base", format!("rounded outline {p:?} rho {rho} h {h}")));
        k.extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, rho)]),
            Extent::Blind(h),
        )
        .unwrap()
        .bodies[0]
    } else {
        said.push(("base", format!("prism {p:?} h {h}")));
        prism(k, &p, h)
    };
    let steps = 2 + r.below(4);
    for at in 0..steps {
        let edges = k.edges(body).unwrap();
        let some_edges = |r: &mut Rng| -> Vec<EdgeId> {
            let mut picked: Vec<EdgeId> = Vec::new();
            for _ in 0..1 + r.below(3) {
                let id = edges[r.below(edges.len())].id;
                if !picked.contains(&id) {
                    picked.push(id);
                }
            }
            picked
        };
        let hole = |r: &mut Rng| {
            let dir =
                Vector3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(0.2, 1.0)).normalize();
            let through = Point3::new(r.range(-2.0, 2.0), r.range(-2.0, 2.0), h / 2.0);
            (through - dir * 30.0, dir, r.range(0.5, 1.6))
        };
        let (what, about, made): (&'static str, String, Result<OpResult>) = match r.below(7) {
            0 | 1 => {
                let (picked, rho) = (some_edges(r), r.range(0.15, 0.6));
                (
                    "round",
                    format!("{picked:?} by {rho}"),
                    k.fillet(body, &picked, rho),
                )
            }
            2 => {
                let (picked, d) = (some_edges(r), r.range(0.15, 0.6));
                let made = k.chamfer(body, &picked, ChamferSpec::EqualDistance(d));
                ("chamfer", format!("{picked:?} by {d}"), made)
            }
            3 => {
                let (from, dir, radius) = hole(r);
                let tool = k
                    .primitive(&Primitive::cylinder(from, dir, radius, 60.0))
                    .unwrap()
                    .bodies[0];
                let made = k.boolean(BoolOp::Subtract, body, &[tool]);
                (
                    "hole",
                    format!("from {from:?} along {dir:?} radius {radius}"),
                    made,
                )
            }
            4 => {
                let (boss, about) = placed(k, r);
                ("boss", about, k.boolean(BoolOp::Union, body, &[boss]))
            }
            5 if at == 0 => {
                let angle = r.range(0.02, 0.12);
                let spec = DraftSpec {
                    faces: faces_facing(k, body, 0.0),
                    angle,
                    pull: Vector3::z_axis(),
                    neutral: Point3::origin(),
                    neutral_normal: None,
                    tangent_propagation: true,
                };
                ("draft", format!("sides by {angle}"), k.draft(body, &spec))
            }
            5 => {
                let d = r.range(0.1, 0.4);
                let spec = OffsetSpec {
                    distance: d,
                    faces: vec![],
                    sharp: r.below(2) == 0,
                };
                ("grow", format!("{spec:?}"), k.offset(body, &spec))
            }
            _ => {
                let flat: Vec<FaceId> = k
                    .faces(body)
                    .unwrap()
                    .iter()
                    .filter(|f| f.plane.is_some())
                    .map(|f| f.id)
                    .collect();
                let (open, t) = (flat[r.below(flat.len())], r.range(0.15, 0.4));
                (
                    "shell",
                    format!("open at {open:?} wall {t}"),
                    k.shell(body, &[open], t),
                )
            }
        };
        said.push((what, about));
        match made {
            Ok(made)
                if made.bodies.len() == 1 && meta_common::invalid(k, &made.bodies).is_none() =>
            {
                // (`CADRS_PROC_TRACE=1`: each feature's loosest entity before and after it.)
                if std::env::var_os("CADRS_PROC_TRACE").is_some() {
                    let (was, is) = (
                        k.max_tolerance(body).unwrap(),
                        k.max_tolerance(made.bodies[0]).unwrap(),
                    );
                    let loosened = is > 10.0 * was && is > cadrs_kernel::native::tol::point();
                    eprintln!("trace: step {at} {what} {was:e} -> {is:e} loosened={loosened}");
                }
                body = made.bodies[0];
            }
            Ok(made) => {
                let why = meta_common::invalid(k, &made.bodies)
                    .unwrap_or_else(|| format!("{} bodies", made.bodies.len()));
                said.push(("made", why));
                return Err(said);
            }
            // A step the kernel declines with a reason a person can act on is left out.
            Err(e) if DECLINED.iter().any(|d| e.to_string().contains(d)) => {
                said.push(("declined", e.to_string()));
            }
            Err(e) => {
                said.push(("refused", e.to_string()));
                return Err(said);
            }
        }
    }
    Ok((body, said))
}

fn told(said: &[Step]) -> String {
    said.iter()
        .map(|(what, about)| format!("\n  {what}: {about}"))
        .collect()
}

/// What any solid keeps, whatever made it: a plane cuts it into its volume, and its area with
/// the cut's twice; a second solid takes from it and shares with it its whole volume, and
/// their union's and common part's areas are both their areas.
fn kept(k: &mut NativeKernel, r: &mut Rng, x: BodyId) -> std::result::Result<Vec<String>, String> {
    let whole = measured(k, &[x]);
    let n = Vector3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(0.2, 1.0)).normalize();
    let at = Point3::new(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(1.0, 4.0));
    let half = k
        .primitive(&Primitive::block(
            Point3::new(-60.0, -60.0, 0.0),
            Point3::new(60.0, 60.0, 120.0),
        ))
        .unwrap()
        .bodies[0];
    let turn = Rotation3::rotation_between(&Vector3::z(), &n).unwrap();
    let half = k
        .transform_affine(half, *turn.matrix(), at.coords)
        .unwrap()
        .bodies[0];
    let past = op(k, BoolOp::Intersect, x, half)?.1;
    let before = op(k, BoolOp::Subtract, x, half)?.1;
    let cut = k
        .section_area(x, at, n)
        .map_err(|e| format!("the section: {e}"))?;
    let (b, said_b) = placed(k, r);
    let b = k
        .transform_affine(b, Matrix3::identity(), Vector3::new(0.0, 0.0, 3.0))
        .unwrap()
        .bodies[0];
    let other = measured(k, &[b]);
    let join = op(k, BoolOp::Union, x, b)?.1;
    let both = op(k, BoolOp::Intersect, x, b)?.1;
    let less = op(k, BoolOp::Subtract, x, b)?.1;
    Ok([
        ("the plane's halves' volume", past.0 + before.0, whole.0),
        (
            "the plane's halves' area",
            past.1 + before.1,
            whole.1 + 2.0 * cut,
        ),
        ("less + common volume", less.0 + both.0, whole.0),
        ("union + common volume", join.0 + both.0, whole.0 + other.0),
        ("union + common area", join.1 + both.1, whole.1 + other.1),
    ]
    .iter()
    .filter(|(_, got, want)| off(*got, *want))
    .map(|(what, got, want)| {
        format!(
            "{what}: {got} against {want} ({:e}); cut at {at:?} square to {n:?}; with {said_b}",
            got / want - 1.0
        )
    })
    .collect())
}

/// Histories of features one on another, and what their solid keeps. A refused step fails
/// the case as a wrong measure does: every size here is small beside the body's.
#[test]
#[ignore = "about one history in four still fails: the work list of the features' combinations"]
fn histories_of_features_keep_what_any_solid_keeps() {
    run("histories", |r| {
        let mut k = NativeKernel::new();
        let (body, said) = match history(&mut k, r) {
            Ok(made) => made,
            Err(said) => return Some(told(&said)),
        };
        match kept(&mut k, r, body) {
            Ok(wrong) if wrong.is_empty() => None,
            Ok(wrong) => Some(format!("{}{}", wrong.join("; "), told(&said))),
            Err(why) => Some(format!("{why}{}", told(&said))),
        }
    });
}

/// `x` is a valid solid that a plane cuts into its volume, and its area with the cut's twice.
fn sound(k: &mut NativeKernel, x: BodyId) {
    sound_at(k, x, [0.4, -0.3, 2.5], [0.3, -0.5, 0.6]);
}

/// [`sound`] for the plane through `at` square to `n`.
fn sound_at(k: &mut NativeKernel, x: BodyId, at: [f64; 3], n: [f64; 3]) {
    assert_eq!(meta_common::invalid(k, &[x]), None);
    let whole = measured(k, &[x]);
    let n = Vector3::from(n).normalize();
    let at = Point3::from(at);
    let half = k
        .primitive(&Primitive::block(
            Point3::new(-60.0, -60.0, 0.0),
            Point3::new(60.0, 60.0, 120.0),
        ))
        .unwrap()
        .bodies[0];
    let turn = Rotation3::rotation_between(&Vector3::z(), &n).unwrap();
    let half = k
        .transform_affine(half, *turn.matrix(), at.coords)
        .unwrap()
        .bodies[0];
    let past = op(k, BoolOp::Intersect, x, half).unwrap().1;
    let before = op(k, BoolOp::Subtract, x, half).unwrap().1;
    let cut = k.section_area(x, at, n).unwrap();
    assert!(
        !off(past.0 + before.0, whole.0),
        "volume {past:?} + {before:?} against {whole:?}"
    );
    assert!(
        !off(past.1 + before.1, whole.1 + 2.0 * cut),
        "area {past:?} + {before:?} against {whole:?} and the cut {cut}"
    );
}

fn drilled(
    k: &mut NativeKernel,
    body: BodyId,
    from: [f64; 3],
    dir: [f64; 3],
    radius: f64,
) -> BodyId {
    let tool = k
        .primitive(&Primitive::cylinder(
            Point3::from(from),
            Vector3::from(dir),
            radius,
            60.0,
        ))
        .unwrap()
        .bodies[0];
    k.boolean(BoolOp::Subtract, body, &[tool]).unwrap().bodies[0]
}

fn grown_by(k: &mut NativeKernel, body: BodyId, distance: f64, sharp: bool) -> BodyId {
    let spec = OffsetSpec {
        distance,
        faces: vec![],
        sharp,
    };
    k.offset(body, &spec).unwrap().bodies[0]
}

/// A prism drilled through one of its bottom edges and grown sharp (case 5 of 400): the hole
/// narrows off the edge its mouth crossed, which no move of the faces as they are joined
/// makes, and the grown body is the grown prism drilled at the narrowed radius.
#[test]
fn a_hole_through_an_edge_grown_sharp_leaves_the_edge() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(1.9624689197652254, 4.069505369007585),
        Point2::new(-5.308013234220617, 2.016758979922691),
        Point2::new(-2.1877666045034885, -4.0100628192049745),
        Point2::new(5.982904884713869, 0.3915729757740041),
        Point2::new(4.430386715329799, 2.9081273896051476),
    ];
    let from = [-10.535955965109276, -23.81884659064086, -11.010858525955882];
    let dir = [0.2960302249071719, 0.8373519363895998, 0.45957354206481116];
    let (radius, d) = (0.6367617591418733, 0.3007852403099635);
    let whole = prism(&mut k, &p, 5.5526954719769055);
    let body = drilled(&mut k, whole, from, dir, radius);
    let body = grown_by(&mut k, body, d, true);
    sound(&mut k, body);
    let grown = grown_by(&mut k, whole, d, true);
    let want = drilled(&mut k, grown, from, dir, radius - d);
    let (got, want) = (measured(&k, &[body]), measured(&k, &[want]));
    assert!(
        !off(got.0, want.0) && !off(got.1, want.1),
        "{got:?} against {want:?}"
    );
}

/// A rounded prism with one top edge chamfered between its rounds, grown sharp (case 34 of
/// 400): each end of the chamfer is a step on the line where a side and a round are tangent,
/// and the grown step stands on the side, the line running on past it to the top.
#[test]
fn a_chamfer_ending_at_a_round_grown_sharp_steps_onto_the_side() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(2.494006928664589, 6.253782959700365),
        Point2::new(-1.0852107487644316, 6.630445250780147),
        Point2::new(-6.676829095498875, 1.4800587401531586),
        Point2::new(-0.5870295100455302, -6.690634770936619),
        Point2::new(4.05548066907176, -5.4099034335650735),
    ];
    let (rho, h, c, d) = (
        1.0727978706110373,
        8.633880535602719,
        0.5371660467478208,
        0.10152601675969404,
    );
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, rho)]),
            Extent::Blind(h),
        )
        .unwrap()
        .bodies[0];
    let side = (p[1] - p[0]).norm();
    let edge = k
        .edges(body)
        .unwrap()
        .into_iter()
        .find(|e| {
            (e.start.z - h).abs() < 1e-9
                && (e.end.z - h).abs() < 1e-9
                && (e.length - side).abs() < 1e-9
                && e.circle.is_none()
        })
        .unwrap()
        .id;
    let body = k
        .chamfer(body, &[edge], ChamferSpec::EqualDistance(c))
        .unwrap()
        .bodies[0];
    let body = grown_by(&mut k, body, d, true);
    sound(&mut k, body);
    let (a, around, _) = measures(&p);
    let (r, tall) = (rho + d, h + 2.0 * d);
    let section = a + around * r + PI * r * r;
    // (The chamfer's legs grow by d (2 − √2), and each of its ends comes in by d.)
    let (leg, long) = (c + d * (2.0 - 2f64.sqrt()), side - 2.0 * d);
    let want = (
        section * tall - leg * leg / 2.0 * long,
        2.0 * section + (around + TAU * r) * tall - (2.0 - 2f64.sqrt()) * leg * long + leg * leg,
    );
    let got = measured(&k, &[body]);
    assert!(
        !off(got.0, want.0) && !off(got.1, want.1),
        "{got:?} against {want:?}"
    );
}

/// A rounded prism drafted until its rounds close (case 391 of 400): each round leans into a
/// cone whose apex is below the top, where its two tangent lines meet and its sides go on
/// to meet in an edge, as the outline's insets stacked say.
#[test]
fn a_round_drafted_past_its_radius_closes_at_its_cones_apex() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(3.4302227473265137, -4.115004949897539),
        Point2::new(3.2590370333413823, 4.396923619887859),
        Point2::new(-0.3601087228070085, 6.427994804915461),
        Point2::new(-3.4569125786029113, 4.067930904090231),
        Point2::new(-4.2610932318576555, -1.881867940937327),
        Point2::new(0.5418621844231247, -6.401216598394825),
    ];
    let (rho, h, angle) = (
        0.7029196308498437,
        8.066869683804713,
        0.08933082694438033f64,
    );
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, rho)]),
            Extent::Blind(h),
        )
        .unwrap()
        .bodies[0];
    let spec = DraftSpec {
        faces: faces_facing(&k, body, 0.0),
        angle,
        pull: Vector3::z_axis(),
        neutral: Point3::origin(),
        neutral_normal: None,
        tangent_propagation: true,
    };
    let body = k.draft(body, &spec).unwrap().bodies[0];
    let (a, around, tans) = measures(&p);
    // (Up to the apexes the outline is the polygon grown by what is left of the radius, above
    // them the polygon inset by `s`, to `past` at the top.)
    let t = angle.tan();
    let (apex, past) = (rho / t, h * t - rho);
    let want = (
        a * h + around * rho * apex / 2.0 + PI * rho * rho * apex / 3.0
            - around * past * past / (2.0 * t)
            + tans * past.powi(3) / (3.0 * t),
        2.0 * a + around * rho + PI * rho * rho - around * past
            + tans * past * past
            + (around * h - tans * past * past / t + PI * rho * apex) / angle.cos(),
    );
    let got = measured(&k, &[body]);
    assert!(
        !off(got.0, want.0) && !off(got.1, want.1),
        "{got:?} against {want:?}"
    );
    sound(&mut k, body);
}

/// A rounded prism with a top edge chamfered, then its top and bottom rims rounded, grown
/// sharp (case 137 of 400): where the top, a rim's round and a corner's all touch, the three
/// pin no point, and a corner solved onto them stood 9e-6 mm along the rim from its edges'
/// ends, the body's volume 4.5e-8 off.
#[test]
fn a_corner_of_three_tangent_faces_grown_sharp_moves_along_their_normal() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-2.0932387719278243, -5.6117169602351575),
        Point2::new(2.477252116453523, -4.483355282978672),
        Point2::new(2.2754390738531507, 5.130832960696962),
        Point2::new(1.158219713829776, 7.156974522755508),
        Point2::new(-2.8295849938205486, 2.82232841383292),
        Point2::new(-3.026779282467139, -0.6859653765479807),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.6658899877294959)]),
            Extent::Blind(8.70018025733112),
        )
        .unwrap()
        .bodies[0];
    let chamfer = ChamferSpec::EqualDistance(0.16029288287713828);
    let body = k
        .chamfer(body, &[EdgeId(12), EdgeId(22)], chamfer)
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(body, &[EdgeId(31), EdgeId(49)], 0.49967488998994924)
        .unwrap()
        .bodies[0];
    let body = grown_by(&mut k, body, 0.2302023449202763, true);
    sound_at(
        &mut k,
        body,
        [0.8822223439263126, -0.2815735540119346, 3.2675109424256483],
        [-0.38748018392405487, -0.665350062738022, 0.6380974855621127],
    );
}

/// A prism with rounded edges and a cylinder joined askew, shelled (case 105 of 400): the
/// tubes round the cavity's curved edges were swept pipes 7e-6 mm off round, the walls' slabs
/// met them with gaps, and the shell's volume was 1.4e-8 off.
#[test]
fn a_shell_round_a_curved_edge_takes_a_tube_as_round_as_its_slabs_are_flat() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-3.301261172831177, -0.3172292065322693),
        Point2::new(-2.888589350488026, -1.673751718388976),
        Point2::new(0.5198533448384507, -3.3671921485749747),
        Point2::new(2.953978429319396, -1.5483874376463729),
        Point2::new(2.3775844480033297, 2.37628984971495),
        Point2::new(-1.5539946341256363, 3.011708104593939),
    ];
    let body = prism(&mut k, &p, 7.052374185625738);
    let body = k
        .fillet(
            body,
            &[EdgeId(7), EdgeId(5), EdgeId(10)],
            0.3960677524443069,
        )
        .unwrap()
        .bodies[0];
    let boss = placed_as(
        &mut k,
        Primitive::cylinder(
            Point3::new(0.0, 0.0, -2.9712624853651697),
            Vector3::z(),
            3.3974035027849414,
            5.942524970730339,
        ),
        [
            [
                0.32040922999918586,
                0.9088952156472487,
                -0.26692210905968417,
            ],
            [
                -0.32032791897957774,
                -0.16122024366287158,
                -0.9334870418787278,
            ],
            [
                -0.8914751536938884,
                0.38460046802730946,
                0.23948805886647587,
            ],
        ],
        [0.7008121866112216, 0.06185415351330281, 1.006797479083032],
    );
    let body = k.boolean(BoolOp::Union, body, &[boss]).unwrap().bodies[0];
    let body = k
        .shell(body, &[FaceId(9)], 0.2640712986498883)
        .unwrap()
        .bodies[0];
    sound_at(
        &mut k,
        body,
        [-0.6092641754836328, -0.3431417309577742, 1.1776164989896958],
        [-0.7105935951112218, 0.4857777013954203, 0.5089958422363494],
    );
}

/// A rounded prism drilled askew, a ball joined, shelled (case 389 of 400): two of the
/// cavity's tubes touch at the corner of their ends' circles, where the curve of each with a
/// wall's slab ends, and an end sought along one side alone stood a root's width off it.
#[test]
fn a_shell_whose_tubes_touch_at_their_ends_circles_ends_its_curves_at_the_corner() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-4.379964657378794, -5.231040617346074),
        Point2::new(4.979668877724244, -4.819635384635193),
        Point2::new(2.590322443426612, 6.045921089955843),
        Point2::new(-7.50481381986899, 0.07399193678670402),
        Point2::new(-7.003186832151678, -2.3165967090405024),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.5821871807936325)]),
            Extent::Blind(4.738719397721364),
        )
        .unwrap()
        .bodies[0];
    let body = drilled(
        &mut k,
        body,
        [16.056601113511288, -17.039865631521035, -12.859730639905976],
        [-0.5852388487832579, 0.6322980558961504, 0.5076363446255553],
        0.7411947918809805,
    );
    let boss = placed_as(
        &mut k,
        Primitive::ball(Point3::origin(), 2.568582646186682),
        [
            [-0.48199743232405623, 0.7876676204435324, 0.3837423548917167],
            [
                -0.4743042044404602,
                0.13368650880716193,
                -0.8701513885600912,
            ],
            [
                -0.7366912493596751,
                -0.6014213473662006,
                0.30915751009656056,
            ],
        ],
        [0.29570890793731985, 1.105353589247954, 1.4028097043280976],
    );
    let body = k.boolean(BoolOp::Union, body, &[boss]).unwrap().bodies[0];
    let body = k
        .shell(body, &[FaceId(2)], 0.37437283162940405)
        .unwrap()
        .bodies[0];
    sound_at(
        &mut k,
        body,
        [-0.3352384097174428, 0.07296118612491709, 2.9441560437423884],
        [-0.962692268707008, 0.06947399252590496, 0.261528124939297],
    );
}

/// A rounded prism drilled askew, the hole's mouths chamfered, grown round (case 196 of 400):
/// the tube round a closed edge closes on itself, where one with ends left their two caps on
/// each other inside the grown body, its area 8e-5 over.
#[test]
fn a_tube_round_a_closed_edge_has_no_ends() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-4.36170806892553, 5.949519741908399),
        Point2::new(-6.597177765652614, -3.1636698488214003),
        Point2::new(0.5663283088327565, -7.401339953575764),
        Point2::new(6.070349723279642, -4.113974468851938),
        Point2::new(6.825994842801066, 2.612624669177792),
        Point2::new(5.336996027793375, 5.059073569165733),
        Point2::new(0.720960155771395, 7.3873911539411825),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 1.379359491678993)]),
            Extent::Blind(6.158531827876688),
        )
        .unwrap()
        .bodies[0];
    let body = drilled(
        &mut k,
        body,
        [18.150465252719926, -4.49410841188275, -19.66721551572977],
        [-0.633409639918773, 0.15459836071409547, 0.7582160476556037],
        0.7052180524032865,
    );
    let chamfer = ChamferSpec::EqualDistance(0.3283141634736379);
    let body = k
        .chamfer(body, &[EdgeId(6), EdgeId(15)], chamfer)
        .unwrap()
        .bodies[0];
    let body = grown_by(&mut k, body, 0.20297326299050636, false);
    sound_at(
        &mut k,
        body,
        [-0.728008321979313, -0.4000632318229633, 2.263576241216902],
        [0.764887290044196, 0.40922416106600223, 0.4974766522447788],
    );
}

/// A cylinder's and a cone's common part cut by a torus (seed 7's case 30 of 400): the torus
/// crosses their edge where it turns back on the cone, past the polygon the edge is tested
/// by, and a curve traced to that polygon's box ended 4.5e-6 mm short of the edge.
#[test]
fn a_curve_reaches_an_edge_past_its_polygon() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cylinder(
            Point3::new(0.0, 0.0, -3.9376671457271017),
            Vector3::z(),
            3.075480839079798,
            7.8753342914542035,
        ),
        [
            [0.37234264403639755, 0.6815162560381867, 0.6299972604604543],
            [0.06554727635415303, 0.6578012951491219, -0.7503339327677313],
            [-0.9257777865095581, 0.3206759249707264, 0.200255939112008],
        ],
        [0.9004229952968421, 1.3703911430104392, 0.5958267648684759],
    );
    let b = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -3.1632307878000847),
            Vector3::z(),
            3.261776108009613,
            0.9241940151919046,
            6.326461575600169,
        ),
        [
            [-0.25022997197357877, 0.7852733151125381, 0.5663309824636706],
            [
                -0.9623808927727261,
                -0.13777757261984963,
                -0.23418018214390524,
            ],
            [
                -0.10586773990254322,
                -0.6036250169228795,
                0.7902081122038553,
            ],
        ],
        [
            -1.2330143249773677,
            -0.09977219350871547,
            1.2752199906329893,
        ],
    );
    let c = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            4.519190417969885,
            1.7986692150458028,
        ),
        [
            [-0.893788873085581, 0.3940621034172061, 0.21414132949716722],
            [
                -0.07172437558465583,
                0.3457356787957976,
                -0.9355866899195393,
            ],
            [
                -0.4427155568707727,
                -0.8515761264021062,
                -0.2807508444271994,
            ],
        ],
        [0.49375524331376974, -0.4264086015551989, 0.3273639442879932],
    );
    let (ab, whole) = op(&mut k, BoolOp::Intersect, a, b).unwrap();
    let both = op(&mut k, BoolOp::Intersect, ab[0], c).unwrap().1;
    let less = op(&mut k, BoolOp::Subtract, ab[0], c).unwrap().1;
    assert!(
        !off(both.0 + less.0, whole.0),
        "{both:?} + {less:?} against {whole:?}"
    );
}

/// No vertex or edge of `x` is looser than what a boolean merges: the body is as exact as its
/// check says.
fn exact(k: &NativeKernel, x: BodyId) {
    let loosest = k.max_tolerance(x).unwrap();
    assert!(
        loosest <= cadrs_kernel::native::tol::point(),
        "tolerance {loosest:e}"
    );
}

/// A prism drilled three times askew, two of the mouths' edges chamfered (case 58 of 400): a
/// chamfer's end on a side is cut by its plane, and the cut's fit left its ends along the
/// rolling ball's radius, which a chamfer's face isn't square to: it swung 4e-4 mm off the
/// chamfer inside its first span.
#[test]
fn a_chamfer_s_end_leaves_its_rails_along_its_own_face() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-4.355034703945561, -1.364563485285282),
        Point2::new(2.7340372490151443, -4.525011093557023),
        Point2::new(4.174567256519451, -2.0869627087191476),
        Point2::new(2.0835439401992786, 5.054884245776161),
    ];
    let body = prism(&mut k, &p, 6.587921811526171);
    let body = drilled(
        &mut k,
        body,
        [-13.407917337185362, -14.07432963415751, -20.307798680108064],
        [0.4576281637178669, 0.41429426182864976, 0.7867253195290383],
        0.5751446867120549,
    );
    let body = drilled(
        &mut k,
        body,
        [-22.059794901893074, -14.31422575295684, -11.507052725821737],
        [0.7127987811611055, 0.49850454505379116, 0.49336712105282743],
        1.084417347980951,
    );
    let body = drilled(
        &mut k,
        body,
        [5.961748492841046, 4.316801347371035, -25.570664202510866],
        [
            -0.25266232780837367,
            -0.10208379267711373,
            0.9621541702757984,
        ],
        1.0966641612794743,
    );
    let chamfer = ChamferSpec::EqualDistance(0.4456020864095255);
    let body = k
        .chamfer(body, &[EdgeId(24), EdgeId(31)], chamfer)
        .unwrap()
        .bodies[0];
    exact(&k, body);
    sound_at(
        &mut k,
        body,
        [0.45195955564664403, -0.8081458621717814, 3.469363628988356],
        [-0.2041909977741601, 0.3183634623777887, 0.9257163400582379],
    );
}

/// A prism shelled open at a side, its bottom edges rounded wider than the wall (case 224 of
/// 400): the round's cylinder runs off the rim over the cavity's wall and floor, which cut it
/// in an ellipse and a line, where a curve fitted through traced points kept 8e-4 mm off it.
#[test]
fn a_round_cut_by_the_walls_past_its_face_is_cut_in_their_exact_curves() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-2.05975336098194, -5.739633807593959),
        Point2::new(4.190417485199512, -3.0922440355523104),
        Point2::new(4.363387345654428, 2.6389854587036057),
        Point2::new(3.154953935763649, 4.787067160055846),
        Point2::new(-2.7627316505690023, 5.19530608017491),
        Point2::new(-4.723683579319764, 1.102648972191379),
        Point2::new(-3.7924223505705803, -3.891046054134988),
    ];
    let body = prism(&mut k, &p, 5.969120604714356);
    let body = k
        .fillet(body, &[EdgeId(12), EdgeId(18)], 0.15940691632003517)
        .unwrap()
        .bodies[0];
    let body = k
        .shell(body, &[FaceId(3)], 0.3030505257993257)
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(
            body,
            &[EdgeId(25), EdgeId(7), EdgeId(12)],
            0.42782064547473064,
        )
        .unwrap()
        .bodies[0];
    exact(&k, body);
    sound_at(
        &mut k,
        body,
        [
            -0.15581108832380108,
            0.05961370450016745,
            1.5650461364046029,
        ],
        [0.7063929224653801, -0.247807254466121, 0.6630238334515454],
    );
}

/// A prism with a ball joined through its bottom, the circle they meet in rounded (case 310 of
/// 400): any line through a ball's centre is its axis, so the round is a torus, where the
/// ball's own turned frame had it fitted through sections, its rail 2.6e-6 mm off the bottom.
#[test]
fn a_round_between_a_ball_and_a_plane_is_a_torus_however_the_ball_is_turned() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-0.42305781250049945, 7.868787010583846),
        Point2::new(-6.254267876827938, 3.9775334957071125),
        Point2::new(-4.274344584420357, -6.363959715749336),
        Point2::new(0.4043366432923534, -7.869952175487181),
        Point2::new(7.209805634598964, -0.7677915268988096),
        Point2::new(6.9417426077263, 2.2540192673922146),
        Point2::new(4.313607490907341, 6.332518411944214),
    ];
    let body = prism(&mut k, &p, 9.356056483951615);
    let boss = placed_as(
        &mut k,
        Primitive::ball(Point3::origin(), 3.668004392490597),
        [
            [0.43727166678087415, 0.8888472982002792, -0.1369086188402335],
            [-0.8231087851198123, 0.3342129769735126, -0.4591226566845609],
            [-0.36233329586067986, 0.31345201627133706, 0.877759885279665],
        ],
        [0.1708191064606157, 0.6652520180618833, 0.05554952814555314],
    );
    let body = k.boolean(BoolOp::Union, body, &[boss]).unwrap().bodies[0];
    let body = k
        .fillet(body, &[EdgeId(4)], 0.18442011789495127)
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(
            body,
            &[EdgeId(10), EdgeId(25), EdgeId(17)],
            0.2477637628687328,
        )
        .unwrap()
        .bodies[0];
    exact(&k, body);
    sound_at(
        &mut k,
        body,
        [0.42545258119223983, 0.9463668292014826, 3.378788950389164],
        [
            -0.27312666477512515,
            -0.8924691930071373,
            0.3590272476038627,
        ],
    );
}

/// A rounded prism drilled askew, a top edge chamfered across the hole (case 37 of 400): the
/// chamfer is made with a tool, whose rails lofted along the faces the boolean merged at
/// 1e-4 mm, the body 1.9e-4 mm loose and its halves' volume 4e-7 off. It is exact or refused.
#[test]
fn a_chamfer_made_with_a_tool_is_exact_or_refused() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(4.253297692907815, -1.5121240572392043),
        Point2::new(3.6110670984067803, 4.137499388497253),
        Point2::new(0.28482642788276175, 7.427944818712977),
        Point2::new(-3.4661860749790403, 4.486652643366698),
        Point2::new(-4.329876163326587, 0.5968929341484569),
        Point2::new(-2.63465672923885, -5.9184376906098715),
        Point2::new(1.6276560750655784, -6.901635345401017),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 1.4790058943226625)]),
            Extent::Blind(7.043344714396822),
        )
        .unwrap()
        .bodies[0];
    let body = drilled(
        &mut k,
        body,
        [-22.58360009700535, -12.664797028973855, -12.806784458625089],
        [0.7286805460280243, 0.4156704005045577, 0.5442818938607834],
        1.2849643268434081,
    );
    let chamfer = ChamferSpec::EqualDistance(0.28860892925692566);
    match k.chamfer(body, &[EdgeId(3)], chamfer) {
        Ok(made) => {
            exact(&k, made.bodies[0]);
            sound(&mut k, made.bodies[0]);
        }
        Err(e) => assert!(
            e.to_string().contains("keeps to the faces only within"),
            "{e}"
        ),
    }
}

/// A cone less a ball that leaves a sliver of it, made again 94 times the size and 5 m away
/// (seed 8's case 16 of 400): a point of their curve was left wherever Newton first came
/// within 1e-12 of its distance from the origin, which put the far sliver's faces 4e-12 mm of
/// its own size off and its volume 1.4e-9.
#[test]
fn a_sliver_far_from_the_origin_is_the_sliver_at_it() {
    let mut k = NativeKernel::new();
    let a = placed_as(
        &mut k,
        Primitive::cone(
            Point3::new(0.0, 0.0, -2.1626349943224987),
            Vector3::z(),
            2.268582906489847,
            1.192882785772546,
            4.3252699886449975,
        ),
        [
            [0.02983569560538439, 0.9366695797690913, -0.3489411549286453],
            [
                -0.930157893941692,
                -0.10178969458589046,
                -0.3527678420917462,
            ],
            [-0.36594551999675984, 0.33509544373402805, 0.868213637293838],
        ],
        [0.5917817447706795, 0.8184104939942571, 0.5889278765440791],
    );
    let b = placed_as(
        &mut k,
        Primitive::ball(Point3::origin(), 4.45451834730261),
        [
            [
                -0.9793537003510894,
                0.1985175103768541,
                -0.03817234185119424,
            ],
            [
                -0.06898148877636516,
                -0.15068065789480983,
                0.9861728517570248,
            ],
            [0.19002074574852357, 0.9684452165250043, 0.16126369329459106],
        ],
        [0.8403896633977559, -1.3321987195240286, 0.5716373301780626],
    );
    let scale = 94.12935368401907;
    let shift = Vector3::new(-2148.14564476583, -4989.781987705067, -2379.164889287442);
    let mut moved = |x: BodyId| {
        k.transform_affine(x, Matrix3::identity() * scale, shift)
            .unwrap()
            .bodies[0]
    };
    let (a2, b2) = (moved(a), moved(b));
    let here = op(&mut k, BoolOp::Subtract, a, b).unwrap().1;
    let there = op(&mut k, BoolOp::Subtract, a2, b2).unwrap().1;
    let (volume, area) = (here.0 * scale.powi(3), here.1 * scale * scale);
    assert!(
        !off(there.0, volume) && (there.0 - volume).abs() <= REL * volume,
        "volume {} against {volume}",
        there.0
    );
    assert!(
        (there.1 - area).abs() <= REL * area,
        "area {} against {area}",
        there.1
    );
}

/// A prism with rounded corners, a ring joined through it, grown with round edges, a second
/// ring joined, then shelled a little thicker than the growth (case 331 of 400): the wall
/// takes every round's face away, and where the kernel can't build that it says so, not
/// which of its steps gave up ("slabs of this kind of face").
#[test]
fn a_shell_thicker_than_its_rounds_is_exact_or_says_so() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(3.2439381537883296, 3.092076288746779),
        Point2::new(-2.9612173222700893, 3.1676154283857323),
        Point2::new(-5.256218922734903, 2.225000409124931),
        Point2::new(-6.339649511813325, -1.2507509502679846),
        Point2::new(-3.1051145982350867, -3.130256066547268),
        Point2::new(3.539012987871537, -3.0035758988563432),
        Point2::new(6.641016733874344, -0.714123821693683),
        Point2::new(6.223597283399097, 1.3990559042135156),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.5303748313558398)]),
            Extent::Blind(5.884219595303234),
        )
        .unwrap()
        .bodies[0];
    let ring = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            3.8972778982776344,
            1.2855675362513208,
        ),
        [
            [0.7928220983017986, 0.5326626347339433, 0.29614800016651693],
            [-0.6063271952901766, 0.7385257338069007, 0.2948678903450277],
            [-0.06164781176880113, -0.41334036587692846, 0.90848736328077],
        ],
        [
            -0.4377302228053992,
            0.031125139823223957,
            1.2273413260422585,
        ],
    );
    let body = k.boolean(BoolOp::Union, body, &[ring]).unwrap().bodies[0];
    let body = grown_by(&mut k, body, 0.21108203299014422, false);
    let ring = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            3.6483887407153124,
            1.768794830264401,
        ),
        [
            [
                0.5540529027551158,
                -0.045142596667240686,
                0.8312565951105405,
            ],
            [-0.7885469350748577, 0.29164017042557433, 0.5414238101323122],
            [
                -0.26686909175226436,
                -0.9554622739597208,
                0.12598702674101306,
            ],
        ],
        [
            1.4547056312951665,
            -0.9117361293632743,
            -0.18362750230468983,
        ],
    );
    let body = k.boolean(BoolOp::Union, body, &[ring]).unwrap().bodies[0];
    match k.shell(body, &[FaceId(3)], 0.23932750904539854) {
        Ok(made) => {
            exact(&k, made.bodies[0]);
            sound(&mut k, made.bodies[0]);
        }
        Err(e) => assert!(
            e.to_string().contains("thicker than a round's radius"),
            "{e}"
        ),
    }
}

/// A rod's rounded rim moved in a quarter more than its round's radius: the slab of its torus
/// is the tube's quarter to its middle circle with the quarter opposite, as wide as the move
/// overshoots, both turned once (Pappus gives their volume).
#[test]
fn a_torus_moved_past_its_tubes_middle_sweeps_its_sector_and_the_one_opposite() {
    use cadrs_kernel::native::surface::Surface;
    use std::f64::consts::{PI, TAU};
    let mut k = NativeKernel::new();
    let (radius, round, past) = (3.0, 0.4, 0.1);
    let rod = k
        .primitive(&Primitive::cylinder(
            Point3::origin(),
            Vector3::z(),
            radius,
            5.0,
        ))
        .unwrap()
        .bodies[0];
    let rim = k
        .edges(rod)
        .unwrap()
        .iter()
        .find(|e| e.faces.iter().flatten().count() == 2 && e.mid.z > 4.0)
        .unwrap()
        .id;
    let body = k.fillet(rod, &[rim], round).unwrap().bodies[0];
    let b = k.get(body).unwrap();
    let torus = b
        .faces
        .iter()
        .position(|f| matches!(f.surf, Surface::Torus { .. }))
        .unwrap();
    let slab = cadrs_kernel::native::offset::slab::face_slab(b, torus, -(round + past)).unwrap();
    // A quarter disc of radius r about a point `middle` from the axis, turned once: its
    // centroid lies 4r/3π along each of its two sides, out from the axis or in to it.
    let middle = radius - round;
    let quarter =
        |r: f64, out: f64| TAU * (PI * r * r / 4.0) * (middle + out * 4.0 * r / (3.0 * PI));
    let want = quarter(round, 1.0) + quarter(past, -1.0);
    let got = cadrs_kernel::native::mass::body_volume(&slab);
    assert!(
        (got - want).abs() <= REL * want,
        "volume {got} against {want}"
    );
}

/// A block's rounded edge cut off aslant, moved in past the round's axis: the round's slab
/// is its wedge to the axis with the wedge opposite, each half its face's area times its
/// radius. The axis's stretch beside each side was one edge though the cut's two corners end
/// at different heights of it, and the cut's side was ruled to a curve through sampled feet.
#[test]
fn a_round_cut_aslant_moved_past_its_axis_sweeps_its_wedge_and_the_one_opposite() {
    use cadrs_kernel::native::surface::Surface;
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-4.0, -3.0),
        Point2::new(4.0, -3.0),
        Point2::new(4.0, 3.0),
        Point2::new(-4.0, 3.0),
    ];
    let (round, past) = (0.3, 0.05);
    let body = prism(&mut k, &p, 6.0);
    let body = k.fillet(body, &[EdgeId(1)], round).unwrap().bodies[0];
    let above = k
        .primitive(&Primitive::block(
            Point3::new(-30.0, -30.0, 0.0),
            Point3::new(30.0, 30.0, 30.0),
        ))
        .unwrap()
        .bodies[0];
    let n = Vector3::new(0.3, 0.2, 1.0).normalize();
    let turn = Rotation3::rotation_between(&Vector3::z(), &n).unwrap();
    let above = k
        .transform_affine(above, *turn.matrix(), Vector3::new(4.0, -3.0, 4.0))
        .unwrap()
        .bodies[0];
    let body = k.boolean(BoolOp::Subtract, body, &[above]).unwrap().bodies[0];
    let b = k.get(body).unwrap();
    let cut = (0..b.faces.len())
        .find(
            |&f| matches!(b.faces[f].surf, Surface::Cylinder { r, .. } if (r - round).abs() < REL),
        )
        .unwrap();
    let slab = cadrs_kernel::native::offset::slab::face_slab(b, cut, -(round + past)).unwrap();
    let area = cadrs_kernel::native::mass::face_area(b, cut).0.abs();
    let want = area * (round * round + past * past) / (2.0 * round);
    let got = cadrs_kernel::native::mass::body_volume(&slab);
    assert!(
        (got - want).abs() <= REL * want,
        "volume {got} against {want}"
    );
}

/// A drafted prism with rounded corners, three top edges chamfered, each chamfer ending in a
/// wall where its edge runs on smoothly, grown sharp by nearly the chamfer (case 44 of 400):
/// a corner's chamfer is narrower on the top than the growth, so its two end walls close over
/// its rim there, which goes, and meet in a new edge down to what is left of the chamfer.
#[test]
fn a_chamfers_rim_closed_over_by_its_end_walls_grown_sharp_leaves_them_an_edge() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(7.612879638856857, 0.39511783785207133),
        Point2::new(1.9184657377976684, 5.237289123955251),
        Point2::new(-6.436682118566594, 2.90858428355535),
        Point2::new(-6.519931664136757, -2.8138685560217858),
        Point2::new(3.100797200008646, -4.94440899008985),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.7901879311838812)]),
            Extent::Blind(4.9738416351152495),
        )
        .unwrap()
        .bodies[0];
    let spec = DraftSpec {
        faces: faces_facing(&k, body, 0.0),
        angle: 0.07085061205338486,
        pull: Vector3::z_axis(),
        neutral: Point3::origin(),
        neutral_normal: None,
        tangent_propagation: true,
    };
    let body = k.draft(body, &spec).unwrap().bodies[0];
    let chamfer = ChamferSpec::EqualDistance(0.2884856292501042);
    let body = k
        .chamfer(body, &[EdgeId(16), EdgeId(12), EdgeId(21)], chamfer)
        .unwrap()
        .bodies[0];
    let before = measured(&k, &[body]);
    let body = grown_by(&mut k, body, 0.26397630373142267, true);
    assert!(measured(&k, &[body]).0 > before.0);
    exact(&k, body);
    sound(&mut k, body);
}

/// A prism with a bottom edge rounded, then the round's end on the next side rounded larger
/// (case 291 of 400): no ball of the second radius touches the first round's cylinder from
/// inside, which bends tighter than it, so there is no round to build and the kernel says why.
/// The ball it found before lay through the cylinder, its end section a ball's width from the
/// next edge's.
#[test]
fn a_round_larger_than_the_round_it_runs_along_says_so() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-3.2194954453433215, 0.628712549575002),
        Point2::new(-3.197448898467187, -0.7346032258522536),
        Point2::new(-1.1371768315138988, -3.1068705932467724),
        Point2::new(0.935897688245625, -3.174655631449709),
        Point2::new(3.278115961845459, 0.0812563183616609),
        Point2::new(0.9546310553205885, 3.1689586120846602),
        Point2::new(-1.4384036209847413, 2.9767359491917844),
    ];
    let body = prism(&mut k, &p, 4.7258823182733405);
    let body = k
        .fillet(body, &[EdgeId(13), EdgeId(1)], 0.4320573676359998)
        .unwrap()
        .bodies[0];
    let said = k
        .fillet(body, &[EdgeId(18)], 0.5868929628485974)
        .unwrap_err()
        .to_string();
    assert!(
        said.contains("too large for the face it rolls on"),
        "{said}"
    );
    // Under the first round's radius the ball fits, its centre on a small ellipse.
    let under = k.fillet(body, &[EdgeId(18)], 0.3).unwrap().bodies[0];
    exact(&k, under);
    sound(&mut k, under);
}

/// A prism drilled, chamfered and with a top edge rounded, then the next top edge rounded
/// with four fifths of the radius (case 87 of 400): the second round runs on down the first
/// one's end, where its ball's centre goes a quarter way round an ellipse a fifth the edge's
/// size while the edge turns half as far. One step along the edge landed on the section
/// plane's other ball, on the cylinder's far side, and the strips' ends didn't meet.
#[test]
fn a_round_just_under_the_round_it_runs_along_keeps_to_its_own_ball() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-3.5320969281430896, 5.71375092859039),
        Point2::new(-5.229795779855721, -3.2761393287973055),
        Point2::new(-0.0013735369043362277, -7.143255687033645),
        Point2::new(5.3342363430428685, -3.0178954152542725),
        Point2::new(4.860114226629623, 4.028422294540024),
        Point2::new(2.338422520271075, 6.555177265796807),
    ];
    let body = prism(&mut k, &p, 7.697969692683907);
    let body = drilled(
        &mut k,
        body,
        [19.47947104539265, -22.887448671857282, -3.664736056245639],
        [-0.645454109282327, 0.7215678082616124, 0.2504573634195864],
        1.0959770987685882,
    );
    let body = k
        .chamfer(
            body,
            &[EdgeId(5)],
            ChamferSpec::EqualDistance(0.3907628915107687),
        )
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(
            body,
            &[EdgeId(10), EdgeId(3), EdgeId(7)],
            0.27872775437727076,
        )
        .unwrap()
        .bodies[0];
    let before = measured(&k, &[body]);
    let body = k
        .fillet(body, &[EdgeId(20)], 0.21708411802240052)
        .unwrap()
        .bodies[0];
    assert!(measured(&k, &[body]).0 < before.0);
    exact(&k, body);
    sound(&mut k, body);
}

/// A prism with rounded corners, the arc of a corner on the bottom chamfered wider than the
/// corner's round (case 359 of 400), and one with a top edge rounded, the round's end on the
/// next side chamfered wider than that ellipse's tightest curve (case 379): the chamfer's edge
/// on the flat face is the arc or ellipse moved in by the distance, which folds back on itself
/// past the curve's radius, so there is no chamfer to build and the kernel says why. A narrower
/// one is built.
#[test]
fn a_chamfer_wider_than_its_edges_curve_in_a_flat_face_says_so() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(5.176878699503082, 0.44726109232657874),
        Point2::new(-0.26825408487975677, 4.18570320727043),
        Point2::new(-3.76817666065743, 2.892327065998893),
        Point2::new(-3.9872446602560756, -2.6952941900492124),
        Point2::new(-0.8808315355074126, -4.130856443436513),
    ];
    let body = prism(&mut k, &p, 7.404996883097779);
    let arc = k
        .fillet(
            body,
            &[EdgeId(10), EdgeId(3), EdgeId(6)],
            0.2839809398785952,
        )
        .unwrap()
        .bodies[0];
    let p = [
        Point2::new(1.797120536153119, 6.244042942522936),
        Point2::new(-2.3016875581869027, 5.891886050906582),
        Point2::new(-4.578811620323483, 1.5287616087588474),
        Point2::new(-3.6739534599811345, -4.215302617704089),
        Point2::new(-0.9163186334821145, -6.627743370860717),
        Point2::new(1.805968993664487, -6.23876501884784),
        Point2::new(3.62279312245453, -4.305833743385913),
        Point2::new(4.139053733593015, 3.2030467365196165),
    ];
    let body = prism(&mut k, &p, 5.710291420511735);
    let ellipse = k
        .fillet(
            body,
            &[EdgeId(1), EdgeId(15), EdgeId(12)],
            0.42173676938823235,
        )
        .unwrap()
        .bodies[0];
    for (body, edge, wide, narrow) in [
        (arc, EdgeId(16), 0.389536829634602, 0.2),
        (ellipse, EdgeId(21), 0.4001213476822134, 0.2),
    ] {
        let said = k
            .chamfer(body, &[edge], ChamferSpec::EqualDistance(wide))
            .unwrap_err()
            .to_string();
        assert!(said.contains("larger than the edge's curve"), "{said}");
        let made = k
            .chamfer(body, &[edge], ChamferSpec::EqualDistance(narrow))
            .unwrap()
            .bodies[0];
        exact(&k, made);
        sound(&mut k, made);
    }
}

/// A prism shelled open at its top, an outer edge of the rim rounded wider than the wall is
/// thick (as case 308 of 400): the ball's contact on the rim lies past its inner edge, over
/// the cavity, so no ball rolls on the rim there and the kernel says which face is too narrow.
/// It said that its trimming leaked, then that the tool's section degenerated. A round the
/// rim has room for is built.
#[test]
fn a_round_wider_than_the_rim_it_rolls_on_says_which_face() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-3.2194954453433215, 0.628712549575002),
        Point2::new(-3.197448898467187, -0.7346032258522536),
        Point2::new(-1.1371768315138988, -3.1068705932467724),
        Point2::new(0.935897688245625, -3.174655631449709),
        Point2::new(3.278115961845459, 0.0812563183616609),
        Point2::new(0.9546310553205885, 3.1689586120846602),
        Point2::new(-1.4384036209847413, 2.9767359491917844),
    ];
    let h = 4.7258823182733405;
    let body = prism(&mut k, &p, h);
    let top = faces_facing(&k, body, 1.0)[0];
    let body = k.shell(body, &[top], 0.33).unwrap().bodies[0];
    // The rim's outer edge above the prism's first side.
    let b = k.get(body).unwrap();
    let mid = nalgebra::center(&p[0], &p[1]);
    let rim = (0..b.edges.len())
        .find(|&e| {
            let m = b.edges[e].point(b.edges[e].mid_t());
            (m - Point3::new(mid.x, mid.y, h)).norm() < REL
        })
        .unwrap();
    let rim = EdgeId(rim as u64);
    let said = k.fillet(body, &[rim], 0.53).unwrap_err().to_string();
    assert!(
        said.contains("is too large for the face beside edge"),
        "{said}"
    );
    let made = k.fillet(body, &[rim], 0.2).unwrap().bodies[0];
    exact(&k, made);
    sound(&mut k, made);
}

/// A prism with two edges rounded and a hole drilled askew out through a side and its
/// neighbour, the mouth's arc on the side chamfered up to the edge between them, wider than
/// the side is high beside a round (case 193 of 400, seed 101): the chamfer's contact moves
/// onto the round before the arc's end, and the tool's run on past the end, back on the side's
/// own plane, was lofted with it in one piece, whose face folded over the jump and left a
/// p-curve 4.5e-3 mm off its edge.
#[test]
fn a_chamfer_s_tool_runs_on_past_a_contact_that_left_its_face() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(1.6620207500270536, -4.852620787568696),
        Point2::new(4.94951813494877, -1.683532179360279),
        Point2::new(-2.1380030138698127, 4.6716391725932205),
        Point2::new(-4.040295044051252, 3.2594145867153292),
        Point2::new(-4.846413715857513, -1.9485391417812867),
    ];
    let body = prism(&mut k, &p, 9.40279308343312);
    let body = k
        .fillet(body, &[EdgeId(4), EdgeId(11)], 0.2898658222248177)
        .unwrap()
        .bodies[0];
    let body = drilled(
        &mut k,
        body,
        [-17.479195031372814, 17.61371942033173, -10.869020807286637],
        [0.6022590354300166, -0.6065547079809552, 0.5190139116334399],
        0.8303517169842758,
    );
    let before = measured(&k, &[body]);
    let body = k
        .chamfer(
            body,
            &[EdgeId(3), EdgeId(16)],
            ChamferSpec::EqualDistance(0.5075529902217241),
        )
        .unwrap()
        .bodies[0];
    assert!(measured(&k, &[body]).0 < before.0);
    exact(&k, body);
    sound(&mut k, body);
}

/// A prism drilled askew within two walls' thickness of a side, three edges chamfered, shelled
/// open at a side (case 56 of 400, seed 101): the hole's wall moved out and the side moved in
/// pass through each other, which the faces moved as they are joined can't show, and the cavity
/// so made had the hole's mouth across its top's outline. The cavity is the prism's, drilled
/// again at the hole's moved radius.
#[test]
fn a_shell_s_hole_grown_through_the_wall_beside_it_is_drilled_again() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(4.974981278220965, 1.4179545642531775),
        Point2::new(2.5166412973813337, 6.601251112481395),
        Point2::new(-2.8895388171682823, 6.24713054478876),
        Point2::new(-5.050975666294344, -0.5394415090752541),
        Point2::new(-2.689517583551501, -6.445558468833767),
        Point2::new(2.9318171985069057, -6.202513051399111),
    ];
    let body = prism(&mut k, &p, 5.467945151777308);
    let body = drilled(
        &mut k,
        body,
        [-4.687124276112632, 21.711298318617324, -17.63106182514602],
        [0.20239505603199387, -0.7058470018425459, 0.6788344800344891],
        1.1637719406547606,
    );
    let body = k
        .chamfer(
            body,
            &[EdgeId(5), EdgeId(0), EdgeId(3)],
            ChamferSpec::EqualDistance(0.38530563539411455),
        )
        .unwrap()
        .bodies[0];
    let before = measured(&k, &[body]);
    let body = k
        .shell(body, &[FaceId(3)], 0.27013950235279655)
        .unwrap()
        .bodies[0];
    assert!(measured(&k, &[body]).0 < before.0);
    exact(&k, body);
    sound(&mut k, body);
}

/// A prism of a rounded outline with three edges rounded, grown round, drilled askew, shelled
/// and grown round again (case 209 of 400, seed 101): a union of the second growth met an edge
/// whose parameter span is narrower than round-off at its parameters, and the search for its
/// p-curve's furthest point, which ends when its bracket is a billionth of the span, never
/// ended.
#[test]
fn a_boolean_s_face_boxes_end_on_an_edge_narrower_than_round_off() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(6.148617620445062, 3.31335348834698),
        Point2::new(-2.340545138707583, 7.198735320275513),
        Point2::new(-5.737319022458694, -4.141838177683858),
        Point2::new(0.32469351426216925, -7.6557087234957955),
        Point2::new(4.564987684084013, -5.6933492183807015),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.9798687624006255)]),
            Extent::Blind(5.508671989882721),
        )
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(
            body,
            &[EdgeId(22), EdgeId(24), EdgeId(13)],
            0.3374413418486495,
        )
        .unwrap()
        .bodies[0];
    let body = grown_by(&mut k, body, 0.37040773482295797, false);
    let body = drilled(
        &mut k,
        body,
        [-5.942223589179035, -2.9165217440685938, -26.375094592932534],
        [0.2194875154020824, 0.09497941970410127, 0.9709810195957965],
        0.5011168889538731,
    );
    let body = k
        .shell(body, &[FaceId(4)], 0.1847295909743413)
        .unwrap()
        .bodies[0];
    let before = measured(&k, &[body]);
    let body = grown_by(&mut k, body, 0.274272552866032, false);
    assert!(measured(&k, &[body]).0 > before.0);
    assert_eq!(meta_common::invalid(&k, &[body]), None);
}

/// A shelled prism with a top edge and the upright edge at its end rounded, the prism's corner
/// there a hair over a right angle (case 250 of 400, seed 101): the rounds' mitre ends on the
/// upright round's far rail 1.2e-6 mm under the top, and the top round runs on 1e-3 mm to its
/// own rail's end. That near the third edge, the mitre was taken to end on it with both
/// rails, and the vertex there was given a tolerance of 1e-3 mm to cover them.
#[test]
fn a_mitre_ending_a_hair_short_of_the_third_edge_ends_on_its_rail() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-0.73745223005322, 3.925383634734374),
        Point2::new(-3.6160495891209345, 0.09139057276674878),
        Point2::new(0.15586704361903542, -4.0058819216753605),
        Point2::new(3.558620531315214, 0.7174209347972802),
    ];
    let body = prism(&mut k, &p, 6.01618899096198);
    let body = k
        .shell(body, &[FaceId(5)], 0.27031387895772546)
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(body, &[EdgeId(17)], 0.3179129438225424)
        .unwrap()
        .bodies[0];
    let before = measured(&k, &[body]);
    let body = k
        .fillet(
            body,
            &[EdgeId(11), EdgeId(18), EdgeId(0)],
            0.3622808957997547,
        )
        .unwrap()
        .bodies[0];
    assert!(measured(&k, &[body]).0 < before.0);
    exact(&k, body);
    sound(&mut k, body);
}

/// A prism with an upright edge rounded, then the bottom edges beside it by a smaller radius
/// (seed 101, case 315 of 400): the rounds' cylinders meet in a quartic.
#[test]
fn a_round_ending_on_a_wider_round_meets_it_in_a_curve_as_close_as_a_merge() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-6.18148820246526, 2.0901742558034666),
        Point2::new(-5.961927251024747, -2.866120889690479),
        Point2::new(1.9930243104715961, -7.331813751297479),
        Point2::new(6.316963992759839, 1.3879701308008234),
        Point2::new(-0.6564101293093987, 7.672255826394521),
    ];
    let body = prism(&mut k, &p, 6.305538169300487);
    let body = k
        .fillet(body, &[EdgeId(1)], 0.24901639880107224)
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(
            body,
            &[EdgeId(14), EdgeId(7), EdgeId(0)],
            0.19720587877858597,
        )
        .unwrap()
        .bodies[0];
    exact(&k, body);
    sound(&mut k, body);
}

/// A rounded outline's top rim rounded wider than its corners (case 122 of 400): a rim's circle
/// lies on the corner's patch off its parameter, and a p-curve fitted in two spans was taken
/// 1.2e-6 mm off it.
#[test]
fn a_rim_round_s_circles_on_its_corner_patches_have_p_curves_as_close_as_a_merge() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-4.630024443526905, 2.292485427839061),
        Point2::new(-5.2117431598288935, -1.7227629304265695),
        Point2::new(0.46364985393276953, -3.7060980603604956),
        Point2::new(5.342866293233866, -1.5540044873545633),
        Point2::new(3.205717201229284, 3.1168667992567873),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.3756531983571102)]),
            Extent::Blind(6.515256635850675),
        )
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(
            body,
            &[EdgeId(12), EdgeId(4), EdgeId(15)],
            0.537236504294544,
        )
        .unwrap()
        .bodies[0];
    exact(&k, body);
    sound(&mut k, body);
}

/// A drilled prism with three edges by the hole's mouth rounded (case 214 of 400): a round's
/// cylinder leaving through a face is cut by it in an ellipse, which was a cubic through points.
#[test]
fn a_round_leaving_through_a_face_is_cut_by_it_exactly() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(4.371996306738378, 2.485026653259502),
        Point2::new(0.11666659393946466, 5.785158525685493),
        Point2::new(-3.486051028518233, 4.015338974176132),
        Point2::new(-4.698264819041339, -1.3952811087887655),
        Point2::new(-1.7343111441656853, -5.402746222806293),
        Point2::new(0.6860859017329729, -5.728430265985586),
        Point2::new(4.587405216929133, -1.8487045408176745),
        Point2::new(4.829128435865089, 0.40656486762152655),
    ];
    let body = prism(&mut k, &p, 5.454896733316504);
    let body = drilled(
        &mut k,
        body,
        [
            -14.723012784557604,
            -22.395966174324755,
            -11.798170667110032,
        ],
        [0.4991368707120901, 0.7186271924471275, 0.4841873011256095],
        0.5926840855853951,
    );
    let body = k
        .fillet(
            body,
            &[EdgeId(25), EdgeId(23), EdgeId(28)],
            0.3311579509843995,
        )
        .unwrap()
        .bodies[0];
    exact(&k, body);
    sound(&mut k, body);
}

/// A rounded outline with its top rim rounded, grown sharp (case 73 of 400): the circle between
/// a corner's torus and the rim's round moves with them, and was met again as a fitted curve
/// where the grown torus reaches past its axis.
#[test]
fn a_rounded_rim_grown_sharp_keeps_the_circles_between_its_rounds() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(4.024187841265084, -3.9105675913255435),
        Point2::new(3.2832253232743938, 4.725728280195279),
        Point2::new(0.10646711914617148, 6.027718180613771),
        Point2::new(-5.1511454034865585, 1.359476144207024),
        Point2::new(-3.0842477354745075, -4.896921838909915),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.3367942482594081)]),
            Extent::Blind(5.352549161658299),
        )
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(body, &[EdgeId(27)], 0.2715113043162751)
        .unwrap()
        .bodies[0];
    let body = grown_by(&mut k, body, 0.3767727916881951, true);
    exact(&k, body);
    sound(&mut k, body);
}

/// The same with a hole, grown by more than the corners' radius (case 348 of 400): along a
/// normal the grown torus and the round share two points, and the farther was taken.
#[test]
fn a_rounded_rim_grown_sharp_past_its_corners_keeps_the_circles_between_its_rounds() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(6.868555289651191, -1.0283354001935312),
        Point2::new(1.0439943753392842, 7.709609908236109),
        Point2::new(-2.216156695577792, 7.388999566724112),
        Point2::new(-5.293616548339538, -5.032052462347665),
        Point2::new(-3.1015301124534704, -6.9737584136195805),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.6137926958553976)]),
            Extent::Blind(8.766337163489126),
        )
        .unwrap()
        .bodies[0];
    let body = k
        .fillet(body, &[EdgeId(9), EdgeId(23)], 0.2496884005787554)
        .unwrap()
        .bodies[0];
    let body = drilled(
        &mut k,
        body,
        [8.748920689709907, 13.546329314416855, -19.68605577656384],
        [-0.30540017954411686, -0.512867858322625, 0.8023074786102802],
        1.3310884147113549,
    );
    let body = grown_by(&mut k, body, 0.30438067823287107, true);
    exact(&k, body);
    sound(&mut k, body);
}

/// A rounded outline joined by a torus, grown sharp (seed 303, case 231 of 400): the torus's
/// seam round its tube ended on a vertex put on its other seam's line, 0.8 mm off.
#[test]
fn a_torus_boss_grown_sharp_keeps_its_seam_s_ends_on_it() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(-3.169674977695488, 4.6856549580602165),
        Point2::new(-4.466568010893269, -2.8624631699978695),
        Point2::new(-1.4636675880011862, -5.73928667267675),
        Point2::new(4.873910543307954, -1.7048793339899877),
        Point2::new(2.1854098845776617, 5.411067671308298),
    ];
    let body = k
        .extrude(
            &Profile::new(Plane::top(), vec![rounded(&p, 0.32020532100224725)]),
            Extent::Blind(9.649482242440456),
        )
        .unwrap()
        .bodies[0];
    let boss = placed_as(
        &mut k,
        Primitive::torus(
            Point3::origin(),
            Vector3::z(),
            3.4390755791778007,
            1.0681790237463509,
        ),
        [
            [
                -0.43627909303593126,
                -0.48801563330174613,
                0.7559770463663835,
            ],
            [
                -0.7946676812781134,
                -0.18513969071150344,
                -0.5781233183805303,
            ],
            [
                0.42209457389524974,
                -0.8529736435414315,
                -0.3070376753948008,
            ],
        ],
        [-0.4483395324644244, 1.4113618991699353, -0.6766281716462885],
    );
    let body = k.boolean(BoolOp::Union, body, &[boss]).unwrap().bodies[0];
    let body = grown_by(&mut k, body, 0.23063581117339482, true);
    exact(&k, body);
    sound(&mut k, body);
}

/// A chamfered, drilled prism shelled (seed 101, case 8 of 400): the cavity's faces are cut by
/// half-spaces' boxes a hundred times the part, and the cuts ran scaled down with them.
#[test]
fn a_small_part_shelled_is_as_exact_as_it_was() {
    let mut k = NativeKernel::new();
    let p = [
        Point2::new(2.7138754995733856, -3.0134755088246683),
        Point2::new(3.790173413412857, 1.5748953299673387),
        Point2::new(1.0314233735961436, 3.875908018213163),
        Point2::new(-2.0009369775310635, 3.500078498777319),
        Point2::new(-4.09830886516309, -0.4339495546464354),
        Point2::new(-0.570694262688419, -3.9646783408440953),
    ];
    let body = prism(&mut k, &p, 5.069479955251631);
    let body = k
        .chamfer(
            body,
            &[EdgeId(0)],
            ChamferSpec::EqualDistance(0.23170267217216078),
        )
        .unwrap()
        .bodies[0];
    let body = drilled(
        &mut k,
        body,
        [-9.692086171623028, 20.800009880388796, -18.350309060101644],
        [0.3484591614530594, -0.6276351719937013, 0.696168301257582],
        1.5731013816296302,
    );
    let body = k
        .shell(body, &[FaceId(4)], 0.28106650056151294)
        .unwrap()
        .bodies[0];
    exact(&k, body);
    sound(&mut k, body);
}

/// A tube inside a wider round, their axes askew, touching at one point (case 1 of 400, a
/// grown round's edge tube): the two curves cross there, and the march through the crossing
/// left curves of thousands of poles.
#[test]
fn cylinders_touching_at_a_point_meet_in_two_loops_from_it() {
    use cadrs_kernel::native::curve::Curve;
    use cadrs_kernel::native::math::{Bbox, Frame};
    use cadrs_kernel::native::surface::Surface;
    let tube = Surface::Cylinder {
        f: Frame {
            o: Point3::new(0.004391045437224461, 8.78561668583517, -3.6527952946181372),
            x: Vector3::new(
                0.31060644099054296,
                -std::f64::consts::FRAC_1_SQRT_2,
                0.6352351051502022,
            ),
            y: Vector3::new(
                0.31060644099054296,
                std::f64::consts::FRAC_1_SQRT_2,
                0.6352351051502022,
            ),
            z: Vector3::new(-0.8983581009989151, 0.0, 0.43926384140926433),
        },
        r: 0.3296384549256922,
    };
    let round = Surface::Cylinder {
        f: Frame {
            o: Point3::new(2.1088181143513958, 8.380418752323243, -3.5776239681102666),
            x: Vector3::new(0.0, 1.0, 0.0),
            y: Vector3::new(0.035697799032054445, 0.0, -0.9993626304521633),
            z: Vector3::new(-0.9993626304521633, 0.0, -0.035697799032054445),
        },
        r: 0.7348363884376189,
    };
    let mut bb = Bbox::empty();
    bb.add(&Point3::new(-1.0, 8.0, -4.7));
    bb.add(&Point3::new(1.0, 10.0, -2.7));
    let curves = cadrs_kernel::native::ssi::surface_surface(
        &tube,
        ((0.0, TAU), (-1.5, 1.5)),
        &round,
        ((0.0, TAU), (0.5, 3.5)),
        &bb,
    );
    assert!(!curves.is_empty());
    for c in &curves {
        if let Curve::Nurbs(n) = &c.c {
            assert!(n.cps.len() < 1000, "{} poles", n.cps.len());
        }
        for i in 0..=200 {
            let p = c.c.point(c.t0 + (c.t1 - c.t0) * i as f64 / 200.0);
            let off = tube.distance(&p).max(round.distance(&p));
            assert!(off <= cadrs_kernel::native::tol::CONFUSION, "{off:e} off");
        }
    }
}

/// As [`compare`], the volume alone (for shapes whose area has no short closed form).
fn compare_volume(
    k: &NativeKernel,
    made: Result<OpResult>,
    want: f64,
    about: &str,
) -> Option<String> {
    let made = match made {
        Ok(made) => made,
        Err(e) => return Some(format!("{about}: {e}")),
    };
    if let Some(why) = meta_common::invalid(k, &made.bodies) {
        return Some(format!("{about}: {why}"));
    }
    let got = measured(k, &made.bodies).0;
    off(got, want).then(|| {
        format!(
            "{about}: volume {got} against {want} ({:e})",
            got / want - 1.0
        )
    })
}

/// The flat face of `body` facing `n`.
fn flat_face(k: &NativeKernel, body: BodyId, n: Vector3<f64>) -> FaceId {
    k.faces(body)
        .unwrap()
        .into_iter()
        .find(|f| f.plane.is_some_and(|pl| pl.normal.dot(&n) > 1.0 - 1e-9))
        .expect("a face that way")
        .id
}

/// The block x 0…l, y 0…w from z = 0 up to the plane z = h + a·x + b·y, and that plane's normal.
fn under_a_leaning_top(k: &mut NativeKernel, [l, w, h, a, b]: [f64; 5]) -> (BodyId, Vector3<f64>) {
    let p = |x, y| Point2::new(x, y);
    let high = 2.0 * (h + a.abs() * l + b.abs() * w) + 10.0;
    let tall = prism(k, &[p(0.0, 0.0), p(l, 0.0), p(l, w), p(0.0, w)], high);
    let nm = Vector3::new(-a, -b, 1.0).normalize();
    let cut = Plane {
        origin: Point3::new(0.0, 0.0, h),
        x_dir: Unit::new_normalize(Vector3::new(1.0, 0.0, a)),
        normal: Unit::new_normalize(nm),
    };
    let s = 4.0 * (l + w + high);
    let above = k
        .extrude(
            &Profile::new(cut, vec![region(&[p(-s, -s), p(s, -s), p(s, s), p(-s, s)])]),
            Extent::Blind(2.0 * high),
        )
        .unwrap()
        .bodies[0];
    (
        k.boolean(BoolOp::Subtract, tall, &[above]).unwrap().bodies[0],
        nm,
    )
}

/// A full round between the sides y = 0 and y = w over a top leaning across them (z = h + b·y)
/// is the half cylinder of radius w/2 touching all three: the sides end at
/// h + b·w/2 − r·√(1 + b²), and the section loses r²(2√(1 + b²) − π/2). Onshape's, to all its
/// digits, on the plates of #628.
#[test]
fn a_full_round_over_a_top_leaning_across_is_the_cylinder_touching_all_three() {
    run("full round over a top leaning across", |r| {
        let (w, l) = (r.range(1.0, 8.0), r.range(3.0, 20.0));
        let b = r.range(-1.5, 1.5);
        let h = w * (1.5 + b.abs()) + r.range(1.0, 10.0);
        let mut k = NativeKernel::new();
        let (body, nm) = under_a_leaning_top(&mut k, [l, w, h, 0.0, b]);
        let about = format!("w {w}, l {l}, h {h}, b {b}");
        let (left, right) = (
            flat_face(&k, body, -Vector3::y()),
            flat_face(&k, body, Vector3::y()),
        );
        let made = k.full_round(body, left, flat_face(&k, body, nm), right);
        let (rad, s) = (w / 2.0, b.hypot(1.0));
        let level = h + b * rad - rad * s;
        let section = w * level + PI * rad * rad / 2.0;
        compare(
            &k,
            made,
            (
                l * section,
                l * w + 2.0 * l * level + l * PI * rad + 2.0 * section,
            ),
            &about,
        )
    });
}

/// The same with the top leaning along the plate too (z = h + a·x + b·y): sheared level along x
/// the round's section is a half ellipse r by r·√(1 + a²), so it takes
/// l·r²(2√(1 + a² + b²) − (π/2)√(1 + a²)).
#[test]
fn a_full_round_over_a_top_leaning_both_ways_takes_a_half_ellipse_less() {
    run("full round over a top leaning both ways", |r| {
        let (w, l) = (r.range(1.0, 8.0), r.range(3.0, 20.0));
        let (a, b) = (r.range(-0.6, 0.6), r.range(-1.5, 1.5));
        let h = w * (1.5 + b.abs()) + a.abs() * l + r.range(1.0, 10.0);
        let mut k = NativeKernel::new();
        let (body, nm) = under_a_leaning_top(&mut k, [l, w, h, a, b]);
        let about = format!("w {w}, l {l}, h {h}, a {a}, b {b}");
        let (left, right) = (
            flat_face(&k, body, -Vector3::y()),
            flat_face(&k, body, Vector3::y()),
        );
        let made = k.full_round(body, left, flat_face(&k, body, nm), right);
        let rad = w / 2.0;
        let whole = l * w * (h + a * l / 2.0 + b * w / 2.0);
        let taken = l * rad * rad * (2.0 * (1.0 + a * a + b * b).sqrt() - PI / 2.0 * a.hypot(1.0));
        compare_volume(&k, made, whole - taken, &about)
    });
}

/// A wall (y = 0, x −50…50, z −40…0, 40 deep) with a plate `t` thick over x −25…25 leaning out
/// of it at `lean` from the level, its lower face leaving the wall at z = −`drop` and its back
/// face the top: #629's shape.
fn leaning_plate(k: &mut NativeKernel, lean: f64, t: f64, drop: f64) -> BodyId {
    let p = |x, y| Point2::new(x, y);
    let low = Plane {
        origin: Point3::new(0.0, 0.0, -40.0),
        ..Plane::top()
    };
    let wall = [p(-50.0, 0.0), p(50.0, 0.0), p(50.0, 40.0), p(-50.0, 40.0)];
    let block = k
        .extrude(&Profile::new(low, vec![region(&wall)]), Extent::Blind(40.0))
        .unwrap()
        .bodies[0];
    // Sketch (u, v) is the model's (y, z), extruded along +x from x = −25.
    let side = Plane {
        origin: Point3::new(-25.0, 0.0, 0.0),
        x_dir: Vector3::y_axis(),
        normal: Vector3::x_axis(),
    };
    let (s, c, len) = (lean.sin(), lean.cos(), 50.0);
    let back = t * s - (drop - t * c) / s * c;
    let outline = [
        p(back, -drop),
        p(back, 0.0),
        p(-len * c + t * s, -drop + len * s + t * c),
        p(-len * c, -drop + len * s),
        p(0.0, -drop),
    ];
    let plate = k
        .extrude(
            &Profile::new(side, vec![region(&outline)]),
            Extent::Blind(50.0),
        )
        .unwrap()
        .bodies[0];
    k.boolean(BoolOp::Union, block, &[plate]).unwrap().bodies[0]
}

/// What a round of radius `r` adds along the upright edge between that wall and the plate's
/// side: at each height the round's section within the side's width there, the lower face
/// cutting the rest off, ∫₀^W (L − w·tan α)(r − √(r² − (r − w)²)) dw with W = min(r, L·cot α).
fn upright_fill(r: f64, lean: f64, drop: f64) -> f64 {
    let t = lean.tan();
    let s0 = r - r.min(drop / t);
    let f1 = |s: f64| s / 2.0 * (r * r - s * s).sqrt() + r * r / 2.0 * (s / r).asin();
    let f2 = |s: f64| -(r * r - s * s).powf(1.5) / 3.0;
    let c0 = drop - r * t;
    c0 * r * (r - s0) + t * r * (r * r - s0 * s0) / 2.0
        - c0 * (f1(r) - f1(s0))
        - t * (f2(r) - f2(s0))
}

/// A round along the upright edge between a wall and a leaning plate's side, from narrower than
/// the side to twice its width: one cylinder, cut off by the plate's lower face where the side
/// ends (Onshape's "allow edge overflow", whose volumes and areas agree on #629's shapes).
#[test]
fn a_round_wider_than_the_face_beside_its_edge_is_cut_by_the_face_beyond() {
    run("round wider than the face beside its edge", |r| {
        let lean = r.range(30.0_f64, 75.0).to_radians();
        let drop = r.range(2.0, 8.0);
        let (lo, hi) = (drop * lean.cos(), drop / lean.cos());
        let t = lo + r.range(0.2, 0.8) * (hi - lo);
        let rad = (drop / lean.tan() * r.range(0.3, 2.0)).min(20.0);
        let sides: &[f64] = match r.below(3) {
            0 => &[1.0],
            1 => &[-1.0],
            _ => &[-1.0, 1.0],
        };
        let mut k = NativeKernel::new();
        let body = leaning_plate(&mut k, lean, t, drop);
        let before = measured(&k, &[body]).0;
        let edges: Vec<EdgeId> = k
            .edges(body)
            .unwrap()
            .iter()
            .filter(|e| {
                (e.start.x - e.end.x).abs() < 1e-9
                    && e.start.y.abs() < 1e-9
                    && e.end.y.abs() < 1e-9
                    && sides.iter().any(|s| (e.start.x - s * 25.0).abs() < 1e-9)
            })
            .map(|e| e.id)
            .collect();
        let about = format!(
            "lean {}°, t {t}, drop {drop}, r {rad}, sides {sides:?}",
            lean.to_degrees()
        );
        if edges.len() != sides.len() {
            return Some(format!("{about}: {} upright edges", edges.len()));
        }
        let made = k.fillet(body, &edges, rad);
        let want = before + sides.len() as f64 * upright_fill(rad, lean, drop);
        compare_volume(&k, made, want, &about)
    });
}

/// A step's riser lower than the round at its foot: the round is cut off by the tread, and adds
/// the part of its section within the riser's height, r·h − (πr²/4 − (s/2)√(r² − s²) −
/// (r²/2)·asin(s/r)) with s = r − h.
#[test]
fn a_round_higher_than_the_riser_it_rolls_on_is_cut_by_the_tread() {
    run("round higher than its riser", |r| {
        let (h, len) = (r.range(0.5, 5.0), r.range(3.0, 25.0));
        let rad = h * r.range(0.4, 2.5);
        // (A round a hair higher than the riser leaves the tread a strip narrower than the
        // kernel resolves, which it drops.)
        if rad > h && rad - (rad * rad - (rad - h) * (rad - h)).sqrt() < 1e-4 {
            return None;
        }
        let (floor, tread) = (rad + r.range(1.0, 10.0), r.range(2.0, 10.0));
        let p = |x, y| Point2::new(x, y);
        // Sketch (u, v) is the model's (y, z): the tread over y 0…tread at z = h, then the floor.
        let side = Plane {
            origin: Point3::origin(),
            x_dir: Vector3::y_axis(),
            normal: Vector3::x_axis(),
        };
        let outline = [
            p(0.0, -5.0),
            p(tread + floor, -5.0),
            p(tread + floor, 0.0),
            p(tread, 0.0),
            p(tread, h),
            p(0.0, h),
        ];
        let mut k = NativeKernel::new();
        let body = k
            .extrude(
                &Profile::new(side, vec![region(&outline)]),
                Extent::Blind(len),
            )
            .unwrap()
            .bodies[0];
        let edges: Vec<EdgeId> = k
            .edges(body)
            .unwrap()
            .iter()
            .filter(|e| {
                [e.start, e.end]
                    .iter()
                    .all(|q| (q.y - tread).abs() < 1e-9 && q.z.abs() < 1e-9)
            })
            .map(|e| e.id)
            .collect();
        let about = format!("riser {h}, r {rad}, tread {tread}, floor {floor}, length {len}");
        let made = k.fillet(body, &edges, rad);
        let (w, s) = (h.min(rad), rad - h.min(rad));
        let section = rad * w
            - (PI * rad * rad / 4.0
                - s / 2.0 * (rad * rad - s * s).sqrt()
                - rad * rad / 2.0 * (s / rad).asin());
        let whole = len * (5.0 * (tread + floor) + h * tread);
        compare_volume(&k, made, whole + len * section, &about)
    });
}

/// An elliptic cylinder a × b cut flat at x = c, its outline the flat and two arcs of the
/// ellipse as rational quadratics (weights 1, w, 1): the flat deleted, the arcs run on round
/// the ellipse to meet, and the cylinder is whole again, πab·h. As B-splines the arcs stopped
/// at their ends and the caps couldn't close; recognised as the ellipse they are, they go on.
#[test]
fn an_elliptic_cylinder_cut_flat_is_whole_once_the_flat_is_deleted() {
    for (a, b, c, h) in [
        (5.0f64, 3.0f64, 4.0f64, 6.0f64),
        (2.0, 7.0, -1.5, 3.0),
        (4.0, 1.0, 0.5, 10.0),
    ] {
        let mut k = NativeKernel::new();
        // The arc from (c, y0) over (−a, 0) and on to (c, −y0), in two halves: each the conic
        // whose tangents at its ends meet at its middle pole (the ellipse's tangent at angle θ
        // is (−a sin θ, b cos θ)).
        let t0 = (c / a).acos();
        let at = |t: f64| Point2::new(a * t.cos(), b * t.sin());
        let half = |s: f64, e: f64| {
            let (p, q) = (at(s), at(e));
            let m = 0.5 * (e - s);
            let apex = at(s + m) * (1.0 / m.cos());
            Curve2::Spline {
                degree: 2,
                knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                poles: vec![p, apex, q],
                weights: vec![1.0, m.cos(), 1.0],
                source: None,
            }
        };
        let segs = vec![
            Curve2::Line {
                a: at(-t0),
                b: at(t0),
                source: None,
            },
            half(t0, PI),
            half(PI, TAU - t0),
        ];
        let base = k
            .extrude(
                &Profile::of(Plane::top(), vec![Loop::new(segs)]),
                Extent::Blind(h),
            )
            .unwrap()
            .bodies[0];
        let flat = k.face_at(base, Point3::new(c, 0.0, 0.5 * h)).unwrap();
        let whole = k
            .delete_faces(base, &[flat])
            .unwrap_or_else(|e| panic!("{a} × {b} at {c}: {e}"))
            .bodies[0];
        assert!(k.get(whole).unwrap().check().is_empty());
        let v = k.mass_properties(whole).unwrap().volume;
        let want = PI * a * b * h;
        assert!(
            (v - want).abs() < 1e-9 * want,
            "{a} × {b} at {c}: {v} against {want}"
        );
    }
}

/// A ball of radius r cut flat at z = c above its middle, its sphere moved in by d past the flat
/// (r − d < c):
/// the moved sphere no longer reaches the flat, which goes, and the ball of radius r − d is
/// left. The corner where the sphere met the flat had no point to go to.
#[test]
fn a_ball_cut_flat_with_its_sphere_moved_in_past_the_flat_is_a_ball() {
    for (r, c, d) in [(5.0f64, 4.5f64, 1.0f64), (3.0, 1.0, 2.5), (8.0, 2.0, 6.5)] {
        let mut k = NativeKernel::new();
        let rho = (r * r - c * c).sqrt();
        let up = c.atan2(rho);
        let plane = Plane {
            origin: Point3::origin(),
            x_dir: Unit::new_normalize(Vector3::x()),
            normal: Unit::new_normalize(-Vector3::y()),
        };
        let p = Profile::of(
            plane,
            vec![Loop::new(vec![
                Curve2::Arc {
                    center: Point2::origin(),
                    radius: r,
                    start_angle: -PI / 2.0,
                    sweep: up + PI / 2.0,
                    source: None,
                },
                Curve2::Line {
                    a: Point2::new(rho, c),
                    b: Point2::new(0.0, c),
                    source: None,
                },
                Curve2::Line {
                    a: Point2::new(0.0, c),
                    b: Point2::new(0.0, -r),
                    source: None,
                },
            ])],
        );
        let axis = Axis {
            origin: Point3::origin(),
            dir: Unit::new_normalize(Vector3::z()),
        };
        let cut = k
            .revolve_with(&p, &RevolveSpec::solid(axis, None))
            .unwrap()
            .bodies[0];
        let sphere = k.face_at(cut, Point3::new(0.0, 0.0, -r)).unwrap();
        let spec = OffsetSpec {
            distance: 0.0,
            faces: vec![(sphere, -d)],
            sharp: true,
        };
        let ball = k
            .offset(cut, &spec)
            .unwrap_or_else(|e| panic!("r {r} cut at {c}, in {d}: {e}"))
            .bodies[0];
        assert!(k.get(ball).unwrap().check().is_empty());
        let m = k.mass_properties(ball).unwrap();
        let s = r - d;
        let want = 4.0 / 3.0 * PI * s.powi(3);
        assert!(
            (m.volume - want).abs() < 1e-9 * want,
            "r {r} cut at {c}, in {d}: {} against {want}",
            m.volume
        );
        assert_eq!(k.faces(ball).unwrap().len(), 1);
    }
}

/// A sheet that misses a body cuts nothing: their section has no edges. (The section of bodies
/// whose boxes are apart was the first body whole, its edges taken for the cut's.)
#[test]
fn a_sheet_past_a_body_cuts_no_section() {
    use cadrs_kernel::native::{boolean, ops};
    let mut k = NativeKernel::new();
    let b = k
        .primitive(&Primitive::Box {
            min: Point3::origin(),
            max: Point3::new(1.0, 2.0, 3.0),
        })
        .unwrap()
        .bodies[0];
    let body = k.get(b).unwrap().clone();
    let sheet = ops::plane_sheet(Point3::new(0.0, 0.0, 5.0), Vector3::z(), 10.0);
    match boolean::section(&body, &sheet) {
        Ok(s) => assert!(s.edges.is_empty(), "{} edges", s.edges.len()),
        Err(e) => assert!(matches!(e, KernelError::EmptyResult(_)), "{e}"),
    }
}
