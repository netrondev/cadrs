//! Simple bodies tumbled by the bench's motion, each sweep checked against where the body
//! itself goes: each through the whole tumble as a test, and any share of it for
//! `tools/sweep_ladder.sh -s`.
use crate::sweep_ladder::{banded, tumble, until, witnessed, witnesses};
use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point3, Vector3};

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
        other => panic!("no shape {other}: one of {SHAPES:?}"),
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
    let (r, told) = cadrs_kernel::native::sweep_solid::sweep_solid_exact(&mut k, b, &motion)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let s = r.bodies[0];
    eprintln!(
        "{name}: {} faces, volume {:.9}",
        k.faces(s).unwrap().len(),
        k.mass_properties(s).unwrap().volume
    );
    assert!(
        told.asked > 0 && told.not_one_more == 0 && told.torn == 0 && told.unlike == 0,
        "{name}: {told:?}"
    );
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
