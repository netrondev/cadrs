//! Simple bodies tumbled by the bench's motion, each sweep checked against where the body
//! itself goes: each through the whole tumble as a test, and any share of it for
//! `tools/sweep_ladder.sh -s`.
use crate::sweep_ladder::{banded, tumble, until, witnessed, witnesses};
use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point2, Point3, Unit, Vector3};

/// The shapes [`shape`] knows, simplest first.
pub const SHAPES: [&str; 9] = [
    "box",
    "cylinder",
    "ell",
    "torus",
    "washer",
    "cup",
    "rounded",
    "side_sharp",
    "side",
];

/// Shapes with more to them: a ball and a cone, rounds on a round body, holes, a window
/// through a wall, a body of two, a free-form side.
pub const HARDER: [&str; 9] = [
    "ball",
    "ball_tilted",
    "cone",
    "capsule",
    "drilled",
    "cabin",
    "chimney",
    "bracket",
    "hull",
];

fn one(made: Result<OpResult>) -> BodyId {
    made.unwrap().first().unwrap()
}

/// A shape by its name: about 20 mm long, near the origin; `side` the boat's outline seen from
/// the side ([`crate::sweep_flat::boat`]) as a plate 10 mm thick, `side_sharp` its outer loop
/// with corners for its arcs.
fn body(k: &mut NativeKernel, name: &str) -> BodyId {
    let on = |z: f64, outline: Loop| Profile::of(Plane::xy(z), vec![outline]);
    let block = |k: &mut NativeKernel, z: f64, outline: Loop, depth: f64| {
        k.extrude(&on(z, outline), Extent::Blind(depth))
            .unwrap()
            .first()
            .unwrap()
    };
    let less = |k: &mut NativeKernel, from: BodyId, tool: BodyId| {
        k.boolean(BoolOp::Subtract, from, &[tool])
            .unwrap()
            .first()
            .unwrap()
    };
    let slab = Loop::rectangle(-10.0, -6.0, 10.0, 6.0);
    match name {
        "box" => block(k, 0.0, slab, 8.0),
        "cylinder" => block(k, 0.0, Loop::circle([0.0, 0.0], 6.0), 10.0),
        "ell" => {
            let corners = [
                [-10.0, -6.0],
                [10.0, -6.0],
                [10.0, 0.0],
                [0.0, 0.0],
                [0.0, 6.0],
                [-10.0, 6.0],
            ];
            block(k, 0.0, Loop::polygon(&corners), 8.0)
        }
        "torus" => {
            let axis = Axis::new(Point3::origin(), Vector3::z());
            let section = Profile::of(
                Plane::through_axis(&axis),
                vec![Loop::circle([8.0, 4.0], 3.0)],
            );
            k.revolve_with(&section, &RevolveSpec::solid(axis, None))
                .unwrap()
                .first()
                .unwrap()
        }
        "washer" => {
            let (disc, bore) = (
                block(k, 0.0, Loop::circle([0.0, 0.0], 10.0), 3.0),
                block(k, -1.0, Loop::circle([0.0, 0.0], 6.0), 5.0),
            );
            less(k, disc, bore)
        }
        "cup" => {
            let (outer, hollow) = (
                block(k, 0.0, slab, 8.0),
                block(k, 2.0, Loop::rectangle(-8.0, -4.0, 8.0, 4.0), 8.0),
            );
            less(k, outer, hollow)
        }
        "rounded" => {
            let sharp = block(k, 0.0, slab, 8.0);
            let edges: Vec<EdgeId> = k.edges(sharp).unwrap().iter().map(|e| e.id).collect();
            k.fillet(sharp, &edges, 2.0).unwrap().first().unwrap()
        }
        "side" | "side_sharp" => {
            let mut outline = crate::sweep_flat::boat();
            outline.plane.origin.y = 5.0;
            if name == "side_sharp" {
                let region = &mut outline.regions[0];
                region.holes.clear();
                // (A line across each arc's ends, the fillet's a corner.)
                let ends: Vec<_> = region.outer.curves.iter().map(Curve2::start).collect();
                region.outer = Loop::polygon(&ends.iter().map(|q| [q.x, q.y]).collect::<Vec<_>>());
            }
            k.extrude(&outline, Extent::Blind(10.0))
                .unwrap()
                .first()
                .unwrap()
        }
        "ball" => one(k.primitive(&Primitive::Sphere {
            center: Point3::new(0.0, 0.0, 6.0),
            radius: 7.0,
            axis: Unit::new_normalize(Vector3::z()),
            seam: Unit::new_normalize(Vector3::x()),
        })),
        // (The same ball, its poles off the upright: on no contact at the motion's ends.)
        "ball_tilted" => one(k.primitive(&Primitive::Sphere {
            center: Point3::new(0.0, 0.0, 6.0),
            radius: 7.0,
            axis: Unit::new_normalize(Vector3::new(0.3, 0.5, 1.0)),
            seam: Unit::new_normalize(Vector3::new(1.0, 0.0, -0.3)),
        })),
        "cone" => one(k.primitive(&Primitive::Cone {
            base: Point3::origin(),
            axis: Unit::new_normalize(Vector3::z()),
            base_radius: 8.0,
            top_radius: 3.0,
            height: 10.0,
        })),
        "capsule" => {
            let sharp = block(k, 0.0, Loop::circle([0.0, 0.0], 6.0), 10.0);
            let edges: Vec<EdgeId> = k.edges(sharp).unwrap().iter().map(|e| e.id).collect();
            k.fillet(sharp, &edges, 2.0).unwrap().first().unwrap()
        }
        "drilled" => {
            let (plate, bore) = (
                block(k, 0.0, slab, 8.0),
                block(k, -1.0, Loop::circle([3.0, 0.0], 3.0), 10.0),
            );
            less(k, plate, bore)
        }
        // (A box hollowed from above, a window through one wall.)
        "cabin" => {
            let (outer, hollow) = (
                block(k, 0.0, slab, 8.0),
                block(k, 2.0, Loop::rectangle(-8.0, -4.0, 8.0, 4.0), 8.0),
            );
            let cup = less(k, outer, hollow);
            let window = one(k.primitive(&Primitive::Box {
                min: Point3::new(-4.0, -7.0, 4.0),
                max: Point3::new(4.0, -3.0, 7.0),
            }));
            less(k, cup, window)
        }
        // (A block with a bored stack standing on it.)
        "chimney" => {
            let base = block(k, 0.0, slab, 4.0);
            let stack = block(k, 3.0, Loop::circle([4.0, 0.0], 4.0), 9.0);
            let whole = k
                .boolean(BoolOp::Union, base, &[stack])
                .unwrap()
                .first()
                .unwrap();
            let bore = block(k, 6.0, Loop::circle([4.0, 0.0], 2.5), 8.0);
            less(k, whole, bore)
        }
        // (An ell with a hole through one arm, the corner between its arms rounded.)
        "bracket" => {
            let corners = [
                [-10.0, -6.0],
                [10.0, -6.0],
                [10.0, 0.0],
                [0.0, 0.0],
                [0.0, 6.0],
                [-10.0, 6.0],
            ];
            let ell = block(k, 0.0, Loop::polygon(&corners), 8.0);
            let bore = block(k, -1.0, Loop::circle([-5.0, 0.0], 2.5), 10.0);
            let holed = less(k, ell, bore);
            // (The upright edge at the inside corner.)
            let inner: Vec<EdgeId> = k
                .edges(holed)
                .unwrap()
                .iter()
                .filter(|e| {
                    let (a, z) = (e.start, e.end);
                    a.x.abs() < 1e-9 && a.y.abs() < 1e-9 && z.x.abs() < 1e-9 && z.y.abs() < 1e-9
                })
                .map(|e| e.id)
                .collect();
            assert_eq!(inner.len(), 1, "the bracket's inside corner");
            k.fillet(holed, &inner, 2.0).unwrap().first().unwrap()
        }
        // (A boat's plan: two free curves from a flat stern to a pointed bow.)
        "hull" => {
            let p = |x: f64, y: f64| Point2::new(x, y);
            let port = Curve2::Bezier {
                poles: [p(-10.0, 5.0), p(-2.0, 8.0), p(6.0, 6.0), p(12.0, 0.0)],
                source: None,
            };
            let starboard = Curve2::Bezier {
                poles: [p(12.0, 0.0), p(6.0, -6.0), p(-2.0, -8.0), p(-10.0, -5.0)],
                source: None,
            };
            let stern = Curve2::Line {
                a: p(-10.0, -5.0),
                b: p(-10.0, 5.0),
                source: None,
            };
            let outline = Loop {
                curves: vec![stern, port, starboard],
            };
            block(k, 0.0, outline, 7.0)
        }
        other => panic!("no shape {other}: one of {SHAPES:?} or {HARDER:?}"),
    }
}

/// `CADRS_SHAPE=<name>` (one of [`SHAPES`]) swept by the first `CADRS_UNTIL` of the bench's
/// tumble; `CADRS_WITNESSES=<n>` checks the solid at points
/// ([`crate::sweep_ladder::witnessed`]), `CADRS_STEP_OUT=<file>` keeps its STEP.
#[test]
#[ignore = "a debugging aid: tools/sweep_ladder.sh -s runs it"]
fn shape() {
    let mut k = NativeKernel::new();
    let b = body(&mut k, &std::env::var("CADRS_SHAPE").unwrap());
    eprintln!(
        "part: {} faces, {} edges, volume {:.6}",
        k.faces(b).unwrap().len(),
        k.edges(b).unwrap().len(),
        k.mass_properties(b).unwrap().volume
    );
    let motion = tumble(until());
    banded(&k, b, &motion);
    if std::env::var("CADRS_BAND_ONLY").is_ok() {
        return;
    }
    let t0 = std::time::Instant::now();
    match k.sweep_solid(b, &motion) {
        Ok(r) => {
            let s = r.bodies[0];
            eprintln!(
                "part: swept in {:?}, {} faces, volume {:.6}",
                t0.elapsed(),
                k.faces(s).unwrap().len(),
                k.mass_properties(s).unwrap().volume
            );
            if witnesses() > 0 {
                witnessed(&k, b, s, &motion, witnesses());
            }
            if let Ok(out) = std::env::var("CADRS_STEP_OUT") {
                std::fs::write(out, k.export_step(&[s]).unwrap()).unwrap();
            }
        }
        Err(e) => eprintln!("part: refused in {:?}: {e:?}", t0.elapsed()),
    }
}

/// A shape swept by the whole tumble through the contact set alone: a solid that holds every
/// point the body passes through and no other, at 400 points of its box and as many of the
/// body's; and across every piece whose count was asked on both sides, the count one more
/// on its high side (each sheet adds one span of time on the side its body moves into).
fn whole(name: &str) {
    let mut k = NativeKernel::new();
    let b = body(&mut k, name);
    let motion = tumble(1.0);
    let t0 = std::time::Instant::now();
    let (r, told) = cadrs_kernel::native::sweep_solid::sweep_solid_exact(&mut k, b, &motion)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let took = t0.elapsed().as_secs_f64();
    let s = r.bodies[0];
    eprintln!(
        "{name}: {} faces, volume {:.9}, swept in {took:.2} s",
        k.faces(s).unwrap().len(),
        k.mass_properties(s).unwrap().volume
    );
    assert!(
        told.asked > 0 && told.not_one_more == 0 && told.torn == 0 && told.unlike == 0,
        "{name}: {told:?}"
    );
    // (`CADRS_SWEEP_ONLY_TIMED`: the sweep alone, for measuring it.)
    if std::env::var_os("CADRS_SWEEP_ONLY_TIMED").is_some() {
        return;
    }
    let (lacks, over) = witnessed(&k, b, s, &motion, 400);
    assert!(
        lacks.is_empty() && over.is_empty(),
        "{name}: {} points the body passes through lie outside the solid, {} within it the body never reaches",
        lacks.len(),
        over.len()
    );
}

#[test]
fn box_whole() {
    whole("box");
}

#[test]
fn cylinder_whole() {
    whole("cylinder");
}

#[test]
fn ell_whole() {
    whole("ell");
}

#[test]
fn torus_whole() {
    whole("torus");
}

#[test]
fn washer_whole() {
    whole("washer");
}

#[test]
fn cup_whole() {
    whole("cup");
}

#[test]
fn rounded_whole() {
    whole("rounded");
}

#[test]
fn side_sharp_whole() {
    whole("side_sharp");
}

#[test]
fn side_whole() {
    whole("side");
}

#[test]
fn ball_whole() {
    whole("ball");
}

#[test]
fn ball_tilted_whole() {
    whole("ball_tilted");
}

#[test]
fn cone_whole() {
    whole("cone");
}

#[test]
fn capsule_whole() {
    whole("capsule");
}

#[test]
fn drilled_whole() {
    whole("drilled");
}

#[test]
fn cabin_whole() {
    whole("cabin");
}

#[test]
fn chimney_whole() {
    whole("chimney");
}

#[test]
fn bracket_whole() {
    whole("bracket");
}

#[test]
fn hull_whole() {
    whole("hull");
}
