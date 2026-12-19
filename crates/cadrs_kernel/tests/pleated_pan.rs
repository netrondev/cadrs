//! A pleated foil pan: a tapered rounded-rectangle block, its floor's edge rounded, tapered
//! grooves down its long walls and every groove's edges rounded, then shelled open at its top.
//! (A trimmed copy of a loaf pan whose shell ran six minutes and then refused: "the moved faces
//! no longer meet at a corner".)

use std::time::{Duration, Instant};

use cadrs_kernel::native::kernel::NativeKernel;
use cadrs_kernel::native::topo::CheckLevel;
use cadrs_kernel::*;
use nalgebra::{Point2, Point3};

/// The pan's height, and its length, width and corners' radius at the floor and at the top: the
/// outer grooves' rounds run onto the corners' curved walls.
const HEIGHT: f64 = 40.0;
const FLOOR: [f64; 3] = [58.5, 56.0, 19.0];
const TOP: [f64; 3] = [66.5, 64.0, 23.0];
/// The grooves' ends in z, and where they run along the wall.
const ENDS: [f64; 2] = [5.0, 35.5];
const AT: [f64; 3] = [-7.5, 0.0, 7.5];

/// A shell of the trimmed pan takes a second or so (the whole suite beside it, a few); fitting
/// its offsets from cold projections took minutes.
const BUDGET: Duration = Duration::from_secs(60);

fn level(z: f64) -> Plane {
    Plane {
        origin: Point3::new(0.0, 0.0, z),
        ..Plane::top()
    }
}

fn section(z: f64, curves: Vec<Curve2>) -> LoftSection {
    LoftSection::Profile(Profile::new(
        level(z),
        vec![Region {
            outer: Loop { curves },
            holes: vec![],
            source: None,
        }],
    ))
}

fn loft(k: &mut NativeKernel, sections: Vec<LoftSection>) -> BodyId {
    let spec = LoftSpec {
        body: BodyKind::Solid,
        sections,
        start: LoftEnd::default(),
        end: LoftEnd::default(),
        source: 0,
    };
    k.loft_with(&spec).unwrap().bodies[0]
}

/// A rectangle `l` by `w` about the origin, its corners rounded to `r`.
fn rounded([l, w, r]: [f64; 3]) -> Vec<Curve2> {
    let (a, b) = (l / 2.0 - r, w / 2.0 - r);
    let corners = [(a, -b), (a, b), (-a, b), (-a, -b)];
    let turn = std::f64::consts::FRAC_PI_2;
    let on = |i: usize, angle: f64| {
        let (x, y) = corners[i % 4];
        Point2::new(x + r * angle.cos(), y + r * angle.sin())
    };
    (0..4)
        .flat_map(|i| {
            let from = (i as f64 - 1.0) * turn;
            let (x, y) = corners[i];
            [
                Curve2::Arc {
                    center: Point2::new(x, y),
                    radius: r,
                    start_angle: from,
                    sweep: turn,
                    source: None,
                },
                Curve2::Line {
                    a: on(i, from + turn),
                    b: on(i + 1, from + turn),
                    source: None,
                },
            ]
        })
        .collect()
}

/// The pan's block with a groove of radius `r`, its axis `off` outside the wall, at every `AT` of
/// both long walls; and the grooves' edges.
fn pleated(k: &mut NativeKernel, r: f64, off: f64) -> (BodyId, Vec<EdgeInfo>) {
    let block = loft(
        k,
        vec![section(0.0, rounded(FLOOR)), section(HEIGHT, rounded(TOP))],
    );
    let floor: Vec<EdgeId> = k
        .edges(block)
        .unwrap()
        .iter()
        .filter(|e| e.start.z.max(e.end.z).max(e.mid.z) < 1e-9)
        .map(|e| e.id)
        .collect();
    let block = k.fillet(block, &floor, 4.0).unwrap().bodies[0];
    let smooth = k.edges(block).unwrap();
    let wall = |z: f64| (FLOOR[1] + (TOP[1] - FLOOR[1]) * z / HEIGHT) / 2.0;
    let mut tools = Vec::new();
    for side in [-1.0, 1.0] {
        for x in AT {
            let ring = |z: f64| {
                section(
                    z,
                    vec![Curve2::Circle {
                        center: Point2::new(x, side * (wall(z) + off)),
                        radius: r,
                        source: None,
                    }],
                )
            };
            tools.push(loft(k, ENDS.map(ring).into()));
        }
    }
    let body = k.boolean(BoolOp::Subtract, block, &tools).unwrap().bodies[0];
    let grooves: Vec<EdgeInfo> = k
        .edges(body)
        .unwrap()
        .into_iter()
        .filter(|e| smooth.iter().all(|s| (s.mid - e.mid).norm() > 1e-6))
        .collect();
    (body, grooves)
}

/// Those of the grooves' edges that run down the wall.
fn long_edges(grooves: &[EdgeInfo]) -> Vec<EdgeId> {
    let down = |e: &&EdgeInfo| (e.start.z - e.end.z).abs() > (ENDS[1] - ENDS[0]) / 2.0;
    grooves.iter().filter(down).map(|e| e.id).collect()
}

fn sound(k: &NativeKernel, b: BodyId, what: &str) {
    let issues = k.get(b).unwrap().check_with(CheckLevel::Full);
    assert!(issues.is_empty(), "{what}: {issues:?}");
}

/// The body shelled open at its top, inward by the foil's thickness and outward by the coat's:
/// each in time, sound, every face but the opening walled, and as much of it as a wall of even
/// thickness t has: between a surface and its offset, sharp edges mitred and the rim cut level,
/// lie ½t(A₀ + A₁), but for the t³ each corner's and each curved patch's turn adds.
fn shells_evenly(k: &mut NativeKernel, body: BodyId, what: &str) {
    let faces = k.faces(body).unwrap();
    let top = |f: &&FaceInfo| f.kind == SurfaceKind::Plane && (f.center.z - HEIGHT).abs() < 1e-6;
    let open: Vec<FaceId> = faces.iter().filter(top).map(|f| f.id).collect();
    assert_eq!(open.len(), 1, "{what}");
    for (outward, t) in [(false, 0.3), (true, 0.05)] {
        let what = format!("{what}, outward {outward}");
        let spec = ShellSpec {
            remove: open.clone(),
            thickness: t,
            outward,
            hollow: false,
            sharp: true,
            nothing_hollowed: NothingHollowed::Refuse,
        };
        let start = Instant::now();
        let r = k
            .shell_with(body, &spec)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        let took = start.elapsed();
        println!("{what}: {took:?}");
        assert!(took < BUDGET, "{what}: {took:?}");
        assert_eq!(r.bodies.len(), 1, "{what}");
        let out = r.bodies[0];
        sound(k, out, &what);
        let walls = k.faces(out).unwrap();
        assert_eq!(walls.len(), 2 * (faces.len() - 1) + 1, "{what}");
        let rim: f64 = walls.iter().filter(top).map(|f| f.area).sum();
        let m = k.mass_properties(out).unwrap();
        let even = t * (m.surface_area - rim) / 2.0;
        let turns = t.powi(3) * walls.len() as f64;
        assert!(
            (m.volume - even).abs() < turns,
            "{what}: {} of {even} ± {turns}",
            m.volume
        );
    }
}

/// Every edge of every groove rounded.
#[test]
fn a_pan_with_every_pleat_edge_rounded_shells_both_ways() {
    let mut k = NativeKernel::new();
    let (body, grooves) = pleated(&mut k, 1.8, 0.6);
    let all: Vec<EdgeId> = grooves.iter().map(|e| e.id).collect();
    let body = k.fillet(body, &all, 0.6).unwrap().bodies[0];
    sound(&k, body, "rounded");
    shells_evenly(&mut k, body, "0.6 mm");
}

/// Wider grooves, their long edges rounded until little of the lands between them is left: the
/// rounds end on the grooves' flat ends, where their offsets run on past them.
#[test]
fn a_pan_with_wide_pleat_rounds_shells_both_ways() {
    let mut k = NativeKernel::new();
    let (body, grooves) = pleated(&mut k, 2.6, 1.2);
    let long = long_edges(&grooves);
    assert_eq!(long.len(), 4 * AT.len());
    let body = k.fillet(body, &long, 2.0).unwrap().bodies[0];
    sound(&k, body, "rounded");
    shells_evenly(&mut k, body, "2 mm");
}

/// Grooves' long edges rounded at any radius the grooves take: a round for each edge and no
/// sliver beside it, nor an edge so short that it can only be what is left where two curves touch
/// (within the merge distance ε over a chord √(8εL) of an arc as round as the groove's edge is
/// long).
#[test]
fn the_pleats_rounds_leave_no_slivers() {
    for r in [0.6, 0.9, 1.2, 1.5, 2.0] {
        let what = format!("R{r}");
        let mut k = NativeKernel::new();
        let (body, grooves) = pleated(&mut k, 2.6, 1.2);
        let long = long_edges(&grooves);
        let before = k.faces(body).unwrap().len();
        let out = k.fillet(body, &long, r).unwrap().bodies[0];
        sound(&k, out, &what);
        assert_eq!(k.faces(out).unwrap().len(), before + long.len(), "{what}");
        let b = k.get(out).unwrap();
        let lengths = b.edges.iter().filter(|e| !e.degenerate);
        let shortest = lengths
            .map(|e| e.curve.length(e.t[0], e.t[1]))
            .fold(f64::INFINITY, f64::min);
        let touching = (8.0 * 1e-6 * (ENDS[1] - ENDS[0])).sqrt();
        assert!(shortest > touching, "{what}: an edge {shortest} long");
    }
}
