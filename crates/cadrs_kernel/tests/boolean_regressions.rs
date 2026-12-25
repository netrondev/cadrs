//! Booleans that once left wrong topology, each reduced to its simplest shape, and what was
//! built on them.

use cadrs_kernel::native::*;
use cadrs_kernel::*;
use nalgebra::{Point2, Point3, Vector3};
use std::f64::consts::PI;

fn region(curves: Vec<Curve2>) -> Region {
    Region {
        outer: Loop { curves },
        holes: vec![],
        source: None,
    }
}

/// The XZ plane, its sketch y along +Z.
fn front() -> Plane {
    Plane {
        origin: Point3::origin(),
        x_dir: Vector3::x_axis(),
        normal: -Vector3::y_axis(),
    }
}

/// A rod of radius 12 on the front plane, extruded by `depth`, its circle about a point 23 from
/// the origin at angle `a` (touching the circle of radius 35 inside), split 2e-6 along from where
/// they touch: a sketch's corner on both circles, as tangent circles leave it.
fn rod_touching_inside(k: &mut NativeKernel, a: f64, depth: f64) -> BodyId {
    let c = Point2::new(23.0 * a.cos(), 23.0 * a.sin());
    let t = a + 2e-6 / 12.0;
    let arc = |s: f64| Curve2::Arc {
        center: c,
        radius: 12.0,
        start_angle: s,
        sweep: PI,
        source: None,
    };
    let profile = Profile::new(front(), vec![region(vec![arc(t), arc(t + PI)])]);
    k.extrude(&profile, Extent::Blind(depth)).unwrap().bodies[0]
}

/// A half disc of radius 35 revolved half a turn about its straight side (a hemisphere whose
/// flat face is the profile's plane), united with [`rod_touching_inside`] extruded into it.
fn hemisphere_and_rod(k: &mut NativeKernel, a: f64) -> BodyId {
    let (s, n) = (Point2::new(0.0, -35.0), Point2::new(0.0, 35.0));
    let half = vec![
        Curve2::Line {
            a: s,
            b: n,
            source: None,
        },
        Curve2::Arc {
            center: Point2::origin(),
            radius: 35.0,
            start_angle: PI / 2.0,
            sweep: -PI,
            source: None,
        },
    ];
    let axis = Axis {
        origin: Point3::origin(),
        dir: Vector3::z_axis(),
    };
    let ball = k
        .revolve(&Profile::new(front(), vec![region(half)]), axis, PI)
        .unwrap()
        .bodies[0];
    let rod = rod_touching_inside(k, a, -10.0);
    k.boolean(BoolOp::Union, ball, &[rod]).unwrap().bodies[0]
}

/// The union's edges, none shorter than a micron (but the poles' points), and its check.
fn assert_no_splinters(k: &NativeKernel, out: BodyId, what: &str) {
    let short: Vec<f64> = k
        .edges(out)
        .unwrap()
        .iter()
        .map(|e| e.length)
        .filter(|&l| l > 0.0 && l < 1e-4)
        .collect();
    assert!(short.is_empty(), "{what}: edges {short:?} long");
    let issues = k.get(out).unwrap().check_with(topo::CheckLevel::Full);
    assert!(issues.is_empty(), "{what}: {issues:?}");
}

/// [`hemisphere_and_rod`]: the sphere and the rod's cylinder are tangent where they touch, and
/// the rod's corner 2e-6 along is that point, not a second vertex with an edge to it.
#[test]
fn rod_into_a_hemisphere_touching_its_rim_leaves_no_splinter() {
    for deg in [-60.0f64, -15.0, 15.0, 60.0] {
        let mut k = NativeKernel::new();
        let out = hemisphere_and_rod(&mut k, deg.to_radians());
        assert_no_splinters(&k, out, &format!("at {deg}°"));
    }
}

/// The same rod under a disc of radius 35: its circle's rim is a closed edge, and the rod's
/// corner on it is found anywhere along it, not only within the edge's chord (none, its ends one
/// vertex).
#[test]
fn rod_under_a_disc_touching_its_rim_leaves_no_splinter() {
    let disc = Curve2::Circle {
        center: Point2::origin(),
        radius: 35.0,
        source: None,
    };
    for deg in [75.0f64, 100.0, 222.0] {
        let mut k = NativeKernel::new();
        let top = k
            .extrude(
                &Profile::new(front(), vec![region(vec![disc.clone()])]),
                Extent::Blind(-10.0),
            )
            .unwrap()
            .bodies[0];
        let rod = rod_touching_inside(&mut k, deg.to_radians(), 10.0);
        let out = k.boolean(BoolOp::Union, top, &[rod]).unwrap().bodies[0];
        assert_no_splinters(&k, out, &format!("at {deg}°"));
    }
}

/// The curve where [`hemisphere_and_rod`]'s sphere meets its rod, rounded: it ends where the
/// two are tangent, the strip pinching to a point there. Refining it there added a station that
/// a neighbour gave way to, back and forth, never stalling.
#[test]
fn round_of_a_curve_ending_where_its_faces_turn_tangent_settles() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut k = NativeKernel::new();
        let a = 75f64.to_radians();
        let out = hemisphere_and_rod(&mut k, a);
        let touch = Point3::new(35.0 * a.cos(), 0.0, 35.0 * a.sin());
        let curves: Vec<EdgeId> = k
            .edges(out)
            .unwrap()
            .iter()
            .filter(|e| e.length > 1.0 && !matches!(e.curve, CurveKind::Circle | CurveKind::Line))
            .filter(|e| (e.start - touch).norm().min((e.end - touch).norm()) < 1e-4)
            .map(|e| e.id)
            .collect();
        assert_eq!(curves.len(), 2);
        for e in curves {
            let r = k.fillet(out, &[e], 1.0).map(|o| {
                k.get(o.bodies[0])
                    .unwrap()
                    .check_with(topo::CheckLevel::Full)
            });
            let _ = tx.send((e, r.map_err(|e| e.to_string())));
        }
    });
    for _ in 0..2 {
        let (e, r) = rx
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("still rounding after 60 s");
        let issues = r.unwrap_or_else(|err| panic!("edge {}: {err}", e.0));
        assert!(issues.is_empty(), "edge {}: {issues:?}", e.0);
    }
}

/// Two rods of one radius, the second shifted a tenth of a millimetre and turned a hair (a sketch
/// on a face whose plane is single-precision noise off): their axes cross hundreds of metres
/// away, so one of the ellipses they meet in is up to a hundred kilometres long. The union's
/// curves stay within the kernel's size box, so a file of it reads back.
#[test]
fn rods_of_one_radius_turned_a_hair_unite_within_the_size_box() {
    let union = |tilt: f64| {
        let mut k = NativeKernel::new();
        let mut rod = |base: Point3<f64>, axis: Vector3<f64>| {
            k.primitive(&Primitive::Cylinder {
                base,
                axis: nalgebra::Unit::new_normalize(axis),
                radius: 23.5,
                height: 50.0,
            })
            .unwrap()
            .bodies[0]
        };
        let a = rod(Point3::origin(), Vector3::y());
        let b = rod(
            Point3::new(0.0, 30.0, 0.0966),
            Vector3::new(0.0, tilt.cos(), tilt.sin()),
        );
        let out = (k.boolean(BoolOp::Union, a, &[b]))
            .map_err(|e| e.to_string())?
            .bodies[0];
        let issues = k.get(out).unwrap().check_with(topo::CheckLevel::Full);
        if !issues.is_empty() {
            return Err(format!("{issues:?}"));
        }
        let v = k.mass_properties(out).unwrap().volume;
        Ok((k, out, v))
    };
    let (_, _, straight) = union(0.0).unwrap();
    let mut wrong = Vec::new();
    for tilt in [1e-7, 3.875e-7, -3.875e-7, 1e-6, 1e-5, 1e-4] {
        let (mut k, out, v) = match union(tilt) {
            Ok(made) => made,
            Err(e) => {
                wrong.push(format!("tilt {tilt:e}: {e}"));
                continue;
            }
        };
        if (v - straight).abs() > 1e4 * tilt.abs() + 1e-3 {
            wrong.push(format!("tilt {tilt:e}: {v} vs {straight}"));
        }
        wrong.extend(
            (k.get(out).unwrap().size_issue(tol::SIZE)).map(|why| format!("tilt {tilt:e}: {why}")),
        );
        let file = k.export_step(&[out]).unwrap();
        match k.import_step(&file) {
            Ok(back) => {
                let w = k.mass_properties(back[0]).unwrap().volume;
                if (w - v).abs() > 1e-8 * v {
                    wrong.push(format!("tilt {tilt:e}: read back as {w}, not {v}"));
                }
            }
            Err(e) => wrong.push(format!("tilt {tilt:e}: {e}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A small hole in a large part reaches it: what a cut takes is weighed against the tool, not
/// against the part (a pocket 12 across and 5 deep is under a millionth of a bed 2 m long). The
/// two ways of telling agree, |a| − |a − b| = |b| for a tool all inside, and a tool that only
/// stands on the bed takes nothing.
#[test]
fn a_small_cut_reaches_a_large_part() {
    let rect = |w: f64, h: f64| {
        let p = [(-w, -h), (w, -h), (w, h), (-w, h)].map(|(x, y)| Point2::new(x / 2.0, y / 2.0));
        let side = |i: usize| Curve2::Line {
            a: p[i],
            b: p[(i + 1) % 4],
            source: None,
        };
        region((0..4).map(side).collect())
    };
    let at = |z: f64| Plane {
        origin: Point3::new(0.0, 0.0, z),
        x_dir: Vector3::x_axis(),
        normal: Vector3::z_axis(),
    };
    let circle = region(vec![Curve2::Circle {
        center: Point2::new(700.0, 300.0),
        radius: 6.0,
        source: None,
    }]);
    let mut k = NativeKernel::new();
    let bed = Profile::new(at(0.0), vec![rect(2000.0, 1200.0)]);
    let bed = k.extrude(&bed, Extent::Blind(300.0)).unwrap().bodies[0];
    let hole = Profile::new(at(295.0), vec![circle.clone()]);
    let hole = k.extrude(&hole, Extent::Blind(5.0)).unwrap().bodies[0];
    let post = Profile::new(at(300.0), vec![circle]);
    let post = k.extrude(&post, Extent::Blind(5.0)).unwrap().bodies[0];
    assert!(k.cut_reaches(bed, hole).unwrap());
    assert!(k.overlaps(bed, hole).unwrap());
    assert!(!k.cut_reaches(bed, post).unwrap());
    assert!(!k.overlaps(bed, post).unwrap());
    // The post stands on the bed, joined to it: the union kept tells that nothing is shared.
    assert!(k.joins(bed, post).unwrap());
    assert!(!k.overlaps(bed, post).unwrap());
    let v = |k: &NativeKernel, b| k.mass_properties(b).unwrap().volume;
    let cut = k.boolean(BoolOp::Subtract, bed, &[hole]).unwrap().bodies[0];
    let taken = v(&k, bed) - v(&k, cut);
    assert!((taken - v(&k, hole)).abs() < 1e-9 * v(&k, bed), "{taken}");
}
