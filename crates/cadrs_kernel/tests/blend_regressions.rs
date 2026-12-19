//! Blends from models that failed in the app (their input bodies dumped with `CADRS_DUMP_DIR`).

use cadrs_kernel::native::*;
use cadrs_kernel::*;

/// A 2 mm chamfer along a round cut's rim, which runs over the top face, down two 5 mm fillets
/// and the side face: the contacts cross from the fillets onto the flat faces, and the sections
/// on either side of each crossing must agree (the boolean left an open shell).
#[test]
fn chamfer_over_fillets() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/chamfer_over_fillets.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let edges = [14, 16, 22, 25, 26].map(EdgeId);
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::EqualDistance(2.0)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    // About the chain's length (176 mm) times the section (2 mm² where the faces are square,
    // 1.5 down the side where the pocket meets it at 49°), less where it bends. The local
    // chamfer builds it (the piece a hair long by edge 26's roll at its end goes, its sections
    // the neighbour's): its rails through the contacts of the ball d·tan(θ/2), as everywhere.
    // The blend tool measures d round the pocket's face instead: 323.15, the two differing by
    // a sliver along the side's two vertical rims.
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((316.0..316.7).contains(&removed), "{removed}");
    // The chamfer ends flush with the round cut's floor (z = 15.5) instead of digging into it:
    // the floor only gains the chamfer's two end sections (under 2 mm² each).
    let floor = |id: BodyId| -> f64 {
        k.faces(id)
            .unwrap()
            .iter()
            .filter(|f| f.kind == SurfaceKind::Plane && (f.center.z - 15.5).abs() < 1e-6)
            .map(|f| f.area)
            .sum()
    };
    let gained = floor(out) - floor(b);
    assert!(
        gained > 0.0 && gained < 4.0,
        "floor area {} -> {}",
        floor(b),
        floor(out)
    );
}

/// The same model's top arc alone (Tangent propagation off): the chamfer stops square at the
/// arc's ends, where the rim runs on smoothly over the fillets, instead of running on past them.
#[test]
fn chamfer_stops_where_the_chain_runs_on() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/chamfer_over_fillets.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let r = k
        .chamfer_with(
            b,
            &[EdgeId(22)],
            &ChamferOpts::new(ChamferSpec::EqualDistance(2.0)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    // The arc (103.5 mm) times the section (2 mm², about 3% more for the section's offset from
    // the round cut's axis).
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((207.0..216.0).contains(&removed), "{removed}");
}

/// A 2 mm chamfer round a block's top: an outline with a notch (two inside corners) and a
/// rectangular hole (four more). Each pair of chamfers meets on the plane bisecting its corner:
/// a mitre at the convex corners, a valley at the inside ones. Exact volume: the section
/// (2 mm²) along the outline offset d/3 into the material (2d/3 shorter at a convex corner,
/// longer at an inside one); and no faces but the 14 the block had and the 12 chamfers.
#[test]
fn chamfer_inside_corners() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/chamfer_inside_corners.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let edges = [2, 6, 9, 12, 15, 18, 21, 23, 26, 30, 33, 35].map(EdgeId);
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::EqualDistance(2.0)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((removed - 855.168388).abs() < 1e-4, "{removed}");
    assert_eq!(k.faces(out).unwrap().len(), 14 + 12);
}

/// The same block chamfered on its notch wall all round (its top and bottom edges cut, the
/// vertical inside corner filled), a top edge and two hole edges. Where the fill meets a cut,
/// the cut's plane runs on over the fill's end; a chamfer ending against an unchamfered wall
/// ends flush, its end part of that wall. No faces but the block's 14 and the 7 chamfers.
#[test]
fn chamfer_mixed_corners() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/chamfer_mixed_corners.body")).unwrap());
    let edges = [26, 35, 8, 10, 11, 12, 9].map(EdgeId);
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::EqualDistance(2.0)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    assert_eq!(k.faces(out).unwrap().len(), 14 + 7);
    for (one, faces) in [
        (&[11][..], 15),
        (&[12, 11][..], 16),
        (&[10, 11, 12][..], 17),
        (&[26][..], 15),
    ] {
        let ids: Vec<EdgeId> = one.iter().map(|&i| EdgeId(i)).collect();
        let r = k
            .chamfer_with(b, &ids, &ChamferOpts::new(ChamferSpec::EqualDistance(2.0)))
            .unwrap();
        assert_eq!(k.faces(r.bodies[0]).unwrap().len(), faces, "{one:?}");
    }
}

/// A wheel's five spoke windows chamfered 2 mm on both sides (a user's document): each side
/// face is split in two on its plane by a circle the windows' chamfers cross, and the edge list
/// holds an edge between two tangent cylinders. The tangent edge is passed over (as OCCT does),
/// the rails run on across the split onto the plane's other face, and where a window's outer
/// arc lies wholly past the split its strip starts on that face (the crossings of the split
/// circle are found however long it is).
#[test]
fn wheel_window_chamfer() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/docs/wheel_window_chamfer.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let edges = [
        1, 2, 28, 29, 30, 31, 32, 33, 67, 68, 69, 70, 71, 72, 101, 102, 34, 35, 36, 37, 38, 39, 73,
        74, 75, 76, 77, 78, 107, 108, 10, 11, 12, 13, 14, 15, 49, 50, 51, 52, 53, 54, 84, 85, 16,
        17, 18, 19, 20, 21, 55, 56, 57, 58, 59, 60, 92, 93, 22, 23, 24, 25, 26, 27, 61, 62, 63, 64,
        65, 66, 98, 99,
    ]
    .map(EdgeId);
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::EqualDistance(2.0)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    // Ten windows of about 71 mm round, a 2 mm² section.
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((1350.0..1500.0).contains(&removed), "{removed}");
}

/// A pipe snap's edges chamfered 0.5 mm (a user's document), one of them where a cross hole
/// meets the bore: the faces' angle varies along it, so its chamfer is a law of radii (the
/// boolean tool's result wasn't valid).
#[test]
fn pipe_snap_chamfer() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/docs/pipe_snap_chamfer.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let edges = [
        4, 45, 46, 26, 2, 7, 10, 13, 16, 19, 32, 35, 38, 41, 43, 22, 25, 29, 0, 5, 8, 11, 14, 17,
        30, 33, 36, 39, 42, 20, 23, 27, 24, 28, 31, 15, 18, 21,
    ]
    .map(EdgeId);
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::EqualDistance(0.5)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    // OCCT takes 62.45 mm³ off.
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((60.0..65.0).contains(&removed), "{removed}");
}

/// The rims of a cross hole through a D-shaped block filleted 5 mm (a user's document): the
/// hole's axis lies where the block's half cylinder meets its flat sides, so the ball rolls
/// from the cylinder onto the planes. A crossing on the cylinder's far side (its surface goes
/// on round past the face) isn't a roll, nor one whose spine parameter isn't a number (the
/// ball rolled back and forth for ever).
#[test]
fn cross_hole_fillet() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/docs/cross_hole_fillet.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let spec = FilletSpec {
        allow_overflow: true,
        propagate: true,
        ..FilletSpec::radius(5.0)
    };
    let r = k
        .fillet_with(b, &[11, 12, 2, 6].map(EdgeId), &spec)
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    // OCCT takes 1986 mm³ off.
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((1880.0..2040.0).contains(&removed), "{removed}");
}

/// The same document's Chamfer 1 round the opening (its rim edges, by tangent propagation),
/// on the body Fillet 2 left, chamfered 0.5 to 2 by the local chamfer alone: valid, and each
/// taking off about w²/2 a mm of rim (the narrowest's times (w/w₀)², a little more where corners
/// grow faster). `want` pins what it takes off now (not an independent answer: a change that
/// moves it should explain why; last moved, by up to 1e-4, when blend strips were fitted to
/// 1e-6 of the part's size, not 1e-5: at w 0.5 the fits to 1e-7, 1e-8 and 1e-9 take off
/// 39.00406, 39.00404 and 39.00404 at fillet 1, so the volume then stood 6.6e-4 from where the
/// fit converges, not 3.3e-3, and by up to 2.3e-4 more when they were fitted to 1e-8 of it:
/// 6e-5 from there; then by 4.6e-4 at fillet 1 and 5e-5 at 4, every width alike, when
/// a sphere face's volume was integrated along its edges' own arcs, not their fitted p-curves:
/// the input's volume, not the chamfers'; then at fillet 4 by 5e-5 to 1.7e-4, the widths
/// alike, when a loop's gap between one p-curve's end and the next's start, up to 4e-7 where
/// the chamfers' fits meet, was closed for Green's theorem, which had integrated an open path,
/// its value hanging on the reference u it starts from); w²/2 of rim at 0.5 puts the rim at 312 mm at fillet 1 and 293
/// at fillet 4, two loops round the opening less its rounds' corners.
fn shell_opening_chamfer(data: &[u8], edges: &[u64], want: [f64; 4]) {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(data).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let edges: Vec<EdgeId> = edges.iter().map(|&e| EdgeId(e)).collect();
    for (w, want) in [0.5, 1.0, 1.5, 2.0].into_iter().zip(want) {
        let out = blend::chamfer_local(&mut k, b, &edges, w)
            .unwrap_or_else(|e| panic!("w {w}: {e}"))
            .bodies[0];
        let issues = k.get(out).unwrap().check();
        assert!(issues.is_empty(), "w {w}: {issues:?}");
        let removed = v0 - k.mass_properties(out).unwrap().volume;
        assert!(
            (removed - want).abs() < 1e-6 * want,
            "w {w}: takes off {removed}, want {want}"
        );
    }
    // The ratios to the narrowest, against (w/w₀)².
    for (i, w) in [1.0, 1.5, 2.0].into_iter().enumerate() {
        let ratio = want[i + 1] / (want[0] * (w / 0.5f64).powi(2));
        assert!((0.99..1.05).contains(&ratio), "w {w}: {ratio}");
    }
}

/// At fillet 1 mm the chamfer runs round and down rounds as narrow as itself or narrower: at 1
/// the corners' cones have their apexes on the top (a rail of no length); past it they fan (the
/// neighbours' rails meeting in a point short of the corner, a cone from there to its other
/// rail); rolls onto rounds and back the strips trace.
#[test]
fn shell_opening_chamfer_fillet1() {
    shell_opening_chamfer(
        include_bytes!("data/docs/shell_opening_fillet1.body"),
        &[
            0, 10, 18, 19, 34, 47, 48, 55, 64, 68, 75, 129, 131, 133, 135, 137, 2, 8, 16, 21, 49,
            60, 70, 71, 78, 100, 111, 128, 130, 132, 134, 136,
        ],
        [
            39.00398260417569,
            156.55762115980906,
            356.89196982997964,
            648.1804146702416,
        ],
    );
}

/// At fillet 4 mm the chain ends where the rim runs on, past a 7° kink, into an edge between
/// the same faces: square there, its cut crossing the round the strip rolled onto near its end;
/// at 2 a roll by a corner of four tangent faces is traced onto the face it lands on.
#[test]
fn shell_opening_chamfer_fillet4() {
    shell_opening_chamfer(
        include_bytes!("data/docs/shell_opening_fillet4.body"),
        &[
            0, 10, 18, 19, 34, 47, 48, 55, 64, 68, 75, 128, 131, 135, 137, 139, 2, 8, 16, 21, 49,
            60, 70, 71, 99, 110, 127, 129, 134, 136, 138,
        ],
        [
            36.632049674299196,
            147.10311902096146,
            334.9149334344329,
            607.2607791121409,
        ],
    );
}

/// Tangent propagation over the same opening (rounded all over: most of its edges are smooth,
/// their faces tangent): a chain from a sharp edge runs on along sharp edges only. A smooth
/// edge has nothing to blend; a chamfer's chain ran on from the opening's rim along every
/// smooth edge of the rounded body.
#[test]
fn tangent_chains_skip_smooth_edges() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/docs/shell_opening_rounds.body")).unwrap());
    let edges = k.edges(b).unwrap();
    let smooth: Vec<EdgeId> = edges.iter().filter(|e| e.smooth).map(|e| e.id).collect();
    assert!(smooth.len() > 50, "{} smooth edges", smooth.len());
    for e in edges.iter().filter(|e| !e.smooth) {
        let chain = k.tangent_chain(b, e.id).unwrap();
        assert!(
            chain.iter().all(|x| !smooth.contains(x)),
            "{:?}'s chain {chain:?} runs onto a smooth edge",
            e.id
        );
    }
    // One rim's chain: it and its tangent neighbour.
    assert_eq!(
        k.tangent_chain(b, EdgeId(17)).unwrap(),
        [EdgeId(17), EdgeId(18)]
    );
}

/// The rims of an outward shell's opening filleted (a user's document: a 30 mm cube with every
/// edge rounded 5, shelled 6.5 outward with its back, two top rounds and their corner taken
/// away), from 0.5 to 4.5 mm. Five of the rounds run into the inside corners of the opening and
/// end at a pole of a corner sphere, where the faces past their rails (the top, the sphere)
/// only touch: each end is capped on the surface of the round the shell took away there, the
/// local fillet covering them all (the blend tool's flat ends stood out of the outer wall; a
/// cut traced on one of those faces reached the other rail's exit only roughly). From 3.54 the
/// two either side of the pie-shaped face weld across it.
#[test]
fn shell_opening_rounds() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/docs/shell_opening_rounds.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let mut last = 0.0;
    for r in [0.5, 1.0, 1.5, 2.0, 2.8, 3.25, 4.0, 4.5] {
        let laws: Vec<FilletLaw> = [3, 1, 10, 16, 19, 49, 43]
            .map(|e| FilletLaw {
                edge: EdgeId(e),
                radii: vec![(0.0, r), (1.0, r)],
                by_length: false,
            })
            .to_vec();
        let out = blend::fillet_laws_local(&mut k, b, &laws, &[])
            .unwrap_or_else(|e| panic!("r {r}: {e}"))
            .bodies[0];
        assert!(k.get(out).unwrap().check().is_empty(), "r {r}");
        // Five inside rounds add (1 − π/4)·r² a mm each, two outside ones take as much off:
        // (1 − π/4)·r²·L, L the net length, 19.5 mm or so (a little more the larger, by the
        // ends); and more the larger.
        let added = k.mass_properties(out).unwrap().volume - v0;
        assert!(added > last, "r {r}: adds {added}, no more than {last}");
        let l = added / ((1.0 - std::f64::consts::FRAC_PI_4) * r * r);
        assert!(
            (19.45..19.75).contains(&l),
            "r {r}: adds {added}, a net length {l}"
        );
        last = added;
        if r == 3.25 {
            assert!((44.3..44.5).contains(&added), "{added}");
        }
    }
}

/// The same opening's two inside rounds either side of the pie-shaped face where the shell
/// stopped taking a round away (a quarter annulus, 5 to 11.5 from its centre, its walls square
/// to each other and to it): past about 3.54 their rails would cross on it, so they weld,
/// meeting along its middle where the ball touches all three faces (its radius the distance
/// from the pie's centre: a cone), each round its full radius again past where they part.
/// Past 11.5 the radius is nowhere: too large, as a fillet past the full round is.
#[test]
fn shell_opening_rounds_weld_across_the_pie() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/docs/shell_opening_rounds.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let fillet = |k: &mut NativeKernel, r: f64| {
        let laws: Vec<FilletLaw> = [10, 16]
            .map(|e| FilletLaw {
                edge: EdgeId(e),
                radii: vec![(0.0, r), (1.0, r)],
                by_length: false,
            })
            .to_vec();
        blend::fillet_laws_local(k, b, &laws, &[]).map(|r| r.bodies[0])
    };
    let added = |k: &mut NativeKernel, r: f64| {
        let out = fillet(k, r).unwrap();
        assert!(k.get(out).unwrap().check().is_empty(), "r {r}");
        k.mass_properties(out).unwrap().volume - v0
    };
    // Apart: two exact rounds.
    let apart = added(&mut k, 3.25);
    assert!((29.6..29.8).contains(&apart), "{apart}");
    // Welded near the pie's inner arc, parting on it; nearly all along.
    let some = added(&mut k, 6.0);
    assert!((97.5..97.8).contains(&some), "{some}");
    let most = added(&mut k, 11.0);
    assert!((179.7..180.0).contains(&most), "{most}");
    assert!(fillet(&mut k, 12.0).is_err());
}

/// A degenerate edge among the picked ones (OCCT's `explode` lists a cone's apex; blend
/// encoderegularity_a5 picks two pole edges) is passed over, as OCCT's blend does.
#[test]
fn degenerate_picked_edge_is_passed_over() {
    let mut k = NativeKernel::new();
    let s = k.pcone_a(None, 50.0, 0.0, 120.0, 90.0).unwrap();
    let es = k.explode_edges(&s).unwrap();
    let (draw::Shape::Body(b), draw::Shape::BodyEdge(_, apex), draw::Shape::BodyEdge(_, arc)) =
        (&s, &es[0], &es[2])
    else {
        panic!("not a body's edges")
    };
    assert!(k.get(*b).unwrap().edges()[apex.0 as usize].degenerate);
    let area = |k: &mut NativeKernel, edges: &[EdgeId]| {
        let r = k.fillet(*b, edges, 10.0).unwrap();
        k.mass_properties(r.bodies[0]).unwrap().surface_area
    };
    let both = area(&mut k, &[*apex, *arc]);
    let one = area(&mut k, &[*arc]);
    assert!((both - one).abs() < 1e-9 * one, "{both} {one}");
    assert!(k.fillet(*b, &[*apex], 10.0).is_err());
}

/// Dr Browns cap, Fillet 1: R4 rounds along a window cut into a dome (a spindle torus's band)
/// across the dome's seam, whose input came with the window's loop crossing the seam while the
/// seam edge, not split there, ran on through the window. The local fillet couldn't place its
/// rails in that face (and the blend tool's boolean left an open shell); the hole is opened
/// into the outer loop first. Built here: the dome less a bar across its seam, the window's
/// seam pieces then joined back into one edge running through it, as the document had them.
#[test]
fn fillet_round_a_window_across_a_seam() {
    use nalgebra::{Point2, Point3, Vector3};
    use std::f64::consts::TAU;
    let mut k = NativeKernel::new();
    let (r, cx, cz) = (80.0_f64, -56.0_f64, 1.0_f64);
    let top = (-cx / r).acos();
    let (x1, z1) = (cx + r * top.cos(), cz + r * top.sin());
    let curves = vec![
        Curve2::Line {
            a: Point2::new(0.0, cz),
            b: Point2::new(cx + r, cz),
            source: None,
        },
        Curve2::Arc {
            center: Point2::new(cx, cz),
            radius: r,
            start_angle: 0.0,
            sweep: top,
            source: None,
        },
        Curve2::Line {
            a: Point2::new(x1, z1),
            b: Point2::new(0.0, cz),
            source: None,
        },
    ];
    let xz = Plane {
        origin: Point3::origin(),
        x_dir: Vector3::x_axis(),
        normal: -Vector3::y_axis(),
    };
    let profile = Profile::new(
        xz,
        vec![Region {
            outer: Loop { curves },
            holes: vec![],
            source: None,
        }],
    );
    let dome = k
        .revolve(
            &profile,
            Axis {
                origin: Point3::origin(),
                dir: Vector3::z_axis(),
            },
            TAU,
        )
        .unwrap()
        .bodies[0];
    let side = Plane {
        origin: Point3::new(0.0, 40.0, 0.0),
        x_dir: Vector3::x_axis(),
        normal: -Vector3::y_axis(),
    };
    let c = Curve2::Circle {
        center: Point2::new(24.68, 31.92),
        radius: 11.25,
        source: None,
    };
    let bar = k
        .extrude(
            &Profile::new(
                side,
                vec![Region {
                    outer: Loop { curves: vec![c] },
                    holes: vec![],
                    source: None,
                }],
            ),
            Extent::Blind(80.0),
        )
        .unwrap()
        .bodies[0];
    let cut = k.boolean(BoolOp::Subtract, dome, &[bar]).unwrap().bodies[0];
    // The torus face: its loop runs up the seam, round one half of the window, up the seam
    // again, … and back down. Join the seam's pieces and give the window a loop of its own.
    let mut b = (**k.get(cut).unwrap()).clone();
    let fi = b
        .faces
        .iter()
        .position(|f| matches!(f.surf, surface::Surface::Torus { .. }))
        .unwrap();
    let l = b.faces[fi].loops[0].clone();
    let seam = |e: usize| l.iter().filter(|c| c.edge == e).count() == 2;
    let n = l.len();
    // The two window halves: the coedges between two different seam pieces.
    let halves: Vec<usize> = (0..n)
        .filter(|&i| {
            let (p, q) = (l[(i + n - 1) % n].edge, l[(i + 1) % n].edge);
            !seam(l[i].edge) && seam(p) && seam(q) && p != q
        })
        .collect();
    let halves: [usize; 2] = halves
        .clone()
        .try_into()
        .unwrap_or_else(|_| panic!("{halves:?}"));
    assert_eq!(
        halves.len(),
        2,
        "{:?}",
        l.iter()
            .map(|c| (c.edge, c.fwd, seam(c.edge)))
            .collect::<Vec<_>>()
    );
    let (below, above) = (l[(halves[0] + n - 1) % n].edge, l[(halves[0] + 1) % n].edge);
    let (lo, hi) = if b.edges[below].t[0] < b.edges[above].t[0] {
        (below, above)
    } else {
        (above, below)
    };
    let joined = topo::Edge {
        t: [b.edges[lo].t[0], b.edges[hi].t[1]],
        v: [b.edges[lo].v[0], b.edges[hi].v[1]],
        ..b.edges[lo].clone()
    };
    b.edges[lo] = joined;
    let mut outer = Vec::new();
    let mut hole = Vec::new();
    for (i, c) in l.iter().enumerate() {
        if halves.contains(&i) {
            hole.push(c.clone());
        } else if c.edge == hi {
            continue;
        } else {
            outer.push(c.clone());
        }
    }
    // The hole's second half in the first's period (its p-curves running on through the seam).
    let du = hole[0].pc.point(b.edges[hole[0].edge].t[0]).x
        - hole[1].pc.point(b.edges[hole[1].edge].t[1]).x;
    let du = (du / TAU).round() * TAU;
    hole[1].pc = hole[1]
        .pc
        .transformed(&math::Affine::translation(math::V3::new(du, 0.0, 0.0)));
    b.faces[fi].loops = vec![outer, hole];
    // The seam's upper piece, unused now, as a point at the apex (so edge indices stay).
    b.edges[hi].degenerate = true;
    let id = k.insert(b);
    let window = halves.map(|i| EdgeId(l[i].edge as u64));
    let v0 = k.mass_properties(id).unwrap().volume;
    let spec = FilletSpec {
        size: FilletSize::Radius(4.0),
        allow_overflow: true,
        profile: FilletProfile::Circular,
        propagate: true,
        ride_rims: false,
    };
    let out = k.fillet_with(id, &window, &spec).unwrap().bodies[0];
    assert!(
        k.get(out).unwrap().check().is_empty(),
        "{:?}",
        k.get(out).unwrap().check()
    );
    // A convex round removes a little material all round the window.
    let v = k.mass_properties(out).unwrap().volume;
    assert!(v < v0 && v > v0 - 200.0, "{v0} -> {v}");
}

/// A cabinet side (garbage_cabinet, Chamfer 1): an L-shaped plate 20 deep whose front 5 mm
/// is cut on a diagonal, chamfered 5 mm along both inside edges of the L's step (fills) and
/// four outside edges at the diagonal's ends (cuts). Where the fills' tools run on past their
/// corners and the cuts nearly meet, the tools left islands of 0.02 to 0.04 mm³ as separate
/// solids (seven parts where there are three); a blend never splits a solid, so the result is
/// one solid, as the input was.
#[test]
fn chamfer_leaves_no_islands() {
    let mut k = NativeKernel::new();
    let p = |x: f64, z: f64| nalgebra::Point2::new(x, z);
    let polygon = |pts: &[nalgebra::Point2<f64>]| {
        let n = pts.len();
        Loop {
            curves: (0..n)
                .map(|i| Curve2::Line {
                    a: pts[i],
                    b: pts[(i + 1) % n],
                    source: None,
                })
                .collect(),
        }
    };
    // Sketched on the XZ plane (in-plane y along +Z), extruded along −Y.
    let at = |y: f64| Plane {
        origin: nalgebra::Point3::new(0.0, y, 0.0),
        x_dir: nalgebra::Vector3::x_axis(),
        normal: -nalgebra::Vector3::y_axis(),
    };
    let prism = |k: &mut NativeKernel, y: f64, depth: f64, pts: &[nalgebra::Point2<f64>]| {
        let region = Region {
            outer: polygon(pts),
            holes: vec![],
            source: None,
        };
        k.extrude(&Profile::new(at(y), vec![region]), Extent::Blind(depth))
            .unwrap()
            .bodies[0]
    };
    let front = prism(
        &mut k,
        0.0,
        5.0,
        &[
            p(0.0, 0.0),
            p(5.0, 0.0),
            p(55.0, 50.0),
            p(55.0, 55.0),
            p(0.0, 55.0),
        ],
    );
    let back = prism(
        &mut k,
        -5.0,
        15.0,
        &[
            p(0.0, 0.0),
            p(5.0, 0.0),
            p(5.0, 50.0),
            p(55.0, 50.0),
            p(55.0, 55.0),
            p(0.0, 55.0),
        ],
    );
    let b = k.boolean(BoolOp::Union, front, &[back]).unwrap().bodies[0];
    let v0 = k.mass_properties(b).unwrap().volume;
    // The edges by their midpoints: the step's two inside edges, the outside edges at x = 5,
    // z = 0 and x = 55, z = 50 either side of the step.
    let mids = [
        (5.0, -5.0, 25.0),
        (30.0, -5.0, 50.0),
        (5.0, -12.5, 0.0),
        (5.0, -2.5, 0.0),
        (5.0, -12.5, 50.0),
        (55.0, -12.5, 50.0),
        (55.0, -2.5, 50.0),
    ];
    let infos = k.edges(b).unwrap();
    let edges: Vec<EdgeId> = mids
        .iter()
        .map(|&(x, y, z)| {
            let m = nalgebra::Point3::new(x, y, z);
            infos
                .iter()
                .find(|e| (nalgebra::center(&e.start, &e.end) - m).norm() < 1e-9)
                .expect("the edge")
                .id
        })
        .collect();
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::EqualDistance(5.0)),
        )
        .unwrap();
    let out = k.get(r.bodies[0]).unwrap();
    assert!(out.check().is_empty(), "{:?}", out.check());
    assert_eq!(out.solids.len(), 1);
    // The fills (two inside edges, 50 mm each, 12.5 mm² of section) outweigh the cuts.
    let v = k.mass_properties(r.bodies[0]).unwrap().volume;
    assert!(v > v0, "{v0} -> {v}");
}

/// Edges of body `b` picked by `pick` filleted 5 mm by local trimming alone (no tool and
/// boolean): the result checked, and its volume and area against OCCT's.
fn local_fillet_matches(
    k: &mut NativeKernel,
    b: BodyId,
    pick: &dyn Fn(&[EdgeInfo]) -> Vec<EdgeId>,
    volume: f64,
    area: f64,
) {
    let edges = pick(&k.edges(b).unwrap());
    let laws: Vec<FilletLaw> = edges
        .iter()
        .map(|&edge| FilletLaw {
            edge,
            radii: vec![(0.0, 5.0), (1.0, 5.0)],
            by_length: false,
        })
        .collect();
    let r = blend::fillet_laws_local(k, b, &laws, &[]).unwrap();
    let out = r.bodies[0];
    assert!(
        k.get(out).unwrap().check().is_empty(),
        "{:?}",
        k.get(out).unwrap().check()
    );
    let m = k.mass_properties(out).unwrap();
    assert!(
        (m.volume - volume).abs() < 1e-4 * volume,
        "volume {} (OCCT {volume})",
        m.volume
    );
    assert!(
        (m.surface_area - area).abs() < 1e-4 * area,
        "area {} (OCCT {area})",
        m.surface_area
    );
}

/// A convex fillet round one of two fused cylinders' top meeting the concave one up the valley
/// between them, the top's edge round the other cylinder left sharp (OCCT blend simple P2:
/// cylinders of radius 50 and height 150, their axes 70 apart): the strips stop where their
/// rails cross on the cylinder they share; the convex one at its section there, the concave
/// one running on to the top's edge round the other cylinder; and a three-sided face fills the
/// corner, its side on the top running out over the valley the concave fillet fills (the top
/// grows there).
#[test]
fn fillet_convex_meets_concave() {
    let mut k = NativeKernel::new();
    let b = two_cylinders(&mut k);
    let pick = |es: &[EdgeInfo]| -> Vec<EdgeId> {
        // The valley's edge at y < 50, and the first cylinder's top arc.
        let valley = es
            .iter()
            .find(|e| e.curve == CurveKind::Line && e.mid.y < 50.0)
            .expect("the valley");
        let top = es
            .iter()
            .find(|e| e.mid.z > 149.0 && e.circle.is_some_and(|c| (c.center.x - 50.0).abs() < 1e-6))
            .expect("the top arc");
        vec![valley.id, top.id]
    };
    local_fillet_matches(&mut k, b, &pick, 2133929.39, 98102.78);
}

/// The reverse: a short cylinder standing out of a tall one, filleted round its top (convex)
/// and where its top meets the tall cylinder (concave), and up one valley between them (OCCT
/// blend simple P7: radius 50, heights 200 and 120, the short one's base at 30 and the axes 50
/// apart). At the valley's top all three meet (a patched corner); at the other end of the
/// arcs the valley is left sharp: the concave fillet stops at its section through the rails'
/// crossing on the short cylinder's top, the convex one runs on down to the valley.
#[test]
fn fillet_concave_meets_convex() {
    let mut k = NativeKernel::new();
    let c1 = k.pcylinder(50.0, 200.0).unwrap();
    let c1 = k.ttranslate(&c1, 50.0, 50.0, 0.0).unwrap();
    let c2 = k.pcylinder(50.0, 120.0).unwrap();
    let c2 = k.ttranslate(&c2, 100.0, 50.0, 30.0).unwrap();
    let draw::Shape::Body(b) = k.bfuse(&c1, &c2).unwrap() else {
        panic!("not a body")
    };
    let pick = |es: &[EdgeInfo]| -> Vec<EdgeId> {
        let mut out: Vec<EdgeId> = es
            .iter()
            .filter(|e| (e.mid.z - 150.0).abs() < 1e-6 && e.circle.is_some())
            .map(|e| e.id)
            .collect();
        out.push(
            es.iter()
                .find(|e| e.curve == CurveKind::Line && e.mid.y < 50.0 && e.mid.z > 30.0)
                .expect("the valley")
                .id,
        );
        out
    };
    local_fillet_matches(&mut k, b, &pick, 2144319.08, 99976.90);
}

/// Edges of body `b` picked by `pick` filleted along the radius law `radii` by local trimming
/// alone: the result checked; its volume and area.
fn local_fillet_law(
    k: &mut NativeKernel,
    b: BodyId,
    pick: &dyn Fn(&[EdgeInfo]) -> Vec<EdgeId>,
    radii: &[(f64, f64)],
) -> (f64, f64) {
    let edges = pick(&k.edges(b).unwrap());
    let laws: Vec<FilletLaw> = edges
        .iter()
        .map(|&edge| FilletLaw {
            edge,
            radii: radii.to_vec(),
            by_length: false,
        })
        .collect();
    let r = blend::fillet_laws_local(k, b, &laws, &[]).unwrap();
    let out = r.bodies[0];
    assert!(
        k.get(out).unwrap().check().is_empty(),
        "{:?}",
        k.get(out).unwrap().check()
    );
    let m = k.mass_properties(out).unwrap();
    (m.volume, m.surface_area)
}

/// The circle at the foot of a cylinder standing on a plate, picked by its radius and height.
fn foot_circle(es: &[EdgeInfo], r: f64, z: f64) -> Vec<EdgeId> {
    vec![
        es.iter()
            .find(|e| {
                e.circle.is_some_and(|c| (c.radius - r).abs() < 1e-6) && (e.mid.z - z).abs() < 1e-6
            })
            .expect("the foot circle")
            .id,
    ]
}

/// A 20 mm fillet round a boss (radius 15) near a plate's corner: its rail on the plate runs
/// off over one side, round the corner and back over the other side, and is off the plate where
/// the boss's seam is, so the band's seam is elsewhere and its rail on the boss crosses the
/// boss's seam on the way round (OCCT blend complex D6's configuration). The plate's sides
/// grow to the fillet's cut by them. Against the same solid built by OCCT's booleans (OCCT's
/// own fillet of it leaves the plate's top untrimmed): the plate and boss fused with the ring
/// the fillet fills (a cylinder of radius 35 less the torus the ball sweeps and the boss) cut
/// to the plate's outline.
#[test]
fn closed_fillet_hangs_round_a_plate_corner() {
    let mut k = NativeKernel::new();
    let p = k.box_(100.0, 100.0, 20.0).unwrap();
    let c = k.pcylinder(15.0, 60.0).unwrap();
    let c = k.ttranslate(&c, 80.0, 80.0, 0.0).unwrap();
    let draw::Shape::Body(b) = k.bfuse(&p, &c).unwrap() else {
        panic!("not a body")
    };
    let (v, a) = local_fillet_law(
        &mut k,
        b,
        &|es: &[EdgeInfo]| foot_circle(es, 15.0, 20.0),
        &[(0.0, 20.0), (1.0, 20.0)],
    );
    let (volume, area) = (237236.757534805, 31401.465564791);
    assert!(
        (v - volume).abs() < 1e-5 * volume,
        "volume {v} (OCCT {volume})"
    );
    assert!((a - area).abs() < 1e-5 * area, "area {a} (OCCT {area})");
}

/// A fillet whose radius varies round a boss (radius 8) on a 20 mm cube, from 1 mm at the
/// boss's seam to 4 mm opposite (OCCT blend buildevol H9's model and law, the law closed
/// periodically as OCCT closes it): its rail on the cube's top runs off over each of the four
/// sides and back, and the search along the sides seeded with one radius misses some of those
/// crossings. OCCT's area (its law interpolates the radii by a periodic cubic, not linearly).
#[test]
fn variable_closed_fillet_runs_off_a_plate() {
    let mut k = NativeKernel::new();
    let p = k.box_at(-10.0, -10.0, -10.0, 20.0, 20.0, 20.0).unwrap();
    let c = k.pcylinder(8.0, 25.0).unwrap();
    let draw::Shape::Body(b) = k.bfuse(&p, &c).unwrap() else {
        panic!("not a body")
    };
    let (_, a) = local_fillet_law(
        &mut k,
        b,
        &|es: &[EdgeInfo]| foot_circle(es, 8.0, 10.0),
        &[(0.0, 1.0), (0.5, 4.0), (1.0, 3.0)],
    );
    let area = 3105.92;
    assert!((a - area).abs() < 1e-3 * area, "area {a} (OCCT {area})");
}

/// A square pyramid (base 250 × 250 at y = 0, apex at (125, 175, 125)) with one side split in
/// two along a line from the apex to the middle of its base edge, the halves on one plane (OCCT
/// blend tolblend_simple F6, CFI_13_c1ffk): its faces sewn from planar polygons.
fn split_pyramid(k: &mut NativeKernel) -> BodyId {
    let (a, b0, b1, b2, b3, m) = (
        [125.0, 175.0, 125.0],
        [0.0, 0.0, 0.0],
        [250.0, 0.0, 0.0],
        [250.0, 0.0, 250.0],
        [0.0, 0.0, 250.0],
        [0.0, 0.0, 125.0],
    );
    let polys: [&[[f64; 3]]; 6] = [
        &[b0, b1, b2, b3],
        &[b0, a, b1],
        &[b1, a, b2],
        &[b2, a, b3],
        &[b3, a, m],
        &[m, a, b0],
    ];
    let faces: Vec<draw::Shape> = polys
        .iter()
        .map(|p| {
            let mut closed = p.to_vec();
            closed.push(p[0]);
            let w = k.polyline(&closed).unwrap();
            k.mkplane(&w).unwrap()
        })
        .collect();
    let refs: Vec<&draw::Shape> = faces.iter().collect();
    let draw::Shape::Body(b) = k.sewing(1e-6, &refs).unwrap() else {
        panic!("not a body")
    };
    b
}

/// Three of the split pyramid's apex edges rounded 25 by local trimming (OCCT blend
/// tolblend_simple F6), the split side's edge among them: the corner is set back, and that
/// edge's ball rolls from one half of the split side onto the other short of the setback. The
/// strip between the vertex and the roll lies in the corner's hole (left out); the one past the
/// roll ends at the setback. The area within 1e-4 of OCCT's, the volume within 0.5 % (the
/// corner patch differs from OCCT's filling).
#[test]
fn fillet_set_back_corner_past_a_roll() {
    let mut k = NativeKernel::new();
    let b = split_pyramid(&mut k);
    let es = k.edges(b).unwrap();
    let at = |m: [f64; 3]| {
        es.iter()
            .find(|e| (e.mid - nalgebra::Point3::from(m)).norm() < 1e-6)
            .expect("an apex edge")
            .id
    };
    let edges = [
        at([62.5, 87.5, 187.5]),
        at([187.5, 87.5, 187.5]),
        at([187.5, 87.5, 62.5]),
    ];
    let laws: Vec<FilletLaw> = edges
        .iter()
        .map(|&edge| FilletLaw {
            edge,
            radii: vec![(0.0, 25.0), (1.0, 25.0)],
            by_length: false,
        })
        .collect();
    let out = blend::fillet_laws_local(&mut k, b, &laws, &[])
        .unwrap()
        .bodies[0];
    assert!(
        k.get(out).unwrap().check().is_empty(),
        "{:?}",
        k.get(out).unwrap().check()
    );
    let m = k.mass_properties(out).unwrap();
    let (volume, area) = (3603190.53, 165927.97);
    assert!(
        (m.volume - volume).abs() < 5e-3 * volume,
        "volume {} (OCCT {volume})",
        m.volume
    );
    assert!(
        (m.surface_area - area).abs() < 1e-4 * area,
        "area {} (OCCT {area})",
        m.surface_area
    );
}

/// All four of the split pyramid's apex edges rounded by local trimming, with radii 20, 25, 30
/// and 20 (OCCT blend tolblend_simple F5): both edges beside the split side roll over its
/// split short of the setback. Area within 0.2 % of OCCT's (the corner patch differs from
/// OCCT's filling).
#[test]
fn fillet_set_back_corner_past_two_rolls() {
    let mut k = NativeKernel::new();
    let b = split_pyramid(&mut k);
    let es = k.edges(b).unwrap();
    let at = |m: [f64; 3]| {
        es.iter()
            .find(|e| (e.mid - nalgebra::Point3::from(m)).norm() < 1e-6)
            .expect("an apex edge")
            .id
    };
    let picked = [
        ([62.5, 87.5, 187.5], 20.0),
        ([187.5, 87.5, 187.5], 25.0),
        ([187.5, 87.5, 62.5], 30.0),
        ([62.5, 87.5, 62.5], 20.0),
    ];
    let laws: Vec<FilletLaw> = picked
        .iter()
        .map(|&(m, r)| FilletLaw {
            edge: at(m),
            radii: vec![(0.0, r), (1.0, r)],
            by_length: false,
        })
        .collect();
    let out = blend::fillet_laws_local(&mut k, b, &laws, &[])
        .unwrap()
        .bodies[0];
    assert!(
        k.get(out).unwrap().check().is_empty(),
        "{:?}",
        k.get(out).unwrap().check()
    );
    let area = 165055.0;
    let a = k.mass_properties(out).unwrap().surface_area;
    assert!((a - area).abs() < 2e-3 * area, "area {a} (OCCT {area})");
}

/// Edge `e` of body `b` filleted with radius `r` by local trimming alone (no tool and boolean),
/// the result checked: its body.
fn local_fillet(k: &mut NativeKernel, b: BodyId, e: EdgeId, r: f64) -> BodyId {
    let laws = vec![FilletLaw {
        edge: e,
        radii: vec![(0.0, r), (1.0, r)],
        by_length: false,
    }];
    let out = blend::fillet_laws_local(k, b, &laws, &[]).unwrap().bodies[0];
    assert!(
        k.get(out).unwrap().check().is_empty(),
        "{:?}",
        k.get(out).unwrap().check()
    );
    out
}

/// The edge of body `b` whose middle is at `p`.
fn edge_at(k: &NativeKernel, b: BodyId, p: [f64; 3]) -> EdgeId {
    let p = nalgebra::Point3::new(p[0], p[1], p[2]);
    k.edges(b)
        .unwrap()
        .iter()
        .find(|e| (e.mid - p).norm() < 1e-6)
        .expect("no edge there")
        .id
}

/// The midpoint rule's integral of `f` over [a, b] in n steps.
fn integral(f: &dyn Fn(f64) -> f64, a: f64, b: f64, n: usize) -> f64 {
    let h = (b - a) / n as f64;
    (0..n).map(|i| f(a + (i as f64 + 0.5) * h)).sum::<f64>() * h
}

/// A Ø92 hole in a 100 mm square block's top rounded R30: the rail on the
/// top (radius 76) lies outside the top face all round, so the top goes whole and the round is
/// cut by the four sides, its cut on each running from one vertical edge to the next (a
/// cliff roll-over). OCCT fails; checked against the round's exact volume and area (a torus
/// quarter swept round the hole, clipped by the square).
#[test]
fn fillet_rim_off_its_face_all_round() {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut k = NativeKernel::new();
    let bx = k.box_(100.0, 100.0, 60.0).unwrap();
    let c = k.pcylinder(46.0, 80.0).unwrap();
    let c = k.ttranslate(&c, 50.0, 50.0, -10.0).unwrap();
    let draw::Shape::Body(b) = k.bcut(&bx, &c).unwrap() else {
        panic!("not a body")
    };
    let m0 = k.mass_properties(b).unwrap();
    let e = edge_at(&k, b, [4.0, 50.0, 60.0]);
    let out = local_fillet(&mut k, b, e, 30.0);
    let m = k.mass_properties(out).unwrap();
    assert_eq!(k.faces(out).unwrap().len(), k.faces(b).unwrap().len());
    // The circle of radius ρ about the hole's axis inside the square, the round's depth below
    // the top at ρ (its section a quarter circle about ρ = 76, 30 down), and ρ along that
    // quarter (φ from the top).
    let len = |rho: f64| {
        if rho <= 50.0 {
            2.0 * PI * rho
        } else {
            (2.0 * PI - 8.0 * (50.0 / rho).acos()).max(0.0) * rho
        }
    };
    let depth = |rho: f64| {
        if rho >= 76.0 {
            0.0
        } else {
            30.0 - (900.0 - (76.0 - rho).powi(2)).sqrt()
        }
    };
    let rho = |phi: f64| 76.0 - 30.0 * phi.sin();
    let removed = integral(
        &|phi| depth(rho(phi)) * len(rho(phi)) * 30.0 * phi.cos(),
        0.0,
        FRAC_PI_2,
        200_000,
    );
    let round = integral(&|phi| len(rho(phi)) * 30.0, 0.0, FRAC_PI_2, 200_000);
    let sides = 4.0 * integral(&|y| depth((2500.0 + y * y).sqrt()), -50.0, 50.0, 200_000);
    let area =
        m0.surface_area - (10000.0 - PI * 46.0 * 46.0) - 2.0 * PI * 46.0 * 30.0 - sides + round;
    assert!(
        (m0.volume - m.volume - removed).abs() < 1e-5 * m0.volume,
        "removed {} (exact {removed})",
        m0.volume - m.volume
    );
    assert!(
        (m.surface_area - area).abs() < 1e-5 * area,
        "area {} (exact {area})",
        m.surface_area
    );
}

/// A countersink wider than the wall beside it: a Ø2.2 hole 9 from the axis of a Ø22 drum,
/// its rim on the drum's end chamfered. At 0.5 the chamfer's circle (radius 1.6) is inside the
/// end and the rim is cut in closed form; at 1.0 and 1.15 (the benchcad case 1 part's holes) it
/// reaches past the drum's side, which then trims the cone. The closed form used to cut the
/// whole circle anyway: the cone stood out through the side, the end's loops crossed, and the
/// solid passed the fast check until a section cut along the hole failed on it. Checked against
/// what the chamfer takes: its ring's section at each depth (the circle of the chamfer's radius
/// there, inside the drum's, less the hole), integrated down the chamfer.
#[test]
fn a_hole_s_chamfer_wider_than_its_wall_is_trimmed_by_the_wall() {
    use nalgebra::{Point3, Vector3};
    use std::f64::consts::PI;
    let (big, hole, off, h) = (11.0, 1.1, 9.0, 10.0);
    // The area two discs of radii a and b share, their centres d apart.
    let shared = |a: f64, b: f64, d: f64| {
        if d >= a + b {
            return 0.0;
        }
        if d <= (a - b).abs() {
            return PI * a.min(b).powi(2);
        }
        let x = (d * d + a * a - b * b) / (2.0 * d);
        let y = (d * d + b * b - a * a) / (2.0 * d);
        a * a * (x / a).acos() + b * b * (y / b).acos()
            - 0.5 * ((a + b - d) * (d + a - b) * (d - a + b) * (d + a + b)).sqrt()
    };
    for (d, cut_by_the_side) in [(0.5, false), (1.0, true), (1.15, true)] {
        let mut k = NativeKernel::new();
        let drum = k
            .primitive(&Primitive::cylinder(Point3::origin(), Vector3::z(), big, h))
            .unwrap()
            .first()
            .unwrap();
        let pin = k
            .primitive(&Primitive::cylinder(
                Point3::new(off, 0.0, -1.0),
                Vector3::z(),
                hole,
                h + 2.0,
            ))
            .unwrap()
            .first()
            .unwrap();
        let b = k
            .boolean(BoolOp::Subtract, drum, &[pin])
            .unwrap()
            .first()
            .unwrap();
        let rim = k
            .edges(b)
            .unwrap()
            .into_iter()
            .find(|e| {
                e.circle
                    .is_some_and(|c| c.center.z.abs() < 1e-9 && (c.radius - hole).abs() < 1e-9)
            })
            .unwrap()
            .id;
        let before = k.mass_properties(b).unwrap().volume;
        let out = k
            .chamfer_with(
                b,
                &[rim],
                &ChamferOpts {
                    overflow: true,
                    ..ChamferOpts::new(ChamferSpec::EqualDistance(d))
                },
            )
            .unwrap_or_else(|e| panic!("{d}: {e}"))
            .first()
            .unwrap();
        let body = k.get(out).unwrap();
        let problems = body.check_with(topo::CheckLevel::Full);
        assert!(problems.is_empty(), "{d}: {problems:?}");
        let cones: Vec<_> = body
            .faces()
            .iter()
            .filter(|f| matches!(f.surf, Surface::Cone { .. }))
            .collect();
        assert!(!cones.is_empty(), "{d}: no cone");
        // (A cone the side trims has more than its two circles and its seam.)
        let trimmed = cones
            .iter()
            .any(|f| f.loops.iter().flatten().count() != 4 || cones.len() > 1);
        assert_eq!(trimmed, cut_by_the_side, "{d}");
        let want = integral(
            &|z| shared(hole + d - z, big, off) - PI * hole * hole,
            0.0,
            d,
            20_000,
        );
        let got = before - k.mass_properties(out).unwrap().volume;
        assert!(
            (got - want).abs() < 1e-6,
            "{d}: removed {got}, exact {want}"
        );
        // (A whole ring's volume, which the closed form took at every size.)
        let ring = PI * d * d * (hole + d / 3.0);
        assert_eq!((ring - want) > 1e-4, cut_by_the_side, "{d}: {ring} {want}");
    }
}

/// A cylinder's end rounded with its own radius (OCCT blend simple Q4, our edge order): every
/// ball is the same one, the round a half sphere and the end face gone whole. OCCT's volume and
/// area.
#[test]
fn fillet_round_a_whole_end() {
    let mut k = NativeKernel::new();
    let draw::Shape::Body(b) = k.pcylinder(1.0, 10.0).unwrap() else {
        panic!("not a body")
    };
    let e = edge_at(&k, b, [-1.0, 0.0, 10.0]);
    let out = local_fillet(&mut k, b, e, 1.0);
    let m = k.mass_properties(out).unwrap();
    assert!(
        (m.volume - 30.368728985).abs() < 1e-6 * m.volume,
        "volume {}",
        m.volume
    );
    assert!(
        (m.surface_area - 65.973445725).abs() < 1e-6 * m.surface_area,
        "area {}",
        m.surface_area
    );
}

/// A block's top front edge filleted R30 where it ends at a half-round notch of radius 30
/// (OCCT blend simple X4): the strip's end on the notch's wall leaves both rails' exits tangent
/// to the wall's edges, so the cut on the wall turns back along them; the end curve marched
/// densely where it runs along a rail. OCCT's own result takes off twice the material; checked
/// against the exact volume (the round's section, clipped by the notch, along the edge).
#[test]
fn fillet_end_tangent_to_a_notchs_edges() {
    let mut k = NativeKernel::new();
    let bx = k.box_(120.0, 100.0, 50.0).unwrap();
    let bx = k.ttranslate(&bx, -60.0, -50.0, 0.0).unwrap();
    let c = k.pcylinder(30.0, 60.0).unwrap();
    let c = k.ttranslate(&c, 0.0, -50.0, -5.0).unwrap();
    let draw::Shape::Body(b) = k.bcut(&bx, &c).unwrap() else {
        panic!("not a body")
    };
    let v0 = k.mass_properties(b).unwrap().volume;
    let e = edge_at(&k, b, [45.0, -50.0, 50.0]);
    let out = local_fillet(&mut k, b, e, 30.0);
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    // At x the solid starts at y0 (the notch) and the round takes 30 − √(900 − (y + 20)²) off
    // the height up to y = −20.
    let section = |x: f64| {
        let y0 = (-50.0 + (900.0 - x * x).max(0.0).sqrt()).max(-50.0);
        if y0 >= -20.0 {
            0.0
        } else {
            integral(
                &|y| 30.0 - (900.0 - (y + 20.0).powi(2)).max(0.0).sqrt(),
                y0,
                -20.0,
                2000,
            )
        }
    };
    let exact = integral(&section, 0.0, 60.0, 3000);
    assert!(
        (removed - exact).abs() < 1e-4 * exact,
        "removed {removed} (exact {exact})"
    );
}

/// The opening oracle (research/PAPER_SCAN.md item 21): every edge of a convex solid filleted
/// with radius r is the solid shrunk by r with its edges kept sharp, then grown by r with them
/// rounded (rolling a ball inside it). A skew pentagonal prism, its vertices meeting three
/// edges at unequal angles: the local fillet's strips and sphere corners against two offsets.
#[test]
fn fillet_all_convex_edges_is_an_opening() {
    use nalgebra::Point2;
    let mut k = NativeKernel::new();
    let pts = [
        (0.0, 0.0),
        (40.0, -4.0),
        (52.0, 22.0),
        (27.0, 41.0),
        (-6.0, 26.0),
    ]
    .map(|(x, y)| Point2::new(x, y));
    let outer = Loop {
        curves: (0..5)
            .map(|i| Curve2::Line {
                a: pts[i],
                b: pts[(i + 1) % 5],
                source: None,
            })
            .collect(),
    };
    let prism = k
        .extrude(
            &Profile::new(
                Plane::top(),
                vec![Region {
                    outer,
                    holes: vec![],
                    source: None,
                }],
            ),
            Extent::Blind(17.0),
        )
        .unwrap()
        .bodies[0];
    let r = 3.0;
    let edges: Vec<EdgeId> = k.edges(prism).unwrap().iter().map(|e| e.id).collect();
    let spec = FilletSpec {
        size: FilletSize::Radius(r),
        allow_overflow: true,
        profile: FilletProfile::Circular,
        propagate: false,
        ride_rims: false,
    };
    let filleted = k.fillet_with(prism, &edges, &spec).unwrap().bodies[0];
    assert!(k.get(filleted).unwrap().check().is_empty());
    let shrunk = k
        .offset(
            prism,
            &OffsetSpec {
                distance: -r,
                faces: vec![],
                sharp: true,
            },
        )
        .unwrap()
        .bodies[0];
    let opened = k
        .offset(
            shrunk,
            &OffsetSpec {
                distance: r,
                faces: vec![],
                sharp: false,
            },
        )
        .unwrap()
        .bodies[0];
    let (a, b) = (
        k.mass_properties(filleted).unwrap(),
        k.mass_properties(opened).unwrap(),
    );
    assert!(
        (a.volume - b.volume).abs() < 1e-6 * b.volume,
        "fillet volume {} vs opening {}",
        a.volume,
        b.volume
    );
    assert!(
        (a.surface_area - b.surface_area).abs() < 1e-6 * b.surface_area,
        "fillet area {} vs opening {}",
        a.surface_area,
        b.surface_area
    );
}

/// The edges of body `b` nearest the points `at` (their middles).
fn edges_near(k: &NativeKernel, b: BodyId, at: &[[f64; 3]]) -> Vec<EdgeId> {
    let es = k.edges(b).unwrap();
    at.iter()
        .map(|p| {
            let p = nalgebra::Point3::new(p[0], p[1], p[2]);
            es.iter()
                .min_by(|x, y| (x.mid - p).norm().total_cmp(&(y.mid - p).norm()))
                .expect("no edges")
                .id
        })
        .collect()
}

/// `got` (volume, area) within `rel` of OCCT's.
fn near_occt(got: (f64, f64), volume: f64, area: f64, rel: f64) {
    let (v, a) = got;
    assert!(
        (v - volume).abs() < rel * volume,
        "volume {v} (OCCT {volume})"
    );
    assert!((a - area).abs() < rel * area, "area {a} (OCCT {area})");
}

/// The outline of two circles of radius 50 whose centres are 70 apart, extruded 150 (two fused
/// cylinders, OCCT blend simple P2 and P3's model).
fn two_cylinders(k: &mut NativeKernel) -> BodyId {
    use nalgebra::{Point2, Point3, Vector3};
    use std::f64::consts::PI;
    let a = (35.0_f64 / 50.0).acos();
    let curves = vec![
        Curve2::Arc {
            center: Point2::new(50.0, 50.0),
            radius: 50.0,
            start_angle: a,
            sweep: 2.0 * (PI - a),
            source: None,
        },
        Curve2::Arc {
            center: Point2::new(120.0, 50.0),
            radius: 50.0,
            start_angle: PI + a,
            sweep: 2.0 * (PI - a),
            source: None,
        },
    ];
    let xy = Plane {
        origin: Point3::origin(),
        x_dir: Vector3::x_axis(),
        normal: Vector3::z_axis(),
    };
    let profile = Profile::new(
        xy,
        vec![Region {
            outer: Loop { curves },
            holes: vec![],
            source: None,
        }],
    );
    k.extrude(&profile, Extent::Blind(150.0)).unwrap().bodies[0]
}

/// Two fused cylinders rounded 5 mm along both valleys between them and round both tops (OCCT
/// blend simple P3): at each valley's top the two convex fillets meet the concave one in a
/// patched corner. The two tops' fillets cross there at an angle, tangent to the top they
/// share: each one's curve across its strip must leave the rails' crossing on its own side of
/// the mitre between them, or the strips cross.
#[test]
fn fillet_two_tops_meeting_a_valley() {
    let mut k = NativeKernel::new();
    let b = two_cylinders(&mut k);
    let pick = |es: &[EdgeInfo]| -> Vec<EdgeId> {
        es.iter()
            .filter(|e| {
                (e.curve == CurveKind::Line && (e.mid.x - 85.0).abs() < 1e-6)
                    || ((e.mid.z - 150.0).abs() < 1e-6 && e.circle.is_some())
            })
            .map(|e| e.id)
            .collect()
    };
    let got = local_fillet_law(&mut k, b, &pick, &[(0.0, 5.0), (1.0, 5.0)]);
    near_occt(got, 2133270.476235686, 97351.925992673, 1e-4);
}

/// A keyhole boss (circles of radius 22.5 and 10, their centres 25 apart, 32 high) on a disc,
/// its small circle's wall split in two faces at the circle's quadrant point just past one
/// valley, filleted 10 mm along both valleys (OCCT blend complex E8). The ball touches the
/// small circle's wall past the split: the narrow face beside the valley goes whole under the
/// strip, which runs on the face beyond.
#[test]
fn fillet_valley_past_a_split_wall() {
    use nalgebra::{Point2, Point3, Vector3};
    use std::f64::consts::PI;
    let mut k = NativeKernel::new();
    // The circles cross at (±x, y); round the big one the long way from (−x, y) to (x, y), then
    // round the small one back, split at its quadrant point (10, 25).
    let (x, y) = (8.99218410621135_f64, 20.625_f64);
    let (big, small) = (y.atan2(-x), (y - 25.0).atan2(x));
    let curves = vec![
        Curve2::Arc {
            center: Point2::new(0.0, 0.0),
            radius: 22.5,
            start_angle: big,
            sweep: 2.0 * PI - (2.0 * big - PI),
            source: None,
        },
        Curve2::Arc {
            center: Point2::new(0.0, 25.0),
            radius: 10.0,
            start_angle: small,
            sweep: -small,
            source: None,
        },
        Curve2::Arc {
            center: Point2::new(0.0, 25.0),
            radius: 10.0,
            start_angle: 0.0,
            sweep: PI - small,
            source: None,
        },
    ];
    let top = Plane {
        origin: Point3::new(0.0, 0.0, 8.0),
        x_dir: Vector3::x_axis(),
        normal: Vector3::z_axis(),
    };
    let profile = Profile::new(
        top,
        vec![Region {
            outer: Loop { curves },
            holes: vec![],
            source: None,
        }],
    );
    let boss = k.extrude(&profile, Extent::Blind(32.0)).unwrap().bodies[0];
    let disc = k.pcylinder(55.0, 8.0).unwrap();
    let boss = draw::Shape::Body(boss);
    let draw::Shape::Body(b) = k.bfuse(&disc, &boss).unwrap() else {
        panic!("not a body")
    };
    let edges = edges_near(&k, b, &[[x, y, 24.0], [-x, y, 24.0]]);
    let pick = |_: &[EdgeInfo]| edges.clone();
    let got = local_fillet_law(&mut k, b, &pick, &[(0.0, 10.0), (1.0, 10.0)]);
    near_occt(got, 134300.125321031, 26887.758736863, 1e-4);
}

/// A block with a wall along one side and a rib 5 high across its top from the wall (OCCT
/// blend complex F3: the rib's cross-section at the wall is lower than the fillet), the
/// valley between the wall and the top filleted 10 mm up to the rib. The rail on the wall
/// runs on above the rib: it stops where the rib's side's plane meets it, past the top of the
/// rib's edge up the wall; the rib's side is cut by the end curve up to the rib's top, and a
/// face in its plane closes the strip's end above the rib.
#[test]
fn fillet_end_against_a_low_rib() {
    use nalgebra::{Point2, Point3, Vector3};
    let mut k = NativeKernel::new();
    let (x0, h, y1, y2) = (
        39.570556640625,
        40.644775390625,
        70.0884127089926,
        133.783823524844,
    );
    // The block and rib's section across y (u) and z (v), extruded along x from the wall.
    let pts = [
        (0.0, 0.0),
        (200.0, 0.0),
        (200.0, h),
        (y2, h),
        (y2, h + 5.0),
        (y1, h + 5.0),
        (y1, h),
        (0.0, h),
    ];
    let curves = (0..pts.len())
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            Curve2::Line {
                a: Point2::new(a.0, a.1),
                b: Point2::new(b.0, b.1),
                source: None,
            }
        })
        .collect();
    let side = Plane {
        origin: Point3::new(x0, 0.0, 0.0),
        x_dir: Vector3::y_axis(),
        normal: Vector3::x_axis(),
    };
    let profile = Profile::new(
        side,
        vec![Region {
            outer: Loop { curves },
            holes: vec![],
            source: None,
        }],
    );
    let block = k
        .extrude(&profile, Extent::Blind(200.0 - x0))
        .unwrap()
        .bodies[0];
    let wall = k.box_at(0.0, 0.0, 0.0, x0, 200.0, 200.0).unwrap();
    let draw::Shape::Body(b) = k.bfuse(&draw::Shape::Body(block), &wall).unwrap() else {
        panic!("not a body")
    };
    let edges = edges_near(&k, b, &[[x0, 0.5 * y1, h]]);
    let pick = |_: &[EdgeInfo]| edges.clone();
    let got = local_fillet_law(&mut k, b, &pick, &[(0.0, 10.0), (1.0, 10.0)]);
    // As the tool-and-boolean blend builds it; OCCT's differs by 0.05% in volume and 0.2% in
    // area (its test allows 1%).
    near_occt(got, 2941102.404416552, 189822.764688955, 2e-3);
    let (v, a) = got;
    assert!((v - 2939543.2106198).abs() < 1e-6 * v, "volume {v}");
    assert!((a - 190177.27128303).abs() < 1e-6 * a, "area {a}");
}

/// A box's top edge rounded 10 mm and a boss of radius 30 standing on its top, the boss's foot
/// filleted 15 mm (OCCT blend simple W9): the fillet's rail on the top runs over the round's
/// tangent edge, and its ball rolls onto the round and back. The closed edge opens at its
/// vertex, its strips rolling as an open edge's do and meeting there in a section.
#[test]
fn fillet_round_a_boss_rolling_over_a_round() {
    let mut k = NativeKernel::new();
    let bx = k.box_at(-50.0, -50.0, 0.0, 100.0, 100.0, 100.0).unwrap();
    let draw::Shape::Body(bx) = bx else {
        panic!("not a body")
    };
    let edge = edge_at(&k, bx, [50.0, 0.0, 100.0]);
    let rounded = local_fillet(&mut k, bx, edge, 10.0);
    let boss = k.pcylinder(30.0, 30.0).unwrap();
    let boss = k.ttranslate(&boss, 0.0, 0.0, 100.0).unwrap();
    let draw::Shape::Body(b) = k.bfuse(&draw::Shape::Body(rounded), &boss).unwrap() else {
        panic!("not a body")
    };
    let got = local_fillet_law(
        &mut k,
        b,
        &|es: &[EdgeInfo]| foot_circle(es, 30.0, 100.0),
        &[(0.0, 15.0), (1.0, 15.0)],
    );
    near_occt(got, 1092675.152814246, 64076.597602439, 1e-4);
}

/// A quarter ellipse (150 by 100) over a cone's profile revolved 270° (OCCT blend simple H4),
/// the revolution's end edge along the cone filleted 10 mm. At its top end the rail on the end
/// plane meets the ellipse's edge only 110 mm on, but meets the ellipsoid's surface just below
/// the vertex, on the ellipse run on past it: it stops there, and the strip's end curve on the
/// ellipsoid runs between the two rails' ends there.
#[test]
fn fillet_end_on_a_curved_face_past_its_edge() {
    let mut k = NativeKernel::new();
    let w1 = k.ellipse([0.0, 0.0, 0.0], None, None, 15.0, 10.0);
    let w1 = k.mkedge(&w1, 0.0, std::f64::consts::FRAC_PI_2);
    let w1 = k.trotate(&w1, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 90.0).unwrap();
    let w2 = k
        .polyline(&[
            [0.0, 0.0, 10.0],
            [0.0, 0.0, -10.0],
            [25.0, 0.0, -10.0],
            [15.0, 0.0, 0.0],
        ])
        .unwrap();
    let w = k.wire(&[&w1, &w2]).unwrap();
    let w = k.mkplane(&w).unwrap();
    let s = k.revol(&w, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 270.0).unwrap();
    let draw::Shape::Body(b) = k.tscale(&s, 0.0, 0.0, 0.0, 10.0).unwrap() else {
        panic!("not a body")
    };
    let edges = edges_near(&k, b, &[[0.0, -200.0, -50.0]]);
    let pick = |_: &[EdgeInfo]| edges.clone();
    let (_, a) = local_fillet_law(&mut k, b, &pick, &[(0.0, 10.0), (1.0, 10.0)]);
    // (OCCT's area to its test's six figures.)
    let area = 426548.0;
    assert!((a - area).abs() < 1e-3 * area, "area {a} (OCCT {area})");
}

/// A half cylinder (radius 50, 20 high) under a ruled flare up to a half ellipse (50 by 60,
/// 20 higher): the concave edge between them, the half circle, has its faces turn tangent at
/// its ends (both are the plane x = ±50 there; OCCT blend tolblend_simple B9's
/// configuration). Filleted R7.5, the strip narrows to nothing and ends at each vertex (a
/// pinch) instead of losing its ball where the sections grow ill-conditioned. OCCT fails at
/// this radius (and adds ten times the material at R2); checked against the material the
/// fillet adds, integrated over the sections in the planes through the axis (12.1534 mm³; the
/// ball's contacts on the flare lie a little off those planes).
#[test]
fn fillet_pinches_to_its_vertices() {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut k = NativeKernel::new();
    let (r, h) = (50.0, 20.0);
    let c = k.circle(0.0, 0.0, 0.0, r);
    let arc = k.mkedge(&c, 0.0, PI);
    let d0 = k.polyline(&[[-r, 0.0, 0.0], [r, 0.0, 0.0]]).unwrap();
    let w0 = k.wire(&[&arc, &d0]).unwrap();
    let e = k.ellipse(
        [0.0, 0.0, h],
        Some([0.0, 0.0, 1.0]),
        Some([0.0, 1.0, 0.0]),
        r + 10.0,
        r,
    );
    let top = k.mkedge(&e, -FRAC_PI_2, FRAC_PI_2);
    let d1 = k.polyline(&[[-r, 0.0, h], [r, 0.0, h]]).unwrap();
    let w1 = k.wire(&[&top, &d1]).unwrap();
    let flare = k.thrusections(true, true, &[&w0, &w1]).unwrap();
    let wall = k.pcylinder_a(None, r, h, 180.0).unwrap();
    let wall = k.ttranslate(&wall, 0.0, 0.0, -h).unwrap();
    let draw::Shape::Body(b) = k.bfuse(&flare, &wall).unwrap() else {
        panic!("not a body")
    };
    let v0 = k.mass_properties(b).unwrap().volume;
    let e = edge_at(&k, b, [0.0, r, 0.0]);
    let out = local_fillet(&mut k, b, e, 7.5);
    let added = k.mass_properties(out).unwrap().volume - v0;
    assert!((added - 12.1534).abs() < 1e-3 * 12.1534, "added {added}");
}

/// A block's top edge (x = 0, z = 15) filleted R7 over the foot of a boss on its side: a
/// ruled B-spline surface from a circle of radius 10 round the x axis at x = 0 to one at
/// x = 20 shifted 10 in y (OCCT blend buildevol K1's configuration). The fillet's rail on the
/// side runs over the boss's foot, so the boss grows back to the fillet along the
/// continuation of its surface past its range. Exact volume (the fillet's section along the
/// edge, less the part of it inside the boss's continuation); OCCT's area (its volume is
/// 10 mm³ more).
#[test]
fn fillet_over_a_bosss_foot_grows_the_boss() {
    use std::f64::consts::PI;
    let mut k = NativeKernel::new();
    let bx = k.box_at(-40.0, -20.0, -20.0, 40.0, 40.0, 35.0).unwrap();
    let c0 = k.circle_n(0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 10.0);
    let c1 = k.circle_n(20.0, 10.0, 0.0, 1.0, 0.0, 0.0, 10.0);
    let (e0, e1) = (k.mkedge_full(&c0), k.mkedge_full(&c1));
    let (w0, w1) = (k.wire(&[&e0]).unwrap(), k.wire(&[&e1]).unwrap());
    let boss = k.thrusections(true, true, &[&w0, &w1]).unwrap();
    let draw::Shape::Body(b) = k.bfuse(&bx, &boss).unwrap() else {
        panic!("not a body")
    };
    let v0 = k.mass_properties(b).unwrap().volume;
    let e = edge_at(&k, b, [0.0, 0.0, 15.0]);
    let out = local_fillet(&mut k, b, e, 7.0);
    let m = k.mass_properties(out).unwrap();
    // The fillet's section: the corner x ∈ [−7, 0], z ∈ [8, 15] outside the circle of radius
    // 7 about (−7, 8); the boss's continuation keeps its chord 2√(100 − z²) of it below z = 10.
    let kept = integral(
        &|x| {
            let z0 = 8.0 + (49.0 - (x + 7.0).powi(2)).max(0.0).sqrt();
            if z0 >= 10.0 {
                0.0
            } else {
                integral(&|z| 2.0 * (100.0 - z * z).sqrt(), z0, 10.0, 400)
            }
        },
        -7.0,
        0.0,
        4000,
    );
    let volume = v0 - 40.0 * 49.0 * (1.0 - PI / 4.0) + kept;
    assert!(
        (m.volume - volume).abs() < 1e-8 * volume,
        "volume {} (exact {volume})",
        m.volume
    );
    let area = 9992.454253841;
    assert!(
        (m.surface_area - area).abs() < 1e-6 * area,
        "area {} (OCCT {area})",
        m.surface_area
    );
}

/// A 5 mm cube's top edge at x = 0 rounded R1 and a boss (radius 1.118) standing on its top in
/// the middle, the boss's foot filleted R1: the rail
/// on the top reaches x = 0.382, over the round's tangent edge (x = 1), so the closed edge
/// opens at its vertex and the ball rolls onto the round and back. The edge's middle, where the
/// reference ball starts, is on the round's side: the reference moves to a station on the top
/// first (from there the ball rolls off and back on). Against OCCT.
#[test]
fn fillet_round_a_boss_whose_middle_is_on_a_round() {
    let mut k = NativeKernel::new();
    let bx = k.box_(5.0, 5.0, 5.0).unwrap();
    let draw::Shape::Body(bx) = bx else {
        panic!("not a body")
    };
    let edge = edge_at(&k, bx, [0.0, 2.5, 5.0]);
    let rounded = local_fillet(&mut k, bx, edge, 1.0);
    let r = 1.118033988749895;
    let boss = k.pcylinder(r, 2.5).unwrap();
    let boss = k.ttranslate(&boss, 2.5, 2.5, 5.0).unwrap();
    let draw::Shape::Body(b) = k.bfuse(&draw::Shape::Body(rounded), &boss).unwrap() else {
        panic!("not a body")
    };
    let got = local_fillet_law(
        &mut k,
        b,
        &|es: &[EdgeInfo]| foot_circle(es, r, 5.0),
        &[(0.0, 1.0), (1.0, 1.0)],
    );
    near_occt(got, 135.461681312, 162.501577499, 1e-5);
}

/// A block (223 by 129) with a blind hole (radius 23.9) whose rim is rounded R15, and a boss
/// (radius 18.9) on its top near a corner and the hole, its foot filleted R10:
/// the rail on the top rolls onto the hole's round and back
/// (the closed edge opens at its vertex) and runs off over the block's two sides by the
/// corner. Each strip's cliffs are looked for between its own ends: the strip from the second
/// roll on to the vertex ends a turn on from where the edge starts. OCCT fails.
/// Checked against the tool-and-boolean blend (0.01% in volume, 0.3% in area:
/// its sections over the round are coarser) and pinned.
#[test]
fn fillet_round_a_boss_rolling_over_a_hole_round_and_off_a_corner() {
    let mut k = NativeKernel::new();
    let bx = k
        .box_at(
            -111.4043197631836,
            -64.5198745727539,
            -58.498023986816406,
            222.8086395263672,
            129.0397491455078,
            58.498023986816406,
        )
        .unwrap();
    let (rh, dh) = (23.902366638183587, 43.87351608276367);
    let hole = k.pcylinder(rh, dh).unwrap();
    let hole = k
        .ttranslate(&hole, -41.72284698486328, -4.301324844360352, -dh)
        .unwrap();
    let draw::Shape::Body(b) = k.bcut(&bx, &hole).unwrap() else {
        panic!("not a body")
    };
    let rim = foot_circle(&k.edges(b).unwrap(), rh, 0.0)[0];
    let rounded = local_fillet(&mut k, b, rim, 15.0);
    let rb = 18.94536972045897;
    let boss = k.pcylinder(rb, 80.0).unwrap();
    let boss = k
        .ttranslate(&boss, -86.45662689208984, 40.43245315551758, 0.0)
        .unwrap();
    let draw::Shape::Body(b) = k.bfuse(&draw::Shape::Body(rounded), &boss).unwrap() else {
        panic!("not a body")
    };
    let got = local_fillet_law(
        &mut k,
        b,
        &|es: &[EdgeInfo]| foot_circle(es, rb, 0.0),
        &[(0.0, 10.0), (1.0, 10.0)],
    );
    near_occt(got, 1688028.079073282, 113814.188352180, 3e-3);
    let (v, a) = got;
    assert!((v - 1687855.613231097).abs() < 1e-6 * v, "volume {v}");
    assert!((a - 113478.325943454).abs() < 1e-6 * a, "area {a}");
}

/// Dr Browns cap, Fillet 1, its input as the boolean before it now makes it: the dome's seam
/// moved round clear of the window (to u = π/4), the window's loop still drawn a period away
/// (valid: the check takes a loop a whole period off), and the R4 rails round the window
/// crossing the seam and back (the window lies 0.04 rad from it). The window's loop is moved
/// into the outer loop's chart, each rail split where it crosses the seam (a vertex on the
/// seam, at the rail's foot), and the rails' p-curves closed onto each other where the two
/// strips meet. By local trimming alone, valid. The input is a user document's, so it lives
/// outside the repo: `$CADRS_DOC_FIXTURES/drbrowns_fillet1_window.body` (skipped without it).
#[test]
fn fillet_round_a_window_by_a_moved_seam() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    let bytes = std::fs::read(format!("{dir}/drbrowns_fillet1_window.body")).unwrap();
    let b = bodyio::read(&bytes).unwrap();
    let mut k = NativeKernel::new();
    let id = k.insert(b);
    let laws: Vec<FilletLaw> = [64u64, 65, 17, 28]
        .iter()
        .map(|&e| FilletLaw {
            edge: EdgeId(e),
            radii: vec![(0.0, 4.0), (1.0, 4.0)],
            by_length: false,
        })
        .collect();
    let out = blend::fillet_laws_local(&mut k, id, &laws, &[])
        .unwrap()
        .bodies[0];
    let o = k.get(out).unwrap();
    assert_eq!(o.check_with(topo::CheckLevel::Full), Vec::<String>::new());
    assert_eq!(o.solids.len(), 1);
}

/// Both ends of a hole through a plate as thick as twice the chamfer (3030 2020 connect,
/// Chamfer 1): the two closed strips' rails meet round the hole's middle and take its wall
/// whole, one rail the edge of both strips (its way round settled by the loop that closes).
/// By local trimming alone; a plate 4 thick less a hole of radius 3, both rims chamfered 2.
#[test]
fn chamfers_from_both_ends_take_a_hole_whole() {
    let mut k = NativeKernel::new();
    let p = k.box_(20.0, 20.0, 4.0).unwrap();
    let c = k.pcylinder(3.0, 10.0).unwrap();
    let c = k.ttranslate(&c, 10.0, 10.0, -3.0).unwrap();
    let draw::Shape::Body(b) = k.bcut(&p, &c).unwrap() else {
        panic!("not a body")
    };
    let es = k.edges(b).unwrap();
    let rims: Vec<EdgeId> = [0.0, 4.0]
        .iter()
        .flat_map(|&z| foot_circle(&es, 3.0, z))
        .collect();
    let out = blend::chamfer_local(&mut k, b, &rims, 2.0).unwrap().bodies[0];
    let o = k.get(out).unwrap();
    assert_eq!(o.check_with(topo::CheckLevel::Full), Vec::<String>::new());
    assert!(
        !o.faces
            .iter()
            .any(|f| matches!(f.surf, surface::Surface::Cylinder { .. })),
        "the hole's wall stays"
    );
    // The plate less two cones meeting at the middle: 20·20·4 − 2 · π/3 · 2 · (3² + 3·5 + 5²).
    let v = mass::body_mass(o).volume;
    let want = 1600.0 - 2.0 * std::f64::consts::PI / 3.0 * 2.0 * (9.0 + 15.0 + 25.0);
    assert!((v - want).abs() < 1e-6 * want, "volume {v}, want {want}");
}

/// The same from the document (3030 2020 connect, Chamfer 1), its input outside the repo.
#[test]
fn doc_3030_2020_connect_chamfer1() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    let b =
        bodyio::read(&std::fs::read(format!("{dir}/c3030_2020_connect_chamfer1.body")).unwrap())
            .unwrap();
    let mut k = NativeKernel::new();
    let id = k.insert(b);
    let edges: Vec<EdgeId> = [21u64, 19, 18, 16, 0, 5, 14, 10, 1, 6, 4, 11]
        .iter()
        .map(|&e| EdgeId(e))
        .collect();
    let out = blend::chamfer_local(&mut k, id, &edges, 2.0)
        .unwrap()
        .bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
}

/// pibox, speaker, Chamfer 1 (its input outside the repo): 7 mm chamfers along a plate whose
/// face has two slits in it (an edge out and a coincident one back), the trimming's split losing
/// the piece they are in; the chamfers' ends cross onto round faces, their cuts there the
/// chamfer's plane meeting the face in closed form (a fitted cut swung off the plane).
#[test]
fn doc_pibox_speaker_chamfer1() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    let b = bodyio::read(&std::fs::read(format!("{dir}/pibox_speaker_chamfer1.body")).unwrap())
        .unwrap();
    let mut k = NativeKernel::new();
    let id = k.insert(b);
    let out = blend::chamfer_local(&mut k, id, &[EdgeId(55), EdgeId(9)], 7.0)
        .unwrap()
        .bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
}

/// racingrigrumble, Chamfer 1 (its input outside the repo): a chamfer along tangent edges
/// whose radii from the faces' angles at each come out 2·10⁻⁶ apart, so their end balls at the
/// shared vertex miss each other by as much: one ball for both.
#[test]
fn doc_racingrigrumble_chamfer1() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    let b = bodyio::read(&std::fs::read(format!("{dir}/racingrigrumble_chamfer1.body")).unwrap())
        .unwrap();
    let mut k = NativeKernel::new();
    let id = k.insert(b);
    let out = blend::chamfer_local(&mut k, id, &[EdgeId(3), EdgeId(6), EdgeId(7)], 1.0)
        .unwrap()
        .bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
}

/// A chamfer at the foot of a bore's wall wider than the step it stands on (Breville espresso
/// parts, Chamfer 1): the chamfer adds material all round, its rail on the step past the step's
/// inner (convex) rim into the narrower bore below. The step's plane grows inward to the rail
/// (a lip over the bore), the step itself under the chamfer. A tube (radius 80, 15 high) bored
/// 71.5 above z = 3.1 and 68.5 through, the 71.5 rim chamfered 5: the triangle (5 by 5, its
/// centroid at radius 69.8333) turned round the axis added.
#[test]
fn chamfer_at_a_bore_foot_grows_the_step_over_the_bore() {
    let mut k = NativeKernel::new();
    let tube = k.pcylinder(80.0, 15.0).unwrap();
    let wide = k.pcylinder(71.5, 20.0).unwrap();
    let wide = k.ttranslate(&wide, 0.0, 0.0, 3.1).unwrap();
    let narrow = k.pcylinder(68.5, 30.0).unwrap();
    let narrow = k.ttranslate(&narrow, 0.0, 0.0, -5.0).unwrap();
    let a = k.bcut(&tube, &wide).unwrap();
    let draw::Shape::Body(b) = k.bcut(&a, &narrow).unwrap() else {
        panic!("not a body")
    };
    let before = mass::body_mass(k.get(b).unwrap()).volume;
    let es = k.edges(b).unwrap();
    let rim = foot_circle(&es, 71.5, 3.1);
    let out = blend::chamfer_local(&mut k, b, &rim, 5.0).unwrap().bodies[0];
    let o = k.get(out).unwrap();
    assert_eq!(o.check_with(topo::CheckLevel::Full), Vec::<String>::new());
    let added = 2.0 * std::f64::consts::PI * (71.5 * 2.0 + 66.5) / 3.0 * 12.5;
    let v = mass::body_mass(o).volume;
    assert!(
        (v - before - added).abs() < 1e-6 * v,
        "added {}, want {added}",
        v - before
    );
}

/// Breville espresso parts, Chamfer 1 (its input outside the repo).
#[test]
fn doc_breville_chamfer1() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    let b = bodyio::read(&std::fs::read(format!("{dir}/breville_chamfer1.body")).unwrap()).unwrap();
    let mut k = NativeKernel::new();
    let id = k.insert(b);
    let out = blend::chamfer_local(&mut k, id, &[EdgeId(5)], 5.0)
        .unwrap()
        .bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
}

/// Breville espresso parts, Chamfer 2 (its input outside the repo): the same growth outward,
/// the rail the grown face's outer loop.
#[test]
fn doc_breville_chamfer2() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    let b = bodyio::read(&std::fs::read(format!("{dir}/breville_chamfer2.body")).unwrap()).unwrap();
    let mut k = NativeKernel::new();
    let id = k.insert(b);
    let out = blend::chamfer_local(&mut k, id, &[EdgeId(7), EdgeId(8)], 5.0)
        .unwrap()
        .bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
}

/// A wall standing on a floor through which a slot runs to the floor's far side, its inner end
/// a half circle tangent to its sides (the cable organizer's comb, below): the inside edge
/// rounded R10, its rail on the floor running over the slot. Over the slot the fillet is cut by
/// the slot's sides and round end run on up (a cliff), the cut going from flat side to
/// round end where the faces are tangent (no sign change to stop at), on the way it came. Its
/// exact volume: the round's section along the wall, less the part over the slot.
#[test]
fn fillet_over_a_slot_with_a_round_end() {
    let mut k = NativeKernel::new();
    let floor = k.box_at(0.0, 0.0, 0.0, 40.0, 30.0, 8.0).unwrap();
    let wall = k.box_at(0.0, 0.0, 0.0, 2.0, 30.0, 20.0).unwrap();
    let block = k.bfuse(&floor, &wall).unwrap();
    let slot = k.box_at(6.5, 10.0, -1.0, 40.0, 7.0, 10.0).unwrap();
    let end = k.pcylinder(3.5, 10.0).unwrap();
    let end = k.ttranslate(&end, 6.5, 13.5, -1.0).unwrap();
    let block = k.bcut(&block, &slot).unwrap();
    let draw::Shape::Body(b) = k.bcut(&block, &end).unwrap() else {
        panic!("not a body")
    };
    let v0 = k.mass_properties(b).unwrap().volume;
    let e = edge_at(&k, b, [2.0, 15.0, 8.0]);
    let out = local_fillet(&mut k, b, e, 10.0);
    let v = k.mass_properties(out).unwrap().volume;
    // The round's height over the floor at x (its centre at x = 12, z = 18), and where the
    // slot starts at y.
    let h = |x: f64| 10.0 - (100.0 - (12.0 - x).powi(2)).sqrt();
    let start = |y: f64| 6.5 - (3.5f64.powi(2) - (y - 13.5).powi(2)).max(0.0).sqrt();
    let section = 100.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    let over = integral(&|y| integral(&h, start(y), 12.0, 2000), 10.0, 17.0, 2000);
    let added = 30.0 * section - over;
    assert!(
        (v - v0 - added).abs() < 1e-5 * v0,
        "added {} (exact {added})",
        v - v0
    );
}

/// A wall 3 thick, its end's four edges rounded R1.5 (half its thickness; the cable
/// organizer's teeth, below): the rounds of the two side edges have their rails on one line
/// down the end face, which goes, and the top and bottom rounds' rails on it have no length,
/// their mitres' vertices at one point. Exact volume: the end a half cylinder with its top
/// and bottom rounded by quarter cylinders, mitred.
#[test]
fn fillet_a_walls_end_from_both_sides() {
    use std::f64::consts::PI;
    let mut k = NativeKernel::new();
    let draw::Shape::Body(b) = k.box_at(0.0, 0.0, 0.0, 10.0, 3.0, 11.0).unwrap() else {
        panic!("not a body")
    };
    let edges = edges_near(
        &k,
        b,
        &[
            [10.0, 0.0, 5.5],
            [10.0, 3.0, 5.5],
            [10.0, 1.5, 0.0],
            [10.0, 1.5, 11.0],
        ],
    );
    let laws: Vec<FilletLaw> = edges
        .iter()
        .map(|&edge| FilletLaw {
            edge,
            radii: vec![(0.0, 1.5), (1.0, 1.5)],
            by_length: false,
        })
        .collect();
    let out = blend::fillet_laws_local(&mut k, b, &laws, &[])
        .unwrap()
        .bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
    // Past x = 8.5 the section at u = x - 8.5 is 2s wide and 8 + 2s high, s = √(r² - u²).
    let r: f64 = 1.5;
    let volume = 8.5 * 3.0 * 11.0 + 4.0 * PI * r * r + 8.0 / 3.0 * r.powi(3);
    let v = k.mass_properties(out).unwrap().volume;
    assert!(
        (v - volume).abs() < 1e-6 * volume,
        "volume {v} (exact {volume})"
    );
}

/// cable organizer (copy 2), Fillet 2 (its input outside the repo): the teeth's ends rounded
/// R1.5 all round, each tooth 3 thick (see `fillet_a_walls_end_from_both_sides`).
#[test]
fn doc_cable_organizer_copy2_fillet2() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    let b =
        bodyio::read(&std::fs::read(format!("{dir}/cable_organizer_copy2_fillet2.body")).unwrap())
            .unwrap();
    let edges: Vec<EdgeId> = [
        149, 157, 270, 313, 249, 250, 260, 259, 269, 268, 267, 266, 265, 264, 262, 280, 279, 278,
        277, 276, 275, 274, 273, 272, 271, 215, 205, 199, 191, 185, 177, 171, 163, 143, 135, 129,
        121, 115, 107, 101, 93, 87, 79, 73, 65, 59, 51, 45, 37, 31, 21, 337, 339, 341, 343, 221,
        345, 231, 237, 311, 247, 335, 5, 333, 15, 331, 329, 327, 325, 323, 321, 319, 317, 315, 150,
        156, 214, 206, 198, 192, 184, 178, 170, 164, 142, 136, 128, 122, 114, 108, 100, 94, 86, 80,
        72, 66, 58, 52, 44, 38, 30, 22, 222, 230, 238, 246, 6, 14,
    ]
    .map(EdgeId)
    .to_vec();
    let mut k = NativeKernel::new();
    let id = k.insert(b);
    let laws: Vec<FilletLaw> = edges
        .iter()
        .map(|&edge| FilletLaw {
            edge,
            radii: vec![(0.0, 1.5), (1.0, 1.5)],
            by_length: false,
        })
        .collect();
    let out = blend::fillet_laws_local(&mut k, id, &laws, &[])
        .unwrap()
        .bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
}

/// cable organizer, Fillet 1, in three part studios (their inputs outside the repo): a wall's
/// foot rounded R10 along a floor that is a comb, its rail running over the slots between the
/// teeth (see `fillet_over_a_slot_with_a_round_end`).
#[test]
fn doc_cable_organizer_fillet1() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    for (name, e) in [
        ("cable_organizer_fillet1", 210),
        ("cable_organizer_copy2_fillet1", 290),
        ("cable_organizer_copy1_fillet1", 148),
    ] {
        let b = bodyio::read(&std::fs::read(format!("{dir}/{name}.body")).unwrap()).unwrap();
        let mut k = NativeKernel::new();
        let id = k.insert(b);
        let out = local_fillet(&mut k, id, EdgeId(e), 10.0);
        assert_eq!(
            k.get(out).unwrap().check_with(topo::CheckLevel::Full),
            Vec::<String>::new(),
            "{name}"
        );
    }
}

/// The vertices of body `b` (by id) nearest the points `at`, and how far each is from it.
fn vertex_gaps(k: &NativeKernel, b: BodyId, at: &[[f64; 3]]) -> Vec<f64> {
    let o = k.get(b).unwrap();
    at.iter()
        .map(|p| {
            let p = nalgebra::Point3::new(p[0], p[1], p[2]);
            o.verts
                .iter()
                .map(|v| (v.p - p).norm())
                .fold(f64::INFINITY, f64::min)
        })
        .collect()
}

/// Edges of body `b` chamfered `d` by local trimming alone: the result fully checked; its
/// volume and area.
fn local_chamfer(k: &mut NativeKernel, b: BodyId, edges: &[EdgeId], d: f64) -> (BodyId, f64, f64) {
    let out = blend::chamfer_local(k, b, edges, d).unwrap().bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
    let m = k.mass_properties(out).unwrap();
    (out, m.volume, m.surface_area)
}

/// A plate whose outline turns 135° inwards at the origin (a wall along +y meeting one along
/// (−1, −1)), chamfered 1 up that concave corner and along the slanted wall's foot (remote
/// sentry, Chamfer 1): the cutting chamfer's plane runs on over the filling one's end and ends
/// flush with the other wall, which grows down over the cut past the concave edge. The volume
/// is the plate and the fill's prism less what lies under the cutting plane short of the wall
/// (integrated over z by clipping the sections; the tool-and-boolean blend's too).
#[test]
fn chamfer_mixed_corner_at_135_degrees() {
    let mut k = NativeKernel::new();
    let outline = [
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 0.0],
        [-10.0, -10.0, 0.0],
        [-5.0, -15.0, 0.0],
        [15.0, -15.0, 0.0],
        [15.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
    ];
    let w = k.polyline(&outline).unwrap();
    let f = k.mkplane(&w).unwrap();
    let draw::Shape::Body(b) = k.prism(&f, 0.0, 0.0, 5.0).unwrap() else {
        panic!("not a body")
    };
    let edges = edges_near(&k, b, &[[0.0, 0.0, 2.5], [-5.0, -5.0, 0.0]]);
    let (out, v, _) = local_chamfer(&mut k, b, &edges, 1.0);
    // The rails' crossing, where the cutting plane crosses the fill's rail on the wall, and
    // where the cutting chamfer's floor rail meets the wall's plane.
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let corner = [[-h, -h, 1.0], [0.0, 1.0, 1.0 + h], [0.0, -2.0 * h, 0.0]];
    for g in vertex_gaps(&k, out, &corner) {
        assert!(g < 1e-7, "a corner point off by {g}");
    }
    assert_eq!(
        k.faces(out).unwrap().len(),
        8 + 2,
        "the plate's faces and the chamfers'"
    );
    let want = 2306.9264790838406;
    assert!((v - want).abs() < 1e-8 * want, "volume {v}, want {want}");
}

/// A box with a cylinder standing half out of one side, chamfered 1 along the box's top edge
/// there, the cylinder's top rim beside it and the concave edge where the cylinder leaves the
/// box: a mixed chamfer corner closed by a triangle, its side across the rim's chamfer (a cone)
/// the curve the triangle's plane cuts that in (remote sentry, Chamfer 1). The volume is this
/// construction's (no reference chamfers this corner); the concave edge's contacts lie 1 along
/// the box's side and 1 round the cylinder, its fill under the top chamfer about 0.97 more than
/// the ball rule's (0.480 against 0.372 a section).
#[test]
fn chamfer_mixed_corner_on_a_cone() {
    use nalgebra::Point2;
    let mut k = NativeKernel::new();
    let line = |a: (f64, f64), b: (f64, f64)| Curve2::Line {
        a: Point2::new(a.0, a.1),
        b: Point2::new(b.0, b.1),
        source: None,
    };
    let half = std::f64::consts::FRAC_PI_2;
    let outer = Loop {
        curves: vec![
            line((0.0, 0.0), (20.0, 0.0)),
            line((20.0, 0.0), (20.0, 5.0)),
            Curve2::Arc {
                center: Point2::new(20.0, 10.0),
                radius: 5.0,
                start_angle: -half,
                sweep: 2.0 * half,
                source: None,
            },
            line((20.0, 15.0), (20.0, 20.0)),
            line((20.0, 20.0), (0.0, 20.0)),
            line((0.0, 20.0), (0.0, 0.0)),
        ],
    };
    let region = Region {
        outer,
        holes: vec![],
        source: None,
    };
    let b = k
        .extrude(
            &Profile::new(Plane::top(), vec![region]),
            Extent::Blind(10.0),
        )
        .unwrap()
        .bodies[0];
    let edges = edges_near(
        &k,
        b,
        &[[20.0, 2.5, 10.0], [25.0, 10.0, 10.0], [20.0, 5.0, 5.0]],
    );
    let (out, v, a) = local_chamfer(&mut k, b, &edges, 1.0);
    // The corner's triangle: a plane bounded by two lines and the curve on the cone.
    let o = k.get(out).unwrap();
    let cap = o.faces.iter().any(|f| {
        matches!(f.surf, surface::Surface::Plane { .. })
            && f.loops.len() == 1
            && f.loops[0].len() == 3
            && f.loops[0]
                .iter()
                .any(|c| !matches!(o.edges[c.edge].curve, curve::Curve::Line { .. }))
    });
    assert!(cap, "no corner triangle with a curved side");
    let (want_v, want_a) = (4386.985846155351, 1719.332028409182);
    assert!(
        (v - want_v).abs() < 1e-6 * want_v,
        "volume {v}, want {want_v}"
    );
    assert!(
        (a - want_a).abs() < 1e-6 * want_a,
        "area {a}, want {want_a}"
    );
}

/// A cylinder with a slice off its side (a D-shaped prism), chamfered 1 round its top and up the
/// two edges where the cut meets the cylinder: at each top corner two flat chamfers and the
/// rim's cone meet in a point, where the line the flat ones meet in crosses the cone; the
/// cone's ends there the conics the flat ones cut it in (gridfinity, Chamfer 2). The volume is
/// that of the prism cut by every chamfer's plane and the rim's cone (integrated over z by
/// clipping the sections; the chamfers up the sides through their contacts 1 along the flat
/// face and 1 round the cylinder, as `chamfer_plane_to_cylinder_measures_round_the_cylinder`).
#[test]
fn chamfer_corner_of_two_planes_and_a_cone() {
    let mut k = NativeKernel::new();
    let c = k.pcylinder(10.0, 10.0).unwrap();
    let bx = k.box_at(-20.0, -20.0, -1.0, 14.0, 40.0, 12.0).unwrap();
    let draw::Shape::Body(b) = k.bcut(&c, &bx).unwrap() else {
        panic!("not a body")
    };
    // The top's edges (the rim in pieces at the cylinder's seam) and the cut's two sides.
    let edges: Vec<EdgeId> = k
        .edges(b)
        .unwrap()
        .iter()
        .filter(|e| e.mid.z > 10.0 - 1e-9 || (e.mid.x + 6.0).abs() < 1e-9 && e.mid.y.abs() > 7.0)
        .map(|e| e.id)
        .collect();
    assert_eq!(edges.len(), 5, "{edges:?}");
    let (_, v, _) = local_chamfer(&mut k, b, &edges, 1.0);
    let want = 2657.5007292150626;
    assert!((v - want).abs() < 1e-8 * want, "volume {v}, want {want}");
}

/// The D-shaped prism's chamfer section (a cylinder of radius `r` cut at x = −6, the edge at
/// (−6, 8)), its contacts `along` down the flat face and `alpha` (radians) round the cylinder:
/// the triangle between the edge and the contacts and the circular segment over its curved side.
fn d_prism_section(r: f64, along: f64, alpha: f64) -> f64 {
    let (ex, ey) = (-6.0_f64, 8.0_f64);
    let (px, py) = (ex, ey - along);
    let q = ey.atan2(ex) - alpha;
    let (qx, qy) = (r * q.cos(), r * q.sin());
    let triangle = ((px - ex) * (qy - ey) - (qx - ex) * (py - ey)).abs() / 2.0;
    triangle + r * r / 2.0 * (alpha - alpha.sin())
}

/// A cylinder of radius 10 cut at x = −6 (a D-shaped prism) and its two edges where the cut
/// meets the cylinder.
fn d_prism(k: &mut NativeKernel) -> (BodyId, Vec<EdgeId>) {
    let c = k.pcylinder(10.0, 10.0).unwrap();
    let bx = k.box_at(-20.0, -20.0, -1.0, 14.0, 40.0, 12.0).unwrap();
    let draw::Shape::Body(b) = k.bcut(&c, &bx).unwrap() else {
        panic!("not a body")
    };
    let edges: Vec<EdgeId> = k
        .edges(b)
        .unwrap()
        .iter()
        .filter(|e| (e.mid.x + 6.0).abs() < 1e-9 && e.mid.y.abs() > 7.0)
        .map(|e| e.id)
        .collect();
    assert_eq!(edges.len(), 2, "{edges:?}");
    (b, edges)
}

/// The D-shaped prism ([`d_prism`]) chamfered 1 up its two edges: the contacts lie 1 from each
/// edge along the flat face and 1 round the cylinder (Offset measures along the faces; the ball
/// whose contacts on the faces' tangent planes are 1 away, of radius tan(θ/2) = 2 here, would
/// touch the flat face 1.07 from the edge and the cylinder 1.20 round it). Each section takes
/// off [`d_prism_section`] with α = 1/R, over the height 10.
#[test]
fn chamfer_plane_to_cylinder_measures_round_the_cylinder() {
    let mut k = NativeKernel::new();
    let (b, edges) = d_prism(&mut k);
    let before = k.mass_properties(b).unwrap().volume;
    let (_, v, _) = local_chamfer(&mut k, b, &edges, 1.0);
    let want = before - 2.0 * 10.0 * d_prism_section(10.0, 1.0, 0.1);
    assert!((v - want).abs() < 1e-9 * want, "volume {v}, want {want}");
}

/// Equal-distance chamfers `d` measured along the faces' tangent planes (ChamferMeasure::Tangent)
/// on `edges` by local trimming alone (no fallback to the blend tool): the result checked, its
/// volume.
fn local_tangent_chamfer(
    k: &mut NativeKernel,
    b: BodyId,
    edges: &[EdgeId],
    d: f64,
) -> (BodyId, f64) {
    let body = (**k.get(b).unwrap()).clone();
    let dists: Vec<(usize, [f64; 2])> = edges.iter().map(|e| (e.0 as usize, [d, d])).collect();
    let (out, _) = fillet::chamfer_edges_measured(&body, b, &dists, true).unwrap();
    assert_eq!(out.check_with(topo::CheckLevel::Full), Vec::<String>::new());
    let out = k.insert(out);
    (out, k.mass_properties(out).unwrap().volume)
}

/// The D-shaped prism ([`d_prism`]) chamfered 2 up one edge measured along the faces' tangent
/// planes by the blend tool alone: the same tool as the chamfer of 2 along the flat face and the
/// arc R·atan(2/R) round the cylinder (to where the tangent distance's chord ends), as the local
/// chamfer's ([`chamfer_plane_to_cylinder_tangent_measure`]); not the chord taken as an arc.
#[test]
fn tool_chamfer_plane_to_cylinder_tangent_measure() {
    let mut k = NativeKernel::new();
    let (b, edges) = d_prism(&mut k);
    let edge = &edges[..1];
    let mut volume = |spec: ChamferSpec, measurement: ChamferMeasure| {
        let opts = ChamferOpts {
            measurement,
            ..ChamferOpts::new(spec)
        };
        let out = blend::chamfer_tool(&mut k, b, edge, &opts).unwrap().bodies[0];
        assert_eq!(
            k.get(out).unwrap().check_with(topo::CheckLevel::Full),
            Vec::<String>::new()
        );
        k.mass_properties(out).unwrap().volume
    };
    let tangent = volume(ChamferSpec::EqualDistance(2.0), ChamferMeasure::Tangent);
    let arc = 10.0 * (0.2_f64).atan();
    let chord = 20.0 * ((0.2_f64).atan() / 2.0).sin();
    // (Which side the cylinder is on in the edge's order: one of the two.)
    let near = |x: f64| (x - tangent).abs() < 1e-9 * tangent;
    let mut two = |a: f64, c: f64| volume(ChamferSpec::TwoDistances(a, c), ChamferMeasure::Offset);
    let by_arc = [two(2.0, arc), two(arc, 2.0)];
    let by_chord = [two(2.0, chord), two(chord, 2.0)];
    assert!(
        by_arc.iter().any(|&v| near(v)) && !by_chord.iter().any(|&v| near(v)),
        "tangent {tangent}, by arc {by_arc:?}, by chord {by_chord:?}"
    );
}

/// A cylinder of radius 10 under a hemisphere of the same radius, cut at x = −6, chamfered 1 up
/// each side and over the top (Tangent measure): each straight plane-to-cylinder edge runs on
/// smoothly into the plane-to-sphere arc, which isn't measured round its sphere, so the whole
/// chain takes the ball rule with the tangent distance itself, the ball whose offsets put its
/// contacts on the faces' tangent planes 1 from the edge: of radius tan(θ/2) = 2 (θ ≈ 126.9°),
/// centre 2 from the cut and 8 from the axis, so the cut's contact lies 8 − 4√3 from each
/// straight edge (measured round the cylinder, 1; with the chord of 1 taken as a tangent
/// distance, nearer).
#[test]
fn chamfer_tangent_chain_round_a_cylinder_onto_a_sphere() {
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let ax = draw::Ax3 {
        origin: Point3::new(0.0, 0.0, -10.0),
        z: Vector3::z(),
        x: Vector3::x(),
    };
    let c = k.pcylinder_on(&ax, 10.0, 10.0).unwrap();
    let s = k.psphere(10.0).unwrap();
    let cap = k.bfuse(&c, &s).unwrap();
    let bx = k.box_at(-20.0, -20.0, -21.0, 14.0, 40.0, 42.0).unwrap();
    let draw::Shape::Body(b) = k.bcut(&cap, &bx).unwrap() else {
        panic!("not a body")
    };
    let edges: Vec<EdgeId> = k
        .edges(b)
        .unwrap()
        .iter()
        .filter(|e| (e.mid.x + 6.0).abs() < 1e-9 && e.mid.z > -10.0 + 1e-9)
        .map(|e| e.id)
        .collect();
    assert!(edges.len() >= 3, "{edges:?}");
    let (out, _) = local_tangent_chamfer(&mut k, b, &edges, 1.0);
    // The cut's straight boundaries up the sides, halfway up.
    let ys: Vec<f64> = k
        .edges(out)
        .unwrap()
        .iter()
        .filter(|e| (e.mid.x + 6.0).abs() < 1e-9 && (e.mid.z + 5.0).abs() < 1e-6)
        .map(|e| e.mid.y.abs())
        .collect();
    let want = 4.0 * 3.0_f64.sqrt();
    assert!(
        ys.len() == 2 && ys.iter().all(|y| (y - want).abs() < 1e-9),
        "{ys:?}, want ±{want}"
    );
}

/// The D-shaped prism ([`d_prism`]) chamfered 2 up its two edges measured along the faces'
/// tangent planes: 2 down the flat face, and round the cylinder to the chord's end of the
/// tangent distance, the angle atan(2/R).
#[test]
fn chamfer_plane_to_cylinder_tangent_measure() {
    let mut k = NativeKernel::new();
    let (b, edges) = d_prism(&mut k);
    let before = k.mass_properties(b).unwrap().volume;
    let v = local_tangent_chamfer(&mut k, b, &edges, 2.0).1;
    let want = before - 2.0 * 10.0 * d_prism_section(10.0, 2.0, (0.2_f64).atan());
    assert!((v - want).abs() < 1e-9 * want, "volume {v}, want {want}");
}

/// remote sentry, Chamfer 1 (its input outside the repo): 0.5 mm chamfers round a plate's
/// outline and pockets, with mixed corners at 135° and corner triangles across cones.
#[test]
fn doc_remote_sentry_chamfer1() {
    let Ok(dir) = std::env::var("CADRS_DOC_FIXTURES") else {
        return;
    };
    let b = bodyio::read(&std::fs::read(format!("{dir}/remote_sentry_chamfer1.body")).unwrap())
        .unwrap();
    let mut k = NativeKernel::new();
    let id = k.insert(b);
    let edges: Vec<EdgeId> = [
        30u64, 66, 67, 68, 33, 37, 38, 39, 141, 140, 5, 6, 13, 69, 70, 71, 9, 17, 26, 20, 23, 34,
        35, 36, 19, 14, 142, 8, 10, 143, 27, 44, 45, 73, 72, 22, 24, 2, 3, 1, 16, 12,
    ]
    .iter()
    .map(|&e| EdgeId(e))
    .collect();
    let out = blend::chamfer_local(&mut k, id, &edges, 0.5)
        .unwrap()
        .bodies[0];
    assert_eq!(
        k.get(out).unwrap().check_with(topo::CheckLevel::Full),
        Vec::<String>::new()
    );
}

/// A user's document (ekgpulse, the bracket's Chamfer 1): 5 mm equal chamfers on 23 inside
/// corners of a 3D-printed bracket, among them two meeting under its lid round an outside corner
/// of the walls below (mitred: the corner filled up to the lower of their faces). Onshape's own
/// evaluation of the document (its volume before and after the chamfer, 63 700.87 and
/// 65 172.88 mm³, each to about ±1.6) has the chamfer add 1 472.02 mm³, the reference here. (The
/// input is the import's, 91.8 mm³ short of Onshape's before the chamfer; and where a hole in
/// the lid runs over one chamfer Onshape carries it on through the fill, which this kernel
/// doesn't yet: 1.4 mm³ more.)
#[test]
fn ekgpulse_bracket_chamfer() {
    let mut k = NativeKernel::new();
    let b =
        k.insert(bodyio::read(include_bytes!("data/docs/ekgpulse_bracket_chamfer.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let edges = [
        244, 246, 247, 253, 251, 99, 88, 93, 95, 292, 296, 305, 299, 359, 348, 360, 349, 50, 52,
        48, 54, 352, 353,
    ]
    .map(EdgeId);
    let out = k
        .chamfer(b, &edges, ChamferSpec::EqualDistance(5.0))
        .unwrap()
        .bodies[0];
    let issues = k.get(out).unwrap().check();
    assert!(issues.is_empty(), "{issues:?}");
    let added = k.mass_properties(out).unwrap().volume - v0;
    assert!((1_470.4..1_473.7).contains(&added), "added {added}");
}

/// A 1.5 mm chamfer round the top of a window in a 0.6 mm plate (a lid's display window, from
/// an Onshape import): the chamfer is wider than the wall is high, so it runs on through the
/// wall and out of the underside, as Onshape's does, instead of failing. The window becomes a
/// frustum: 1.5 mm wider each side at the top, 0.9 mm at the bottom, mitred at the corners.
/// Removed: h·(2(a + b)·ō + 4·⟨o²⟩) for the offset o running 0.9 → 1.5 over h = 0.6, with
/// a, b = 59, 44.6: ō = 1.2, ⟨o²⟩ = (0.9² + 0.9·1.5 + 1.5²)/3 = 1.47.
#[test]
fn chamfer_runs_through_a_thin_wall() {
    let mut k = NativeKernel::new();
    let plate = k.box_at(-50.0, -40.0, 0.0, 100.0, 80.0, 0.6).unwrap();
    let window = k.box_at(-29.5, -22.3, -1.0, 59.0, 44.6, 3.0).unwrap();
    let draw::Shape::Body(b) = k.bcut(&plate, &window).unwrap() else {
        panic!("not a body")
    };
    let v0 = k.mass_properties(b).unwrap().volume;
    let edges = edges_near(
        &k,
        b,
        &[
            [0.0, -22.3, 0.6],
            [29.5, 0.0, 0.6],
            [0.0, 22.3, 0.6],
            [-29.5, 0.0, 0.6],
        ],
    );
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::EqualDistance(1.5)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    let want = 0.6 * (2.0 * (59.0 + 44.6) * 1.2 + 4.0 * 1.47);
    assert!((removed - want).abs() < 1e-6, "{removed} (want {want})");
    // The plate's 6 faces and the 4 chamfers: none of the window's walls is left.
    assert_eq!(k.faces(out).unwrap().len(), 6 + 4);
}

/// Both top edges of a rib 2 mm wide chamfered 1.5 mm: their strips on the top overlap, so the
/// two cuts meet in a ridge along the middle, 0.5 mm under the top (z = 3.5 + y and
/// z = 5.5 − y), instead of failing. Removed: the 2 × 1.5 top less the triangle under the ridge
/// (2 wide, 1 high), 2 mm², along 30 mm; the top face is gone.
#[test]
fn chamfers_meet_in_a_ridge() {
    let mut k = NativeKernel::new();
    let draw::Shape::Body(b) = k.box_(30.0, 2.0, 5.0).unwrap() else {
        panic!("not a body")
    };
    let v0 = k.mass_properties(b).unwrap().volume;
    let edges = edges_near(&k, b, &[[15.0, 0.0, 5.0], [15.0, 2.0, 5.0]]);
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::EqualDistance(1.5)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((removed - 60.0).abs() < 1e-6, "{removed}");
    assert_eq!(k.faces(out).unwrap().len(), 6 - 1 + 2);
}

/// A 3 mm fillet round a hollow boss's foot on a plate (Onshape's "pi7zoll-gehäuse", Verrundung
/// 6), the boss's outline lines and splines (one face per Bézier span) tangent all round, and
/// a 2 mm deep notch in the plate 1.5 mm from it where two splines meet: the fillet's rail on
/// the plate runs off over the notch on one span and comes back on another, the cut by the
/// notch's walls running through the junctions between. As Onshape has it: the walls grow up
/// to the fillet (to 10.328 and 21.969 mm² from 10 and 21.77) and the fillet adds 359.57 mm³
/// (the boss loop's fill less the plate's seven rounded edges).
#[test]
fn fillet_over_a_pocket_across_junctions() {
    let mut k = NativeKernel::new();
    let b =
        k.insert(bodyio::read(include_bytes!("data/fillet_over_pocket_junction.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    // The plate's seven edges and one span of the boss's foot: the rest by tangent propagation.
    let edges = [104, 27, 30, 33, 11, 5, 8, 14].map(EdgeId);
    let r = k.fillet_with(b, &edges, &FilletSpec::radius(3.0)).unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let added = k.mass_properties(out).unwrap().volume - v0;
    assert!((359.55..359.58).contains(&added), "{added}");
    // The notch's walls (square to the plate): its end, the side the fillet crosses and the
    // far side, which it doesn't reach (16 mm² as before).
    let mut walls: Vec<f64> = k
        .faces(out)
        .unwrap()
        .iter()
        .filter(|f| {
            f.plane.is_some_and(|p| p.normal.x.abs() < 1e-9) && (-67.1..-64.0).contains(&f.center.x)
        })
        .map(|f| f.area)
        .collect();
    walls.sort_by(f64::total_cmp);
    assert!(
        walls.len() == 3
            && walls
                .iter()
                .zip([10.328, 16.0, 21.969])
                .all(|(a, b)| (a - b).abs() < 1e-3),
        "notch walls {walls:?}"
    );
}

/// Onshape's Fase 5 on the same part: a chamfer 1.4 mm on the boss's 2 mm end ring and 5 mm down
/// the hole, round the hole's rim (two flats and four splines of a face per span), picked on
/// one flat edge and propagated. The first distance is on the face whose boundary runs along
/// the picked edge (the ring here), and stays on the ring all along the chain, whichever way
/// round each span's faces come: as Onshape, the ring keeps 112.31 mm² and 627.84 mm³ go.
#[test]
fn chamfer_two_distances_round_a_spline_hole() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/chamfer_round_spline_hole.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let pick = EdgeId(504);
    let mut edges = vec![pick];
    edges.extend(
        k.tangent_chain(b, pick)
            .unwrap()
            .into_iter()
            .filter(|&e| e != pick),
    );
    let r = k
        .chamfer_with(
            b,
            &edges,
            &ChamferOpts::new(ChamferSpec::TwoDistances(1.4, 5.0)),
        )
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((627.83..627.85).contains(&removed), "{removed}");
    let ring: f64 = k
        .faces(out)
        .unwrap()
        .iter()
        .filter(|f| f.kind == SurfaceKind::Plane && (f.center.x + 42.1).abs() < 1e-6)
        .map(|f| f.area)
        .sum();
    assert!((ring - 112.31).abs() < 0.05, "end ring {ring}");
}

/// Onshape's Verrundung 4 on pi7zoll-gehäuse's right foot: 3 mm rounds on the edges a cut plane
/// makes across a pocket's two walls (extruded splines, a face per span), meeting them at 3.4°.
/// The ball touches each wall a dozen spans from the edge and the plane past the arm the edge
/// tops, so each round is one cylinder taking the arm whole; at the pocket's floor both rails
/// stop on the floor's plane (the plane runs on 0.5 mm over the floor's wall), which grows to
/// the round. As Onshape: each cylinder 109.619 mm², the floor 1816.224 mm², the cut plane's
/// rest 242.722 mm².
#[test]
fn fillet_round_a_cut_pocket_wall() {
    let mut k = NativeKernel::new();
    let b =
        k.insert(bodyio::read(include_bytes!("data/fillet_round_cut_pocket_wall.body")).unwrap());
    let v0 = k.mass_properties(b).unwrap().volume;
    let r = k
        .fillet_with(b, &[EdgeId(565), EdgeId(570)], &FilletSpec::radius(3.0))
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((624.18..624.21).contains(&removed), "{removed}");
    let faces = k.faces(out).unwrap();
    let rounds: Vec<f64> = faces
        .iter()
        // (The part's other cylinders, its holes, lie past x = -62.)
        .filter(|f| f.kind == SurfaceKind::Cylinder && (-61.0..-50.0).contains(&f.center.x))
        .map(|f| f.area)
        .collect();
    assert!(
        rounds.len() == 2 && rounds.iter().all(|a| (a - 109.619).abs() < 1e-3),
        "rounds {rounds:?}"
    );
    let floor: f64 = faces
        .iter()
        .filter(|f| f.kind == SurfaceKind::Plane && (f.center.x + 71.6).abs() < 1e-6)
        .map(|f| f.area)
        .sum();
    assert!((floor - 1816.224).abs() < 1e-3, "floor {floor}");
    let cut: f64 = faces
        .iter()
        // The cut plane: 0.866 y − 0.5 z = −50.49.
        .filter(|f| {
            f.kind == SurfaceKind::Plane
                && (0.75f64.sqrt() * f.center.y - 0.5 * f.center.z + 50.49).abs() < 0.01
        })
        .map(|f| f.area)
        .sum();
    assert!((cut - 242.722).abs() < 1e-3, "cut plane {cut}");
}

/// The same on the left foot, whose pocket opens through the outer wall by a 3 mm round: each
/// round runs (by tangent propagation) round that round, as big as itself, onto the outer
/// wall's edge, so its ball can't roll round it and is the round's own there. Onshape's corner:
/// a sphere about where the two cylinders' axes meet, between their sections and the round's
/// own section there, which cuts the round. As Onshape: the spheres 18.897 mm², the cylinders
/// 102.417 (twice), 82.252 and 56.780 mm².
#[test]
fn fillet_round_a_rounded_pocket_mouth() {
    let mut k = NativeKernel::new();
    let b = k.insert(
        bodyio::read(include_bytes!(
            "data/fillet_round_rounded_pocket_mouth.body"
        ))
        .unwrap(),
    );
    let v0 = k.mass_properties(b).unwrap().volume;
    let r = k
        .fillet_with(b, &[EdgeId(647), EdgeId(650)], &FilletSpec::radius(3.0))
        .unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((734.52..734.55).contains(&removed), "{removed}");
    let faces = k.faces(out).unwrap();
    // (The part's other cylinders, its holes, are under 33 mm² or 179 mm².)
    let areas = |kind: SurfaceKind, range: std::ops::Range<f64>| -> Vec<f64> {
        let mut a: Vec<f64> = faces
            .iter()
            .filter(|f| f.kind == kind && range.contains(&f.area))
            .map(|f| f.area)
            .collect();
        a.sort_by(f64::total_cmp);
        a
    };
    let near = |got: &[f64], want: &[f64]| {
        got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3)
    };
    let spheres = areas(SurfaceKind::Sphere, 0.0..f64::INFINITY);
    assert!(near(&spheres, &[18.897, 18.897]), "spheres {spheres:?}");
    let rounds = areas(SurfaceKind::Cylinder, 50.0..150.0);
    assert!(
        near(&rounds, &[56.780, 82.252, 102.417, 102.417]),
        "rounds {rounds:?}"
    );
}

/// A 5 mm chamfer round a 2 mm hole's rim in a floor rounded 2 mm along an edge nearby (issue
/// #155): its contact on the floor reaches the round's tangent edge and sits there, leaving
/// the floor and the round at the same point. The rolling ball grazed the round there again and
/// again without moving on, and the rebuild never finished; the local chamfer now gives up
/// there, and the chamfer is answered (built, or refused) at once.
#[test]
fn chamfer_whose_contact_sits_on_a_rounds_edge_is_answered() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut k = NativeKernel::new();
        let b =
            k.insert(bodyio::read(include_bytes!("data/chamfer_hole_beside_fillet.body")).unwrap());
        let r = k.chamfer_with(
            b,
            &[EdgeId(27)],
            &ChamferOpts::new(ChamferSpec::EqualDistance(5.0)),
        );
        let valid = r.map(|r| k.get(r.bodies[0]).unwrap().check().is_empty());
        let _ = tx.send(valid);
    });
    let r = rx
        .recv_timeout(std::time::Duration::from_secs(60))
        .expect("the chamfer is answered within a minute");
    assert!(r.is_err() || r == Ok(true), "{r:?}");
}

/// A hemisphere's rim chamfered with two distances measured along the faces' tangent planes
/// (ChamferMeasure::Tangent): on the ball, of radius R, a tangent distance d lands at the angle
/// atan(d/R) round it from the rim, so the tangent distance R·tan(2·asin(c/2R)) lands at the
/// end of the chord c. brep-bench's `chamfer/hemisphere-rim-two-distances`: 2 on the flat face
/// and a chord of 1 on the ball of radius 5, the chamfer the cone between the circle of radius
/// 3 and the circle of radius 4.9 at the height 3√11/10. (The chamfer's section is a straight
/// line between points told along the two tangents: told as the tangent distances themselves
/// it met the ball short of there, at the height 0.9555.)
#[test]
fn a_tangent_distance_on_a_ball_lands_at_its_angle_round_it() {
    use nalgebra::Point3;
    use std::f64::consts::PI;
    let mut k = NativeKernel::new();
    let ball = k
        .primitive(&Primitive::ball(Point3::origin(), 5.0))
        .unwrap()
        .first()
        .unwrap();
    let above = Profile::of(
        Plane::xy(0.0),
        vec![Loop::rectangle(-20.0, -20.0, 20.0, 20.0)],
    );
    let above = k
        .extrude_with(&above, &ExtrudeSpec::normal_to(&above, 20.0))
        .unwrap()
        .first()
        .unwrap();
    let half = k
        .boolean(BoolOp::Intersect, ball, &[above])
        .unwrap()
        .first()
        .unwrap();
    let rim = k.edge_at(half, Point3::new(0.0, -5.0, 0.0)).unwrap();
    let on_ball = 5.0 * (2.0 * (1.0f64 / 10.0).asin()).tan();
    let h = 3.0 * 11f64.sqrt() / 10.0;
    let want_volume = PI * (250.0 / 3.0 - (25.0 * h - h.powi(3) / 3.0))
        + PI * h * (9.0 + 3.0 * 4.9 + 4.9 * 4.9) / 3.0;
    let want_area = 9.0 * PI + 10.0 * PI * (5.0 - h) + 7.9 * PI * (1.9f64 * 1.9 + h * h).sqrt();
    // (Whichever of the rim's two faces the first distance falls on.)
    let hit = [(on_ball, 2.0), (2.0, on_ball)].into_iter().any(|(a, c)| {
        let mut opts = ChamferOpts::new(ChamferSpec::TwoDistances(a, c));
        opts.measurement = ChamferMeasure::Tangent;
        let out = k.chamfer_with(half, &[rim], &opts).unwrap().bodies[0];
        let m = k.mass_properties(out).unwrap();
        let body = k.get(out).unwrap();
        assert_eq!(
            body.check_with(topo::CheckLevel::Full),
            Vec::<String>::new()
        );
        (m.volume - want_volume).abs() < 1e-9 * want_volume
            && (m.surface_area - want_area).abs() < 1e-9 * want_area
    });
    assert!(hit, "neither order of the two distances gives the chamfer");
}

/// A ball on a post, the concave edge between them chamfered with two distances by the tangent
/// measure: brep-bench's `chamfer/ball-on-post-two-distances`, 2 down the post and a chord of 1
/// on the ball. A concave chamfer fills the groove up to its line, and the ball bulges into the
/// groove: the tool's side on the ball is the chord to where the line meets it, not the ball's
/// tangent at the edge, which stops short of there (the fill ended 0.16 below the line's end
/// on the ball, the volume 0.19 short).
#[test]
fn a_chamfer_fills_a_concave_edge_beside_a_ball_up_to_its_line() {
    use nalgebra::Point3;
    use std::f64::consts::PI;
    let mut k = NativeKernel::new();
    let post = Profile::of(Plane::xy(0.0), vec![Loop::circle([0.0, 0.0], 3.0)]);
    let post = k
        .extrude_with(&post, &ExtrudeSpec::normal_to(&post, 10.0))
        .unwrap()
        .first()
        .unwrap();
    let ball = k
        .primitive(&Primitive::ball(Point3::new(0.0, 0.0, 10.0), 5.0))
        .unwrap()
        .first()
        .unwrap();
    let joined = k
        .boolean(BoolOp::Union, post, &[ball])
        .unwrap()
        .first()
        .unwrap();
    let edge = k.edge_at(joined, Point3::new(0.0, -3.0, 6.0)).unwrap();
    let on_ball = 5.0 * (2.0 * (1.0f64 / 10.0).asin()).tan();
    let want = PI * (1620386.0 + 10431.0 * 11f64.sqrt()) / 7500.0;
    let hit = [(on_ball, 2.0), (2.0, on_ball)].into_iter().any(|(a, c)| {
        let mut opts = ChamferOpts::new(ChamferSpec::TwoDistances(a, c));
        opts.measurement = ChamferMeasure::Tangent;
        let out = k.chamfer_with(joined, &[edge], &opts).unwrap().bodies[0];
        let volume = k.mass_properties(out).unwrap().volume;
        let body = k.get(out).unwrap();
        assert_eq!(
            body.check_with(topo::CheckLevel::Full),
            Vec::<String>::new()
        );
        (volume - want).abs() < 1e-9 * want
    });
    assert!(hit, "neither order of the two distances fills the groove");
}

/// Issue 242: a post of radius 50 with a hole of radius 25 cut halfway through its foot, the
/// foot's edges rounded to 5. The rim's round on one side of the hole and the round along the
/// hole's far side each run out of floor beside a wall of the other's (the hole's wall comes
/// round to both sides), but at corners of their own, far apart: they are not welded to each
/// other (their radii shrunk), each is mitred with its own neighbour. The rim and the hole's
/// two sides alone have a closed form to integrate (736205.345); with the hole's end too the
/// corners where it meets the sides are patches (Onshape: 735910.102, area 47531.943).
#[test]
fn rounds_that_run_out_of_floor_at_corners_of_their_own_are_not_welded() {
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let mut rod = |base: Point3<f64>, dir: Vector3<f64>, r: f64, l: f64| {
        let s = Profile::of(
            Plane::square_to(base, dir),
            vec![Loop::circle([0.0, 0.0], r)],
        );
        k.extrude_with(&s, &ExtrudeSpec::normal_to(&s, l))
            .unwrap()
            .first()
            .unwrap()
    };
    let post = rod(Point3::origin(), Vector3::z(), 50.0, 100.0);
    let hole = rod(Point3::new(0.0, -80.0, 0.0), Vector3::y(), 25.0, 80.0);
    let body = k
        .boolean(BoolOp::Subtract, post, &[hole])
        .unwrap()
        .first()
        .unwrap();
    let rim = Point3::new(0.0, 50.0, 0.0);
    let sides = [
        Point3::new(25.0, -20.0, 0.0),
        Point3::new(-25.0, -20.0, 0.0),
    ];
    let end = Point3::origin();
    for (at, volume, slack) in [
        (vec![rim, sides[0], sides[1]], 736205.345, 0.1),
        (vec![rim, sides[0], sides[1], end], 735915.0, 6.0),
    ] {
        let edges: Vec<EdgeId> = at.iter().map(|p| k.edge_at(body, *p).unwrap()).collect();
        let out = k.fillet(body, &edges, 5.0).unwrap().bodies[0];
        assert!(k.get(out).unwrap().check().is_empty());
        let got = k.mass_properties(out).unwrap().volume;
        assert!((got - volume).abs() < slack, "{got} for {} edges", at.len());
    }
}

/// A chamfer's first distance lies on the face named for it (`ChamferOpts::first_on`), whichever
/// way the edge runs and whichever of its faces comes first: a frustum capped by a ball, its
/// rim (picked as the edges between the cone and the ball) chamfered by a distance and an
/// angle, gives one solid with the distance named on the cone and another with it on the ball,
/// and the same again when the body is built mirrored (the rim running the other way round).
#[test]
fn a_chamfers_first_distance_lies_on_the_face_named_for_it() {
    use nalgebra::{Point3, Vector3};
    let volumes = |up: f64| -> [f64; 2] {
        let mut k = NativeKernel::new();
        let z = Vector3::z() * up;
        let frustum = k
            .primitive(&Primitive::cone(Point3::origin(), z, 2.0, 4.0, 3.0))
            .unwrap()
            .first()
            .unwrap();
        let ball = k
            .primitive(&Primitive::ball(Point3::origin(), 5.0))
            .unwrap()
            .first()
            .unwrap();
        let slab = Profile::of(
            Plane::square_to(Point3::origin() + z * 3.0, z),
            vec![Loop::rectangle(-6.0, -6.0, 6.0, 6.0)],
        );
        let slab = k
            .extrude_with(&slab, &ExtrudeSpec::normal_to(&slab, 3.0))
            .unwrap()
            .first()
            .unwrap();
        let cap = k
            .boolean(BoolOp::Intersect, ball, &[slab])
            .unwrap()
            .first()
            .unwrap();
        let body = k
            .boolean(BoolOp::Union, frustum, &[cap])
            .unwrap()
            .first()
            .unwrap();
        let rim = k
            .edges_between(body, SurfaceKind::Cone, SurfaceKind::Sphere)
            .unwrap();
        assert!(!rim.is_empty());
        [SurfaceKind::Cone, SurfaceKind::Sphere].map(|kind| {
            let spec = ChamferSpec::DistanceAngle {
                distance: 1.0,
                angle: 45f64.to_radians(),
            };
            let opts = ChamferOpts::new(spec).first_on(k.face_of(body, kind).unwrap());
            let out = k.chamfer_with(body, &rim, &opts).unwrap().bodies[0];
            assert!(k.get(out).unwrap().check().is_empty());
            k.mass_properties(out).unwrap().volume
        })
    };
    let (a, b) = (volumes(1.0), volumes(-1.0));
    assert!((a[0] - a[1]).abs() > 1e-3, "{a:?}");
    assert!(
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9,
        "{a:?} {b:?}"
    );
}

/// A cylinder cut on a slant, its rim (an ellipse, where the cut's plane and the wall meet at
/// an angle that changes round it) chamfered by a distance and an angle: by the local chamfer,
/// its offsets a law round the rim, not by the blend tool (whose section is the triangle on
/// the faces' tangent planes at the rim, which the wall curves away from). Its edge on the
/// cut is the distance from the rim all the way round.
#[test]
fn a_slant_cut_cylinders_rim_chamfered_by_distance_and_angle() {
    use nalgebra::{Point3, Unit, Vector3};
    let mut k = NativeKernel::new();
    let rod = k
        .primitive(&Primitive::cylinder(
            Point3::origin(),
            Vector3::z(),
            5.0,
            20.0,
        ))
        .unwrap()
        .first()
        .unwrap();
    // A wedge whose underside rises from z = 12 at x = −10 to z = 16 at x = 10.
    let side = Plane {
        origin: Point3::new(0.0, -10.0, 0.0),
        x_dir: Vector3::x_axis(),
        normal: Unit::new_normalize(-Vector3::y()),
    };
    let outline = Loop::from_point([-10.0, 12.0])
        .line_to([10.0, 16.0])
        .line_to([10.0, 30.0])
        .line_to([-10.0, 30.0])
        .close();
    let wedge = k
        .extrude_with(
            &Profile::of(side, vec![outline]),
            &ExtrudeSpec::blind(Vector3::y_axis(), 20.0),
        )
        .unwrap()
        .first()
        .unwrap();
    let cut = k
        .boolean(BoolOp::Subtract, rod, &[wedge])
        .unwrap()
        .first()
        .unwrap();
    let b = std::sync::Arc::clone(k.get(cut).unwrap());
    // The cut's plane (z = 14 + 0.2 x) and the rim on it.
    let on_cut = |p: &Point3<f64>| (p.z - 14.0 - 0.2 * p.x).abs() < 1e-7;
    let slant = (0..b.faces.len())
        .find(|&f| {
            matches!(b.faces[f].surf, Surface::Plane { .. })
                && on_cut(&b.faces[f].surf.eval(0.0, 0.0))
        })
        .expect("the cut's face");
    let rim: Vec<EdgeId> = (0..b.edges.len())
        .filter(|&e| !b.edges[e].degenerate && on_cut(&b.edges[e].point(b.edges[e].mid_t())))
        .map(|e| EdgeId(e as u64))
        .collect();
    assert!(!rim.is_empty());
    let spec = ChamferSpec::DistanceAngle {
        distance: 1.0,
        angle: 45f64.to_radians(),
    };
    let opts = ChamferOpts::new(spec).first_on(FaceId(slant as u64));
    let out = k.chamfer_with(cut, &rim, &opts).unwrap().bodies[0];
    let o = k.get(out).unwrap();
    let faults = o.check();
    assert!(faults.is_empty(), "{faults:?}");
    // The rim itself, closely sampled: the cylinder's points on the cut.
    let rim_points: Vec<Point3<f64>> = (0..40_000)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 40_000.0;
            Point3::new(5.0 * a.cos(), 5.0 * a.sin(), 14.0 + a.cos())
        })
        .collect();
    let mut seen = 0;
    let ef = o.edge_faces();
    let up = Vector3::new(-0.2, 0.0, 1.0).normalize();
    for (ei, e) in o.edges.iter().enumerate().filter(|(_, e)| !e.degenerate) {
        let mid = e.point(e.mid_t());
        if !on_cut(&mid) || mid.x.hypot(mid.y) > 4.9 {
            continue;
        }
        // (The chamfer's face along this edge: the one that isn't the cut's.)
        let chamfer = ef[ei]
            .iter()
            .map(|&f| &o.faces[f])
            .find(|f| !matches!(f.surf, Surface::Plane { .. }))
            .expect("the chamfer's face");
        for i in 0..=8 {
            let p = e.point(e.t[0] + (e.t[1] - e.t[0]) * i as f64 / 8.0);
            // The chamfer leaves the cut at the angle given, all the way round.
            let (u, v) = chamfer.surf.project(&p, None);
            let lean = chamfer.surf.normal(u, v).dot(&up).abs().acos().to_degrees();
            assert!(
                (lean - 45.0).abs() < 1e-3,
                "the chamfer leaves the cut at {lean} degrees at {p:?}"
            );
            let d = rim_points
                .iter()
                .map(|q| (q - p).norm())
                .fold(f64::INFINITY, f64::min);
            assert!(
                (d - 1.0).abs() < 1e-5,
                "the chamfer's edge is {d} from the rim at {p:?}"
            );
            seen += 1;
        }
    }
    assert!(seen > 0, "the chamfer's edge on the cut");
}

/// A rim chamfered in closed form (`native::rim_blend`): a drum's top rim, a whole circle
/// between its side and its top, cut back to two circles with a cone between them, by equal
/// distances, by two, and by a distance and an angle. What is cut off is a ring of
/// triangular section, its volume the triangle's area round its centre of area (Pappus).
#[test]
fn a_drums_rim_chamfered_in_closed_form() {
    use nalgebra::{Point3, Vector3};
    use std::f64::consts::PI;
    let (r, h) = (5.0, 10.0);
    let drum = |k: &mut NativeKernel| {
        k.primitive(&Primitive::cylinder(Point3::origin(), Vector3::z(), r, h))
            .unwrap()
            .first()
            .unwrap()
    };
    // The ring cut off where the chamfer runs `across` the top and `down` the side.
    let ring = |across: f64, down: f64| 2.0 * PI * (r - across / 3.0) * (across * down / 2.0);
    let whole = PI * r * r * h;
    let rim_and_top = |k: &NativeKernel, b: BodyId| {
        let rim = k
            .edges(b)
            .unwrap()
            .into_iter()
            .find(|e| e.circle.is_some_and(|c| (c.center.z - h).abs() < 1e-9))
            .unwrap()
            .id;
        let top = k
            .faces(b)
            .unwrap()
            .into_iter()
            .find(|f| f.kind == SurfaceKind::Plane && (f.center.z - h).abs() < 1e-9)
            .unwrap()
            .id;
        (rim, top)
    };
    let check = |k: &NativeKernel, out: BodyId, want: f64| {
        let b = k.get(out).unwrap();
        assert!(b.check().is_empty(), "{:?}", b.check());
        assert_eq!(
            b.faces().len(),
            4,
            "the side, the top, the bottom and the cone"
        );
        assert_eq!(
            b.faces()
                .iter()
                .filter(|f| matches!(f.surf, Surface::Cone { .. }))
                .count(),
            1
        );
        let v = k.mass_properties(out).unwrap().volume;
        assert!((v - want).abs() < 1e-9 * want, "{v} for {want}");
    };

    let mut k = NativeKernel::new();
    let b = drum(&mut k);
    let (rim, top) = rim_and_top(&k, b);
    let out = k
        .chamfer(b, &[rim], ChamferSpec::EqualDistance(1.0))
        .unwrap()
        .first()
        .unwrap();
    check(&k, out, whole - ring(1.0, 1.0));

    let opts = ChamferOpts::new(ChamferSpec::TwoDistances(1.0, 2.0)).first_on(top);
    let out = k.chamfer_with(b, &[rim], &opts).unwrap().first().unwrap();
    check(&k, out, whole - ring(1.0, 2.0));

    // One across the top at 60° to it: √3 down the side.
    let opts = ChamferOpts::new(ChamferSpec::DistanceAngle {
        distance: 1.0,
        angle: PI / 3.0,
    })
    .first_on(top);
    let out = k.chamfer_with(b, &[rim], &opts).unwrap().first().unwrap();
    check(&k, out, whole - ring(1.0, 3f64.sqrt()));
}

/// A knife edge: a plane tangent to a cylinder cut into the solid (a user's document, Fillet 2),
/// where the material between them thins to nothing. The faces' tangent lines never part there,
/// so the ball's contacts come from the exact surfaces: the ball (6.82 mm) rolls where the sliver
/// is as thick as it is wide, 2·√(R·r) along the plane, and rounds the tip off. Either of the
/// two knife edges (on the cylinder's two sides) gives one round and one face more. The area the
/// round takes off, between the plane, the cylinder and the ball's arc, is worked out apart
/// (95.186 mm² along the 35.61 mm prism); a chamfer of such an edge builds too.
#[test]
fn knife_edge_fillet_rounds_the_tip_off() {
    for edge in [3, 11] {
        let mut k = NativeKernel::new();
        let b = k.insert(bodyio::read(include_bytes!("data/docs/knife_edge_prism.body")).unwrap());
        let v0 = k.mass_properties(b).unwrap().volume;
        let faces = k.get(b).unwrap().faces.len();
        let out = k
            .fillet_with(b, &[EdgeId(edge)], &FilletSpec::radius(6.82))
            .unwrap()
            .bodies[0];
        assert!(k.get(out).unwrap().check().is_empty());
        assert_eq!(k.get(out).unwrap().faces.len(), faces + 1, "edge {edge}");
        let removed = v0 - k.mass_properties(out).unwrap().volume;
        assert!(
            (removed - 95.186 * 35.61).abs() < 1.0,
            "edge {edge}: {removed}"
        );

        let chamfered = k
            .chamfer(b, &[EdgeId(edge)], ChamferSpec::EqualDistance(5.0))
            .unwrap()
            .bodies[0];
        assert!(k.get(chamfered).unwrap().check().is_empty());
        assert_eq!(
            k.get(chamfered).unwrap().faces.len(),
            faces + 1,
            "edge {edge}"
        );
        let cut = v0 - k.mass_properties(chamfered).unwrap().volume;
        assert!((10.0..30.0).contains(&cut), "edge {edge}: {cut}");
    }
}

/// A bowl (a shell between two spheres) with four slots cut through its wall, from a Document's
/// Fillet. Each slot's floor is a thin cone and meets its two walls in concave edges across the
/// wall's thickness, from the inner sphere to the outer one at a slant: a fillet there fills the
/// corner (r²(1 − π/4) = 9.58 mm² of section along the 11.8 mm edge, a little less here where
/// the slanted spheres end it) and ends on both spheres. Two things went wrong. The rail found
/// where it leaves its wall was one of two balls of the wall's plane and the cone's that touch
/// both, on the cone's other branch, so the strip was thought to leave and come back and the
/// local fillet gave up; the blend tool then cut its tool square to the edge at its ends, and the
/// result, valid, held a fin past the outer sphere and a gap by the inner one (121 mm³ more than
/// the wall holds). And where the slot's wall lies in a plane through the bowl's axis (the
/// sphere's seam), the end on the inner sphere is round the seam's vertex: the face grown over
/// the corner lost the seam's detour.
#[test]
fn concave_fillet_across_a_bowls_wall_ends_on_its_spheres() {
    // The slot floor's edges: each slot's two.
    let edges = [42, 43, 48, 50, 53, 54, 57, 39];
    let mut gains = Vec::new();
    for edge in edges {
        let mut k = NativeKernel::new();
        let b =
            k.insert(bodyio::read(include_bytes!("data/docs/bowl_slot_floor_edge.body")).unwrap());
        let v0 = k.mass_properties(b).unwrap().volume;
        let faces = k.get(b).unwrap().faces.len();
        let out = k
            .fillet_with(b, &[EdgeId(edge)], &FilletSpec::radius(6.68))
            .unwrap_or_else(|e| panic!("edge {edge}: {e}"))
            .bodies[0];
        let result = k.get(out).unwrap();
        assert!(result.check().is_empty(), "edge {edge}");
        assert_eq!(result.faces.len(), faces + 1, "edge {edge}");
        let gain = k.mass_properties(out).unwrap().volume - v0;
        // The corner's section along the edge, at most (the slanted ends take some of it).
        let section = 6.68_f64.powi(2) * (1.0 - std::f64::consts::FRAC_PI_4);
        assert!(
            (0.9 * section * 11.811..section * 11.811).contains(&gain),
            "edge {edge}: {gain}"
        );
        gains.push(gain);
    }
    // The slots are alike: so are their fillets.
    assert!(
        gains.iter().all(|g| (g - gains[0]).abs() < 1e-3 * gains[0]),
        "{gains:?}"
    );
}

/// A plate 8 mm thick with a drum r 23.5 standing on it (half of one, cut at x = 0) and a tube
/// r 10.5 leaning against the drum at about 25°, fused: the drum's foot on the plate and the
/// tube's, both concave, meet at the vertex where the valley between tube and drum reaches the
/// plate, and the tube's foot ends 1.9 mm from the plate's side. The body and the two feet.
fn boss_on_plate_by_a_drum(k: &mut NativeKernel) -> (BodyId, EdgeId, EdgeId) {
    boss_on_plate_by_a_drum_seamed(k, 0.0)
}

/// [`boss_on_plate_by_a_drum`] with the tube turned by `turn` about its axis: its seam elsewhere.
fn boss_on_plate_by_a_drum_seamed(k: &mut NativeKernel, turn: f64) -> (BodyId, EdgeId, EdgeId) {
    use nalgebra::{Point3, Unit, Vector3};
    let mut add = |p: Primitive| k.primitive(&p).unwrap().bodies[0];
    let block = |min: [f64; 3], max: [f64; 3]| Primitive::Box {
        min: Point3::from(min),
        max: Point3::from(max),
    };
    let plate = add(block([0.0, 0.0, -22.5], [42.0, 8.0, 22.5]));
    let drum = add(Primitive::Cylinder {
        base: Point3::origin(),
        axis: Vector3::y_axis(),
        radius: 23.5,
        height: 45.0,
    });
    let axis = Unit::new_normalize(Vector3::new(0.4226, 0.8619, 0.2801));
    let base = Point3::new(9.591, 9.476, 10.096) - 30.0 * axis.into_inner();
    let tube = add(Primitive::Cylinder {
        base,
        axis,
        radius: 10.5,
        height: 70.0,
    });
    let tube = if turn == 0.0 {
        tube
    } else {
        let about = nalgebra::Translation3::from(base.coords)
            * nalgebra::UnitQuaternion::from_axis_angle(&axis, turn)
            * nalgebra::Translation3::from(-base.coords);
        k.transform(tube, &about).unwrap().bodies[0]
    };
    let mut add = |p: Primitive| k.primitive(&p).unwrap().bodies[0];
    let back = add(block([-60.0, -60.0, -60.0], [0.0, 80.0, 60.0]));
    let below = add(block([-60.0, -60.0, -60.0], [80.0, 0.0, 60.0]));
    let all = k
        .boolean(BoolOp::Union, plate, &[drum, tube])
        .unwrap()
        .bodies[0];
    let b = k
        .boolean(BoolOp::Subtract, all, &[back, below])
        .unwrap()
        .bodies[0];
    let feet = edges_near(k, b, &[[21.77, 8.0, -8.85], [17.85, 8.0, 17.77]]);
    (b, feet[0], feet[1])
}

/// A boss (a tilted tube) standing on a plate against a drum rising from it (as in a user's
/// part): the drum's foot and the tube's meet at an angle at the vertex where the valley
/// between them reaches the plate, and both are concave.
/// The two fillets' rails on the plate cross past the vertex on the tube's strip run on, and the
/// mitre goes on the same way, up to the valley within a radius or so of the vertex. It was
/// followed back along the tube's strip instead, where the two strips stay almost parallel
/// (the tube hugs the drum for 15 mm), to a far end by the next corner, off the face beyond:
/// "a mitre's end outside the face beyond", or a set-back corner patch where that failed
/// differently. Each fillet alone adds one face (and about r²(1 − π/4) a millimetre of edge,
/// more along the tube's slant); together, the corner mitred adds no face of its own.
#[test]
fn concave_fillets_of_a_boss_and_a_drum_meet_in_a_mitre() {
    let mut k = NativeKernel::new();
    let (b, drum_foot, tube_foot) = boss_on_plate_by_a_drum(&mut k);
    let v0 = k.mass_properties(b).unwrap().volume;
    let faces = k.get(b).unwrap().faces.len();
    let mut fillet = |edges: &[EdgeId], r: f64| {
        let spec = FilletSpec {
            propagate: false,
            ..FilletSpec::radius(r)
        };
        let out = k
            .fillet_with(b, edges, &spec)
            .unwrap_or_else(|e| panic!("edges {edges:?}, r {r}: {e}"))
            .bodies[0];
        let result = k.get(out).unwrap();
        assert!(result.check().is_empty(), "edges {edges:?}, r {r}");
        (
            result.faces.len() as isize - faces as isize,
            k.mass_properties(out).unwrap().volume - v0,
        )
    };
    for r in [0.5, 1.0, 2.0, 3.0, 3.5, 4.0] {
        let (_, drum) = fillet(&[drum_foot], r);
        let (added_tube, tube) = fillet(&[tube_foot], r);
        assert_eq!(added_tube, 1, "r {r}");
        let (added, gain) = fillet(&[tube_foot, drum_foot], r);
        assert_eq!(added, 2, "r {r}");
        // The strips overlap a little round the corner: the mitre takes the sum less that.
        assert!(
            (0.9 * (drum + tube)..drum + tube).contains(&gain),
            "r {r}: {gain} of {drum} + {tube}"
        );
    }
}

/// The same tube's fillet alone runs off the plate's side wall (the plate is 1.9 mm wide beside
/// the tube's end by the drum): its plate rail leaves across the plate's edge, and the plane of
/// the wall cuts the strip lengthwise from there to the drum. The cut on the drum goes inside its
/// face down to the wall's line, and the cut on the wall (the plane run up past the plate's
/// edge) is a curve that turns back across the strip, not one the section's fractions run along.
/// Radii past the 1.4 mm where the rail leaves the plate (at 5 the cut runs over the tube's rail
/// and back, the strip in two) gain about the 10.5 mm³ a mm² of the radius the smaller ones do,
/// a little more as the pocket by the drum fills.
#[test]
fn a_fillet_that_runs_off_the_plate_s_side_is_cut_by_the_wall() {
    for (r, strips) in [(2.0, 1), (3.0, 1), (4.0, 1), (5.0, 2)] {
        let mut k = NativeKernel::new();
        let (b, _, tube_foot) = boss_on_plate_by_a_drum(&mut k);
        let v0 = k.mass_properties(b).unwrap().volume;
        let faces = k.get(b).unwrap().faces.len();
        let spec = FilletSpec {
            propagate: false,
            ..FilletSpec::radius(r)
        };
        let out = k
            .fillet_with(b, &[tube_foot], &spec)
            .unwrap_or_else(|e| panic!("r {r}: {e}"))
            .bodies[0];
        let result = k.get(out).unwrap();
        assert!(result.check().is_empty(), "r {r}");
        assert_eq!(result.faces.len(), faces + strips, "r {r}");
        let gain = k.mass_properties(out).unwrap().volume - v0;
        assert!((9.5 * r * r..13.0 * r * r).contains(&gain), "r {r}: {gain}");
    }
}

/// [`boss_on_plate_by_a_drum`]'s rounds with the tube's seam a quarter turn at a time: the same
/// wherever it lies. At a half turn the seam runs down to the plate 0.8 mm from the tube's foot's
/// end, and its rail crossed the seam there: that crossing was taken for its exit (into no face),
/// the round in seven faces at R1; at R5 the end cut over the rail crossed the seam whole, its
/// face unsplit, and once split it left the end face's cut a piece short.
#[test]
fn boss_and_drum_rounds_are_the_same_wherever_the_tube_s_seam_lies() {
    let q = std::f64::consts::FRAC_PI_2;
    let round = |turn: f64, foot: usize, r: f64| {
        let mut k = NativeKernel::new();
        let (b, drum, tube) = boss_on_plate_by_a_drum_seamed(&mut k, turn);
        let faces = k.get(b).unwrap().faces.len();
        let v0 = k.mass_properties(b).unwrap().volume;
        let picks = [vec![drum], vec![tube], vec![tube, drum]][foot].clone();
        let out = k
            .fillet_with(b, &picks, &FilletSpec::radius(r))
            .unwrap_or_else(|e| panic!("turn {turn}, foot {foot}, r {r}: {e}"))
            .bodies[0];
        let result = k.get(out).unwrap();
        assert!(result.check().is_empty(), "turn {turn}, foot {foot}, r {r}");
        (
            result.faces.len() as isize - faces as isize,
            k.mass_properties(out).unwrap().volume - v0,
        )
    };
    for foot in 0..3 {
        for r in [1.0, 2.0, 5.0] {
            let (added, gain) = round(0.0, foot, r);
            for turn in [q, 2.0 * q, 3.0 * q] {
                let (a, g) = round(turn, foot, r);
                assert_eq!(a, added, "turn {turn}, foot {foot}, r {r}");
                assert!(
                    (g - gain).abs() < 1e-6 * gain,
                    "turn {turn}, foot {foot}, r {r}: {g} vs {gain}"
                );
            }
        }
    }
}

/// A leaning tube's foot fillet by a drum, cut by the plate's side wall where its rail runs off
/// the plate: wide enough, the wall cuts right across it, over the tube's own rail and back.
#[test]
fn a_fillet_cut_right_across_by_the_plate_s_side_is_in_two() {
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let mut solid = |p: Primitive| k.primitive(&p).unwrap().bodies[0];
    let plate = solid(Primitive::block(
        Point3::new(-30.0, -22.5, -8.0),
        Point3::new(45.0, 22.5, 0.0),
    ));
    let drum = solid(Primitive::cylinder(
        Point3::new(0.0, 0.0, -8.0),
        Vector3::z(),
        24.0,
        45.0,
    ));
    // (From its top down: its seam is then away from the foot.)
    let lean = Vector3::new(0.4, 0.3, 0.75_f64.sqrt());
    let top = Point3::new(9.0, 10.0, 0.0) + lean * 38.0;
    let tube = solid(Primitive::cylinder(top, -lean, 10.0, 40.0));
    let body = k
        .boolean(BoolOp::Union, plate, &[drum, tube])
        .unwrap()
        .bodies[0];
    let foot = k
        .edges(body)
        .unwrap()
        .iter()
        .find(|e| e.curve == CurveKind::Ellipse && e.mid.z.abs() < 1e-9)
        .unwrap()
        .id;
    // As built, turned and moved, and that at half the size.
    let turn = Transform::new(
        Vector3::new(37.0, -12.5, 20.25),
        Vector3::new(0.3, 0.6, -0.2),
    );
    let turned = k.transform(body, &turn).unwrap().bodies[0];
    let half = k.scale(turned, Point3::origin(), 0.5).unwrap().bodies[0];
    for (b, s) in [(body, 1.0), (turned, 1.0), (half, 0.5)] {
        let v0 = k.mass_properties(b).unwrap().volume;
        let faces = k.get(b).unwrap().faces.len();
        // (The tube's rail is past the wall for a stretch from 4.9.)
        for (r, strips) in [(4.0, 1), (5.0, 2), (8.0, 2)] {
            let spec = FilletSpec {
                propagate: false,
                ..FilletSpec::radius(r * s)
            };
            let out = k
                .fillet_with(b, &[foot], &spec)
                .unwrap_or_else(|e| panic!("size {s}, r {r}: {e}"))
                .bodies[0];
            let result = k.get(out).unwrap();
            assert!(result.check().is_empty(), "size {s}, r {r}");
            assert_eq!(result.faces.len(), faces + strips, "size {s}, r {r}");
            let gain = (k.mass_properties(out).unwrap().volume - v0) / (r * r * s.powi(3));
            assert!((9.5..11.0).contains(&gain), "size {s}, r {r}: {gain}");
        }
    }
}

/// A pipe's bore cut by a cylinder of its own radius, coaxial with the straight leg and running
/// back into the bend (a Document's Extruded Cut: the boolean left an open shell). The bore's
/// torus is tangent to the cylinder all round the circle where the bend meets the leg, yet
/// crosses it, along two curves leaving that circle where the curvatures across it change sign,
/// so the pair has to be intersected although the faces touch along an edge; those curves end
/// on the circle, flat to it, and must cut it there. The bend's outer wall inside the tool goes
/// (a crescent a few hundredths of a millimetre thick). Nothing in it is tied to the placement:
/// the same pipe turned about a slanted axis and moved off the origin, its seams (the
/// cylinders' and the torus's) at several angles, and a tenth and ten times the size.
#[test]
fn cylinder_in_a_bore_runs_back_into_the_bend() {
    BoreCase::all(BoreCase::SEAMS.iter().flat_map(|&seams| {
        BoreCase::PLACED.iter().map(move |&placed| BoreCase {
            seams,
            placed,
            ..BoreCase::default()
        })
    }));
}

/// The same with the tool's profile circle three arcs (three rulings on its side), the two
/// joined, the pipe cut from the tool, and what they share (the crescent alone), with the pipe
/// first and with the tool first: the curves then run on the cylinder through the circle the
/// surfaces touch along, where the torus's face ends.
#[test]
fn cylinder_in_a_bore_every_operation_either_way_round() {
    let ops = [
        (BoolOp::Union, false),
        (BoolOp::Union, true),
        (BoolOp::Subtract, true),
        (BoolOp::Intersect, false),
        (BoolOp::Intersect, true),
    ];
    BoreCase::all(BoreCase::SEAMS.iter().enumerate().flat_map(|(i, &seams)| {
        ops.iter()
            .enumerate()
            .map(move |(j, &(op, tool_first))| BoreCase {
                seams,
                placed: BoreCase::PLACED[(i + j) % 4],
                arcs: 3,
                op,
                tool_first,
                ..BoreCase::default()
            })
    }));
}

/// The same for bends from short (15°, a Document's: the two curves end on the bend's far
/// end, not on each other) to all but half a turn, each with every pair of seams, the
/// placements, the tool's arcs, the operation and the solids' order taken in turn.
#[test]
fn cylinder_in_a_bore_runs_back_into_a_bend_of_any_angle() {
    let bends = [15.0, 30.0, 45.0, 60.0, 120.0, 150.0, 179.0];
    BoreCase::all(bends.iter().enumerate().flat_map(|(i, &bend)| {
        BoreCase::SEAMS
            .iter()
            .enumerate()
            .map(move |(j, &seams)| BoreCase {
                bend,
                seams,
                placed: BoreCase::PLACED[(i + j) % 4],
                arcs: [1, 3][(i + j / 4) % 2],
                op: [BoolOp::Subtract, BoolOp::Union][(i + j) % 2],
                tool_first: (i + j / 2) % 2 == 1,
                ..BoreCase::default()
            })
    }));
}

/// The same with the tool a little more or less far into the bend, and the bend's radius a
/// little more or less (the last digits, and other sizes): what rounding does to the roots of
/// the seam's line on the torus, and to the points marched towards the circle, differs with each.
#[test]
fn cylinder_in_a_bore_runs_more_or_less_into_the_bend() {
    let seams = [(0.0, 0.0), (180.0, 0.0), (0.0, 180.0), (90.0, 251.0)];
    let depths = [2.0, 3.3, 4.0999, 4.1000001, 4.13, 9.0, 17.0];
    let radii = [25.0, 45.0, 59.9999, 60.0000001, 60.37, 200.0];
    let cases = depths
        .iter()
        .map(|&depth| BoreCase {
            depth,
            ..BoreCase::default()
        })
        .chain(radii.iter().map(|&radius| BoreCase {
            radius,
            ..BoreCase::default()
        }));
    BoreCase::all(cases.enumerate().flat_map(|(i, case)| {
        seams.iter().enumerate().map(move |(j, &seams)| BoreCase {
            seams,
            placed: BoreCase::PLACED[(i + j) % 4],
            op: [BoolOp::Subtract, BoolOp::Union][(i + j / 2) % 2],
            tool_first: i % 2 == 1,
            ..case
        })
    }));
}

/// The same with the tool a millimetre or less into the bend and its seam (and the pipe's, or
/// not) down a side of the pipe, where the curves leave the circle. The corner the tool's seam
/// and its end make is then within the tolerance of the bend's torus, though the torus crosses
/// the tool's end a few thousandths of a millimetre from it: between the seam and the curve
/// the tool's side is a sliver nowhere a tolerance off the torus, and it is cut, joined or
/// shared with the rest of that side.
#[test]
fn cylinder_in_a_bore_runs_a_little_into_the_bend_by_its_seam() {
    let seams = [(0.0, 0.0), (90.0, 180.0), (180.0, 0.0)];
    let depths = [0.3, 0.5, 1.0];
    BoreCase::all(depths.iter().enumerate().flat_map(|(i, &depth)| {
        BoreCase::PLACED
            .iter()
            .enumerate()
            .map(move |(j, &placed)| BoreCase {
                depth,
                placed,
                seams: seams[(i + j) % 3],
                arcs: [1, 3][i % 2],
                op: [BoolOp::Subtract, BoolOp::Union][(i + j) % 2],
                tool_first: j % 2 == 1,
                ..BoreCase::default()
            })
    }));
}

/// The same a quarter of a millimetre or less into the bend, at any size: the crescent is then
/// as thin as the tolerances the boolean retries at (0.1 µm; 0.2 in it is 0.25 µm at its
/// thickest, 0.1 in 0.06 µm), and a retry that leaves it in place or half cut is no result.
/// (A cut 0.1 in is not here: its volume is off by up to half the crescent's, 4e-5 mm³.)
#[test]
fn cylinder_in_a_bore_runs_a_hair_into_the_bend() {
    let depths = [0.25, 0.2, 0.1];
    BoreCase::all(depths.iter().enumerate().flat_map(|(i, &depth)| {
        let ops: &[BoolOp] = if depth < 0.2 {
            &[BoolOp::Union, BoolOp::Intersect]
        } else {
            &[BoolOp::Union, BoolOp::Subtract, BoolOp::Intersect]
        };
        BoreCase::PLACED
            .iter()
            .enumerate()
            .map(move |(j, &placed)| BoreCase {
                depth,
                placed,
                seams: BoreCase::SEAMS[(i + 3 * j) % 8],
                arcs: [1, 3][(i + j) % 2],
                op: ops[(i + j) % ops.len()],
                tool_first: j % 2 == 1,
                ..BoreCase::default()
            })
    }));
}

/// A pipe's bore and the cylinder of its radius run back into the bend: see [`BoreCase::run`].
#[derive(Clone, Copy, Debug)]
struct BoreCase {
    /// The bend's angle, degrees.
    bend: f64,
    /// The size, a turn (radians) about a slanted axis, and an offset.
    placed: (f64, f64, [f64; 3]),
    /// The angles (degrees) the pipe's and the tool's profile circles start at.
    seams: (f64, f64),
    /// The arcs the tool's profile circle is made of.
    arcs: usize,
    /// How far the tool runs back into the bend.
    depth: f64,
    /// The bend's radius, to the pipe's centre line.
    radius: f64,
    /// What is done with the tool.
    op: BoolOp,
    /// The tool is the operation's first solid, the pipe its second.
    tool_first: bool,
}

impl Default for BoreCase {
    fn default() -> Self {
        BoreCase {
            bend: 90.0,
            placed: Self::PLACED[0],
            seams: (0.0, 0.0),
            arcs: 1,
            depth: 4.1,
            radius: 60.0,
            op: BoolOp::Subtract,
            tool_first: false,
        }
    }
}

impl BoreCase {
    /// As built, turned and moved, and a tenth and ten times the size.
    const PLACED: [(f64, f64, [f64; 3]); 4] = [
        (1.0, 0.0, [0.0; 3]),
        (1.0, 0.83, [37.0, -12.5, 20.25]),
        (0.1, 1.3, [3.7, -1.25, 2.0]),
        (10.0, 0.4, [370.0, -125.0, 202.5]),
    ];
    /// The seams on the curves' ends (the pipe's sides, 0 and 180), a quarter turn off, and
    /// anywhere.
    const SEAMS: [(f64, f64); 8] = [
        (0.0, 0.0),
        (0.0, 180.0),
        (180.0, 0.0),
        (90.0, 0.0),
        (0.0, 270.0),
        (90.0, 251.0),
        (137.0, 0.0),
        (251.0, 137.0),
    ];

    /// Each of `cases` passes ([`Self::run`]).
    fn all(cases: impl Iterator<Item = BoreCase>) {
        let (mut n, mut failed) = (0, Vec::new());
        for case in cases {
            n += 1;
            if let Err(e) = case.run() {
                failed.push(format!("{case:?}: {e}"));
            }
        }
        assert!(
            failed.is_empty(),
            "{} of {n} failed:\n{}",
            failed.len(),
            failed.join("\n")
        );
    }

    /// A bend of a pipe (outer radius 23.5, bore 19.5) with a straight leg of 60 from where it
    /// ends, and the bore's cylinder from `depth` into the bend to the leg's end: a valid solid,
    /// the crescent between the bore's torus and the cylinder gone from the pipe (cut), from
    /// the cylinder (the pipe cut from it), closed (joined), or left alone (what they share).
    fn run(&self) -> std::result::Result<(), String> {
        use nalgebra::{Point2, Point3, Rotation3, Unit, Vector3};
        let (s, turn, off) = self.placed;
        let (bore, leg_length) = (19.5, 60.0);
        let rot =
            Rotation3::from_axis_angle(&Unit::new_normalize(Vector3::new(1.0, 2.0, -0.7)), turn);
        let at = |p: Point3<f64>| Point3::from(rot * (p.coords * s) + Vector3::from(off) * s);
        let dir = |v: Vector3<f64>| rot * v;
        // A disc or a ring at `y` along the leg, its circles of `arcs` arcs from the angle `seam`.
        let ring = |outer: f64, inner: Option<f64>, y: f64, seam: f64, arcs: usize| {
            let spin = Rotation3::from_axis_angle(&Vector3::y_axis(), seam.to_radians());
            let plane = Plane {
                origin: at(Point3::new(0.0, y, 0.0)),
                x_dir: Unit::new_normalize(dir(spin * Vector3::x())),
                normal: Unit::new_normalize(dir(Vector3::y())),
            };
            let circle = |r: f64| Loop {
                curves: if arcs <= 1 {
                    vec![Curve2::Circle {
                        center: Point2::origin(),
                        radius: r * s,
                        source: None,
                    }]
                } else {
                    let sweep = std::f64::consts::TAU / arcs as f64;
                    (0..arcs)
                        .map(|i| Curve2::Arc {
                            center: Point2::origin(),
                            radius: r * s,
                            start_angle: sweep * i as f64,
                            sweep,
                            source: None,
                        })
                        .collect()
                },
            };
            Profile::new(
                plane,
                vec![Region {
                    outer: circle(outer),
                    holes: inner.map(|r| vec![circle(r)]).unwrap_or_default(),
                    source: None,
                }],
            )
        };
        let mut k = NativeKernel::new();
        let pipe = ring(23.5, Some(bore), 0.0, self.seams.0, 1);
        let bend = k
            .revolve(
                &pipe,
                Axis {
                    origin: at(Point3::new(0.0, 0.0, self.radius)),
                    dir: Unit::new_normalize(dir(Vector3::x())),
                },
                self.bend.to_radians(),
            )
            .map_err(|e| format!("bend: {e}"))?
            .bodies[0];
        let leg = k
            .extrude(&pipe, Extent::Blind(-leg_length * s))
            .map_err(|e| format!("leg: {e}"))?
            .bodies[0];
        let body = k
            .boolean(BoolOp::Union, bend, &[leg])
            .map_err(|e| format!("pipe: {e}"))?
            .bodies[0];
        let v0 = k.mass_properties(body).unwrap().volume;
        let tool_profile = ring(bore, None, self.depth, self.seams.1, self.arcs);
        let tool = k
            .extrude(&tool_profile, Extent::Blind(-(leg_length + self.depth) * s))
            .map_err(|e| format!("tool: {e}"))?
            .bodies[0];
        let (first, second) = if self.tool_first {
            (tool, body)
        } else {
            (body, tool)
        };
        let out = k
            .boolean(self.op, first, &[second])
            .map_err(|e| e.to_string())?
            .bodies[0];
        let errors = k.get(out).unwrap().check();
        if !errors.is_empty() {
            return Err(format!("invalid: {errors:?}"));
        }
        // The crescent between the bore's torus and the cylinder: at y along the leg and the
        // angle a round the bore from its side, on the bend's outer half, they are
        // y² sin a / (2 (radius + bore sin a)) apart.
        let steps = 2000;
        let round: f64 = (0..steps)
            .map(|i| {
                let sin = (std::f64::consts::PI * (i as f64 + 0.5) / steps as f64).sin();
                sin / (self.radius + bore * sin) * std::f64::consts::PI / steps as f64
            })
            .sum();
        let crescent = bore * self.depth.powi(3) / 6.0 * round;
        let v = k.mass_properties(out).unwrap().volume / (s * s * s);
        let v0 = v0 / (s * s * s);
        let filled = std::f64::consts::PI * bore * bore * (leg_length + self.depth);
        let expected = match (self.op, self.tool_first) {
            (BoolOp::Union, _) => v0 + filled - crescent,
            (BoolOp::Subtract, false) => v0 - crescent,
            (BoolOp::Subtract, true) => filled - crescent,
            (BoolOp::Intersect, _) => crescent,
        };
        if (v - expected).abs() > 0.02 * crescent {
            return Err(format!(
                "volume {v}, expected {expected} (the crescent {crescent})"
            ));
        }
        Ok(())
    }
}

/// A distance-and-angle chamfer along the two rims of a lofted wall that a notch cuts through
/// (the model's top and bottom edges, each running from one notch wall to the other). The
/// wall's surface stops at its range and leans against the edges' section planes, so a march
/// from a rim's end into the section plane leaves that range; and a crease where two of its
/// spans meet (the wall's normal turns by two degrees) lets the rolling ball's contact jump
/// from one side to the other, with no ball in between to check the strip against.
#[test]
fn chamfer_two_rims_of_a_lofted_wall_cut_by_a_notch() {
    // Also turned off the axes, moved off the origin and at a tenth and ten times the size.
    let cases: [([f64; 3], f64, f64, [f64; 3]); 5] = [
        ([0.0, 0.0, 1.0], 0.0, 1.0, [0.0, 0.0, 0.0]),
        ([1.0, 2.0, 3.0], 0.7, 1.0, [13.0, -41.0, 77.0]),
        ([-2.0, 1.0, 0.5], 2.4, 1.0, [-300.0, 5.0, 120.0]),
        ([1.0, 2.0, 3.0], 0.7, 0.1, [1.3, -4.1, 7.7]),
        ([-2.0, 1.0, 0.5], 2.4, 10.0, [130.0, -410.0, 770.0]),
    ];
    for (axis, angle, scale, shift) in cases {
        let mut k = NativeKernel::new();
        let b = k.insert(
            bodyio::read(include_bytes!("data/docs/chamfer_lofted_notch_edges.body")).unwrap(),
        );
        let b = moved(&mut k, b, axis, angle, scale, shift);
        let v0 = k.mass_properties(b).unwrap().volume;
        let mut opts = ChamferOpts::new(ChamferSpec::DistanceAngle {
            distance: 9.51266632387126 * scale,
            angle: std::f64::consts::FRAC_PI_4,
        });
        opts.first_on = vec![FaceId(2), FaceId(2)];
        let r = k
            .chamfer_with(b, &[EdgeId(9), EdgeId(7)], &opts)
            .unwrap_or_else(|e| panic!("{axis:?} {angle} x{scale}: {e}"));
        let out = r.bodies[0];
        assert!(k.get(out).unwrap().check().is_empty(), "{axis:?} x{scale}");
        // Each rim's 9.51 mm chamfer takes its length times a section of about 45 mm² less
        // where the rim bends: 6475 mm³ off the top rim (180 mm) and 9475 off the bottom's
        // (230 mm), the two adding up as they are made one at a time.
        let removed = (v0 - k.mass_properties(out).unwrap().volume) / scale.powi(3);
        assert!((15900.0..16000.0).contains(&removed), "x{scale}: {removed}");
    }
}

/// A loft of a cubic arch bulging to -y over (-`nx`, 0) to (`nx`, 0), closed by a stem 40 mm
/// long and `2 * nx` wide (so the arch's wall ends on the stem's two side walls), from z 0 to
/// z 100 with its top section scaled by `top`. The arch is one B-spline wall whose two halves
/// meet at a crease where its tangent turns by `kink` radians. Its two rims (the wall's edges
/// with the flat ends) are chamfered by `d` along the wall at 45 degrees, the body also turned
/// off the axes, moved off the origin and at a tenth and ten times the size; the chamfer is
/// valid and takes the same volume at every size.
fn chamfer_lofted_wall_rims(kink: f64, (w, dep, nx): (f64, f64, f64), top: f64, d: f64) {
    let cases: [([f64; 3], f64, f64, [f64; 3]); 3] = [
        ([0.0, 0.0, 1.0], 0.0, 1.0, [0.0, 0.0, 0.0]),
        ([1.0, 2.0, 3.0], 0.7, 0.1, [1.3, -4.1, 7.7]),
        ([-2.0, 1.0, 0.5], 2.4, 10.0, [130.0, -410.0, 770.0]),
    ];
    let mut removed_at_unit = None;
    for (axis, angle, scale, shift) in cases {
        let mut k = NativeKernel::new();
        let section = |z: f64, s: f64| {
            let p = |(x, y): (f64, f64)| nalgebra::Point2::new(x * s, y * s);
            let mid = |a: (f64, f64), b: (f64, f64)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            // The arch split in two at its middle (de Casteljau), the tangent poles there
            // turned apart by `kink`.
            let (p0, p1, p2, p3) = ((-nx, 0.0), (-w, -dep), (w, -dep), (nx, 0.0));
            let (a, b, c) = (mid(p0, p1), mid(p1, p2), mid(p2, p3));
            let (ab, bc) = (mid(a, b), mid(b, c));
            let m = mid(ab, bc);
            let turn = |q: (f64, f64), t: f64| {
                let (x, y) = (q.0 - m.0, q.1 - m.1);
                (
                    m.0 + x * t.cos() - y * t.sin(),
                    m.1 + x * t.sin() + y * t.cos(),
                )
            };
            let line = |a, b| Curve2::Line {
                a: p(a),
                b: p(b),
                source: None,
            };
            let curves = vec![
                Curve2::Spline {
                    degree: 3,
                    knots: vec![0., 0., 0., 0., 1., 1., 1., 2., 2., 2., 2.],
                    poles: [p0, a, turn(ab, kink / 2.0), m, turn(bc, -kink / 2.0), c, p3]
                        .map(p)
                        .to_vec(),
                    weights: vec![],
                    source: None,
                },
                line((nx, 0.0), (nx, 40.0)),
                line((nx, 40.0), (-nx, 40.0)),
                line((-nx, 40.0), (-nx, 0.0)),
            ];
            Profile::new(
                Plane {
                    origin: nalgebra::Point3::new(0.0, 0.0, z),
                    ..Plane::top()
                },
                vec![Region {
                    outer: Loop { curves },
                    holes: vec![],
                    source: None,
                }],
            )
        };
        let b = k
            .loft_with(&LoftSpec {
                body: BodyKind::Solid,
                sections: vec![
                    LoftSection::Profile(section(0.0, 1.0)),
                    LoftSection::Profile(section(100.0, top)),
                ],
                start: LoftEnd::default(),
                end: LoftEnd::default(),
                source: 0,
            })
            .unwrap()
            .bodies[0];
        let b = moved(&mut k, b, axis, angle, scale, shift);
        let wall = k
            .faces(b)
            .unwrap()
            .into_iter()
            .find(|f| f.plane.is_none())
            .unwrap()
            .id;
        let rims: Vec<EdgeId> = k
            .edges(b)
            .unwrap()
            .into_iter()
            .filter(|e| e.curve == CurveKind::Other && e.faces.contains(&Some(wall)))
            .map(|e| e.id)
            .collect();
        assert_eq!(rims.len(), 2, "x{scale}");
        let v0 = k.mass_properties(b).unwrap().volume;
        let mut opts = ChamferOpts::new(ChamferSpec::DistanceAngle {
            distance: d * scale,
            angle: std::f64::consts::FRAC_PI_4,
        });
        opts.first_on = vec![wall, wall];
        let out = k
            .chamfer_with(b, &rims, &opts)
            .unwrap_or_else(|e| panic!("{axis:?} {angle} x{scale}: {e}"))
            .bodies[0];
        assert!(k.get(out).unwrap().check().is_empty(), "{axis:?} x{scale}");
        let removed = (v0 - k.mass_properties(out).unwrap().volume) / scale.powi(3);
        let first = *removed_at_unit.get_or_insert(removed);
        assert!(
            (removed - first).abs() < 1e-2 * first,
            "x{scale}: {removed} against {first}"
        );
    }
}

/// A 9 mm chamfer along the two rims of a lofted wall that ends on the two side walls of a stem.
/// The wall's surface stops at its range and leans against the rims' section planes, so a march
/// from a rim's end into the section plane leaves that range; the contacts collapsed (the
/// boolean left an open shell).
#[test]
fn chamfer_two_rims_of_a_lofted_wall_ending_on_a_stem() {
    chamfer_lofted_wall_rims(0.0, (110.0, 70.0, 40.0), 0.8, 9.0);
}

/// A half mm chamfer along the two rims of a lofted wall whose surface has a crease (its
/// tangent turns by four degrees where two of its spans meet). The rolling ball's contact jumps
/// over the crease from one side to the other, with no ball in between to check the strip
/// against between two stations a hair apart (the result was empty).
#[test]
fn chamfer_two_rims_of_a_lofted_wall_over_a_crease() {
    chamfer_lofted_wall_rims(0.0698, (150.0, 100.0, 20.0), 0.5, 0.5);
}

/// `b` turned about `axis` by `angle`, scaled by `scale` and moved by `shift`, so a case also
/// runs off the axes, off the origin and at another size.
pub(crate) fn moved(
    k: &mut NativeKernel,
    b: BodyId,
    axis: [f64; 3],
    angle: f64,
    scale: f64,
    shift: [f64; 3],
) -> BodyId {
    let turn = nalgebra::Rotation3::from_axis_angle(
        &nalgebra::Unit::new_normalize(nalgebra::Vector3::from(axis)),
        angle,
    );
    k.transform_affine(b, turn.matrix() * scale, nalgebra::Vector3::from(shift))
        .unwrap()
        .bodies[0]
}

/// A 11.87 mm round along the foot of a lofted wall that ends on two slanted, curved side
/// faces, the body running on behind them past the wall's ends. The round ends on the side
/// faces: the tool, which runs on past the edge's ends over the wall's continuation, is cut
/// flush with them (their surfaces continued under the wall), so it takes nothing off the
/// body behind them. (Run on through the body, it cut two notches through the flange and the
/// outer face there, 7636 mm³ in all.) Also turned off the axes, moved off the origin and at a
/// tenth and ten times the size.
#[test]
fn fillet_foot_of_a_lofted_wall_ending_on_slanted_sides() {
    let cases: [([f64; 3], f64, f64, [f64; 3]); 5] = [
        ([0.0, 0.0, 1.0], 0.0, 1.0, [0.0, 0.0, 0.0]),
        ([1.0, 2.0, 3.0], 0.7, 1.0, [13.0, -41.0, 77.0]),
        ([-2.0, 1.0, 0.5], 2.4, 1.0, [-300.0, 5.0, 120.0]),
        ([1.0, 2.0, 3.0], 0.7, 0.1, [1.3, -4.1, 7.7]),
        ([-2.0, 1.0, 0.5], 2.4, 10.0, [130.0, -410.0, 770.0]),
    ];
    let r = 11.874143639115477;
    for (axis, angle, scale, shift) in cases {
        let mut k = NativeKernel::new();
        let b = k.insert(
            bodyio::read(include_bytes!(
                "data/docs/fillet_wall_past_the_sides_bbox.body"
            ))
            .unwrap(),
        );
        let b = moved(&mut k, b, axis, angle, scale, shift);
        let v0 = k.mass_properties(b).unwrap().volume;
        let faces0 = k.faces(b).unwrap();
        let box0 = k.bounding_box(b).unwrap();
        // The edge's length, its two faces and the angle between their normals at its middle.
        let (len, sides, phi) = {
            let body = k.get(b).unwrap();
            let e = &body.edges[0];
            let m = e.point(e.mid_t());
            let sides = body.edge_faces()[0].to_vec();
            let n: Vec<_> = sides
                .iter()
                .map(|&f| {
                    let f = &body.faces[f];
                    let (u, v) = f.surf.project(&m, None);
                    f.surf.normal(u, v) * if f.sense { 1.0 } else { -1.0 }
                })
                .collect();
            (
                (e.point(e.t[1]) - e.point(e.t[0])).norm(),
                sides,
                n[0].angle(&n[1]),
            )
        };
        let out = k
            .fillet(b, &[EdgeId(0)], r * scale)
            .unwrap_or_else(|e| panic!("{axis:?} {angle} x{scale}: {e}"))
            .bodies[0];
        assert!(k.get(out).unwrap().check().is_empty(), "{axis:?} x{scale}");
        let removed = (v0 - k.mass_properties(out).unwrap().volume) / scale.powi(3);
        // Between flat faces at that angle the round's section is r²(tan(φ/2) − φ/2), 107 mm²
        // (the faces are 57° apart), 4290 mm³ along the edge's 40 mm. The wall bends away from
        // the ball above its foot and the sides lean in over the round, which takes a tenth off:
        // 3846 mm³ summed over a 0.2 mm grid of the points under the wall, in front of the
        // sides and outside the ball.
        let wedge = r * r * ((phi / 2.0).tan() - phi / 2.0) * len / scale;
        assert!(
            (0.88 * wedge..0.91 * wedge).contains(&removed) && (removed - 3847.0).abs() < 4.0,
            "x{scale}: {removed} of {wedge}"
        );
        // Nothing but the edge's two faces changes: every other face is still there, with
        // its area and its place, and the body is no smaller.
        let faces = k.faces(out).unwrap();
        for f in faces0
            .iter()
            .filter(|f| !sides.contains(&(f.id.0 as usize)))
        {
            assert!(
                faces.iter().any(|g| (g.area - f.area).abs() < 1e-6 * f.area
                    && (g.center - f.center).norm() < 1e-6 * scale),
                "x{scale}: face {} changed",
                f.id.0
            );
        }
        let box1 = k.bounding_box(out).unwrap();
        assert!(
            (box1.min - box0.min).norm() + (box1.max - box0.max).norm() < 1e-6 * scale,
            "x{scale}: {box1:?}"
        );
    }
}

/// Blends of straight edges that end on side faces the body runs on behind: the floor and the
/// wall of a slot in a block, a step's, a pocket's rim (flat side faces), and the top of a web
/// between two bosses (curved ones). Each takes its section along the edge and no more: r²(1 −
/// π/4) for a round, a third of the corner's triangle for a conic of ρ = ½, which the blend tool
/// makes. The tool runs on past the edge's ends, and was cut flush with flat end faces only: the
/// conic past the web's ends took a notch 2r + 1 deep out of each boss (6.60 mm³ for 3.46 at
/// r = 1, 96.9 for 30.9 at r = 3). Also turned off the axes, moved and at a tenth of the size.
#[test]
fn blends_ending_on_side_faces_take_their_section_only() {
    use nalgebra::{Point3, Vector3};
    let block = |k: &mut NativeKernel, min: [f64; 3], max: [f64; 3]| {
        k.primitive(&Primitive::Box {
            min: min.into(),
            max: max.into(),
        })
        .unwrap()
        .bodies[0]
    };
    let less = |k: &mut NativeKernel, min: [f64; 3], max: [f64; 3]| {
        let (slab, cut) = (block(k, [0.0; 3], [100.0, 40.0, 20.0]), block(k, min, max));
        k.boolean(BoolOp::Subtract, slab, &[cut]).unwrap().bodies[0]
    };
    let slot = |k: &mut NativeKernel| less(k, [30.0, 30.0, 5.0], [70.0, 50.0, 30.0]);
    let step = |k: &mut NativeKernel| less(k, [30.0, 20.0, 10.0], [110.0, 50.0, 30.0]);
    let pocket = |k: &mut NativeKernel| less(k, [30.0, 10.0, 10.0], [70.0, 30.0, 30.0]);
    let web = |k: &mut NativeKernel| {
        let plate = block(k, [-30.0, -30.0, -5.0], [90.0, 30.0, 0.0]);
        let mut boss = |x: f64| {
            k.primitive(&Primitive::Cylinder {
                base: Point3::new(x, 0.0, 0.0),
                axis: Vector3::z_axis(),
                radius: 20.0,
                height: 30.0,
            })
            .unwrap()
            .bodies[0]
        };
        let (b1, b2) = (boss(0.0), boss(60.0));
        let web = block(k, [0.0, -4.0, 0.0], [60.0, 4.0, 15.0]);
        k.boolean(BoolOp::Union, plate, &[b1, b2, web])
            .unwrap()
            .bodies[0]
    };
    // The web's edge between the bosses, y from its middle: the section spans 4 − r to 4.
    let between = |y: f64| 60.0 - 2.0 * (400.0 - y * y).sqrt();
    type Build<'a> = &'a dyn Fn(&mut NativeKernel) -> BodyId;
    // (what, the body, a point of the edge, the edge's least and greatest length over a
    // section of size r)
    type Length<'a> = &'a dyn Fn(f64) -> (f64, f64);
    let cases: [(&str, Build, [f64; 3], Length); 6] = [
        ("slot floor", &slot, [50.0, 40.0, 5.0], &|_| (40.0, 40.0)),
        ("slot wall", &slot, [50.0, 30.0, 20.0], &|_| (40.0, 40.0)),
        ("step floor", &step, [60.0, 40.0, 10.0], &|_| (70.0, 70.0)),
        ("step wall", &step, [60.0, 20.0, 20.0], &|_| (70.0, 70.0)),
        ("pocket rim", &pocket, [50.0, 10.0, 20.0], &|_| (40.0, 40.0)),
        ("web", &web, [30.0, 4.0, 15.0], &|r| {
            (between(4.0 - r), between(4.0))
        }),
    ];
    let poses: [([f64; 3], f64, f64, [f64; 3]); 2] = [
        ([0.0, 0.0, 1.0], 0.0, 1.0, [0.0, 0.0, 0.0]),
        ([1.0, 2.0, 3.0], 0.7, 0.1, [1.3, -4.1, 7.7]),
    ];
    for (what, build, at, length) in cases {
        for (axis, angle, scale, shift) in poses {
            for (conic, r) in [(false, 1.0), (false, 3.0), (true, 1.0), (true, 3.0)] {
                let what = format!("{what}, r {r}, conic {conic}, x{scale}");
                let mut k = NativeKernel::new();
                let b = build(&mut k);
                let b = moved(&mut k, b, axis, angle, scale, shift);
                let turn = nalgebra::Rotation3::from_axis_angle(
                    &nalgebra::Unit::new_normalize(Vector3::from(axis)),
                    angle,
                );
                let at = Point3::from(turn * Vector3::from(at) * scale + Vector3::from(shift));
                let edge = k.edge_at(b, at).unwrap();
                let v0 = k.mass_properties(b).unwrap().volume;
                let spec = FilletSpec {
                    profile: if conic {
                        FilletProfile::Conic { rho: 0.5 }
                    } else {
                        FilletProfile::Circular
                    },
                    ..FilletSpec::radius(r * scale)
                };
                let out = k
                    .fillet_with(b, &[edge], &spec)
                    .unwrap_or_else(|e| panic!("{what}: {e}"))
                    .bodies[0];
                assert!(k.get(out).unwrap().check().is_empty(), "{what}");
                let removed = (v0 - k.mass_properties(out).unwrap().volume) / scale.powi(3);
                let section = r
                    * r
                    * if conic {
                        1.0 / 6.0
                    } else {
                        1.0 - std::f64::consts::FRAC_PI_4
                    };
                let (least, most) = length(r);
                assert!(
                    (section * least * 0.999..section * most * 1.001).contains(&removed),
                    "{what}: {removed} for {} to {}",
                    section * least,
                    section * most
                );
            }
        }
    }
}

/// Two bosses (radii 30 and 15, 48.58 high) on a plate, joined by a web 14.1 high whose side
/// walls run tangent to both cylinders, the web's top filleted (3.5) where it meets each boss,
/// shelled inward 3 mm with the bottom open. The shelled web's cavity opens straight into the
/// bosses' bores: the offset fillet torus (tube 6.5) runs on to meet each bore tangentially.
/// The moved wall and the torus touch at a saddle point (the wall is tangent to the bore, and
/// the torus' inner circle touches it): their intersection is a loop through that point whose
/// two ends leave it the same way, and the edge took the long way round the loop to its other
/// end; and the corner where the wall, the torus and the moved web top meet is found from
/// near-tangent faces (their gradients almost parallel), where a step divided by a singular
/// value of 1e-11 could land on the wall's other crossing of the circle and turn the edge
/// round. The cavity's walls then
/// didn't close and the cavity was built slab by slab, leaving a partition of the bosses'
/// outer cylinders between the cavities. Also turned about a skewed axis and moved, with the
/// cylinders' seams elsewhere, at a tenth and ten times the size, sharp and rounded.
#[test]
fn shell_web_between_bosses_opens_into_their_bores() {
    use nalgebra::{Point2, Point3, Vector3};
    // Turned about a skew axis and moved, at a tenth of the size, and turned about Z (the
    // cylinders' seams elsewhere) at ten times.
    let cases: [([f64; 3], f64, f64, [f64; 3]); 4] = [
        ([0.0, 0.0, 1.0], 0.0, 1.0, [0.0, 0.0, 0.0]),
        ([-2.0, 1.0, 0.5], 2.4, 1.0, [-300.0, 5.0, 120.0]),
        ([1.0, 2.0, 3.0], 0.7, 0.1, [1.3, -4.1, 7.7]),
        (
            [0.0, 0.0, 1.0],
            137f64.to_radians(),
            10.0,
            [130.0, -410.0, 770.0],
        ),
    ];
    for (axis, angle, scale, shift) in cases {
        for sharp in [true, false] {
            let what = format!("{axis:?} {angle} x{scale} sharp {sharp}");
            let mut k = NativeKernel::new();
            let cylinder = |k: &mut NativeKernel, y: f64, radius: f64| {
                k.primitive(&Primitive::Cylinder {
                    base: Point3::new(0.0, y, 0.0),
                    axis: Vector3::z_axis(),
                    radius,
                    height: 48.58,
                })
                .unwrap()
                .bodies[0]
            };
            let boss = cylinder(&mut k, 0.0, 30.0);
            let small = cylinder(&mut k, 80.0, 15.0);
            // The web's sides, tangent to both bosses.
            let phi = (15.0f64 / 80.0).asin();
            let (c, s) = (phi.cos(), phi.sin());
            let p = |x: f64, y: f64| Point2::new(x, y);
            let pts = [
                p(30.0 * c, 30.0 * s),
                p(15.0 * c, 80.0 + 15.0 * s),
                p(-15.0 * c, 80.0 + 15.0 * s),
                p(-30.0 * c, 30.0 * s),
            ];
            let curves = (0..4)
                .map(|i| Curve2::Line {
                    a: pts[i],
                    b: pts[(i + 1) % 4],
                    source: None,
                })
                .collect();
            let xy = Plane {
                origin: Point3::origin(),
                x_dir: Vector3::x_axis(),
                normal: Vector3::z_axis(),
            };
            let profile = Profile::new(
                xy,
                vec![Region {
                    outer: Loop { curves },
                    holes: vec![],
                    source: None,
                }],
            );
            let web = k.extrude(&profile, Extent::Blind(14.1)).unwrap().bodies[0];
            let b = k
                .boolean(BoolOp::Union, boss, &[web, small])
                .unwrap()
                .bodies[0];
            // The concave edges where the web's top meets the bosses.
            let rims: Vec<EdgeId> = k
                .edges(b)
                .unwrap()
                .iter()
                .filter(|e| (e.mid.z - 14.1).abs() < 1e-6 && matches!(e.curve, CurveKind::Circle))
                .map(|e| e.id)
                .collect();
            assert_eq!(rims.len(), 3, "{what}");
            let b = k.fillet(b, &rims, 3.5).unwrap().bodies[0];
            let bottom = k
                .faces(b)
                .unwrap()
                .iter()
                .find(|f| f.kind == SurfaceKind::Plane && f.center.z.abs() < 1e-9)
                .map(|f| f.id)
                .unwrap();
            let b = moved(&mut k, b, axis, angle, scale, shift);
            let spec = ShellSpec {
                remove: vec![bottom],
                thickness: 3.0 * scale,
                outward: false,
                hollow: false,
                sharp,
                nothing_hollowed: NothingHollowed::Refuse,
            };
            let out = k
                .shell_with(b, &spec)
                .unwrap_or_else(|e| panic!("{what}: {e}"))
                .bodies[0];
            let body = k.get(out).unwrap();
            assert!(body.check().is_empty(), "{what}: {:?}", body.check());
            // Only the bosses' own outer walls lie on their outer cylinders: no partition
            // between the web's cavity and a boss's.
            for radius in [30.0, 15.0] {
                let on = body
                    .faces
                    .iter()
                    .filter(|f| {
                        matches!(&f.surf, Surface::Cylinder { r, .. }
                            if (r - radius * scale).abs() < 1e-6 * scale)
                    })
                    .count();
                assert_eq!(on, 1, "{what}: faces on the r {radius} cylinder");
            }
            // The 198746 mm³ body less its cavity: 52832 with the cavity open into the bores,
            // 56827 with the partitions left.
            let volume = k.mass_properties(out).unwrap().volume / scale.powi(3);
            assert!((52700.0..52960.0).contains(&volume), "{what}: {volume}");
        }
    }
}

/// A shell between balls of radii 7 and 10 (seams at `seam` round z), cut flat above z = 6 and
/// notched to z = 2 beside the plane y = 0, moved by `to` and scaled: alike either side of x = 0.
fn notched_ball_shell(k: &mut NativeKernel, seam: f64, to: &Motion, scale: f64) -> BodyId {
    use nalgebra::{Point3, Unit, Vector3};
    let mut ball = |radius: f64| {
        k.primitive(&Primitive::Sphere {
            center: Point3::origin(),
            radius,
            axis: Vector3::z_axis(),
            seam: Unit::new_normalize(Vector3::new(seam.cos(), seam.sin(), 0.0)),
        })
        .unwrap()
        .bodies[0]
    };
    let (outer, inner) = (ball(10.0), ball(7.0));
    let mut block = |min: [f64; 3], max: [f64; 3]| {
        k.primitive(&Primitive::Box {
            min: min.into(),
            max: max.into(),
        })
        .unwrap()
        .bodies[0]
    };
    let notch = block([-20.0, 0.0, 2.0], [20.0, 20.0, 20.0]);
    let top = block([-20.0, -20.0, 6.0], [20.0, 20.0, 20.0]);
    let cut = k
        .boolean(BoolOp::Subtract, outer, &[inner, notch, top])
        .unwrap()
        .bodies[0];
    let moved = k.transform_motion(cut, to).unwrap().bodies[0];
    k.scale(moved, Point3::origin(), scale).unwrap().bodies[0]
}

/// The frames [`notched_ball_shell`] is tried in: the seam's angle, the motion and the scale.
fn notched_ball_shell_frames() -> Vec<(f64, Motion, f64)> {
    use nalgebra::{Point3, Vector3};
    use std::f64::consts::PI;
    let turned = Motion::rotation(
        &Axis::new(Point3::new(1.0, 2.0, 3.0), Vector3::new(1.0, -2.0, 4.0)),
        0.7,
    );
    vec![
        (0.0, Motion::identity(), 1.0),
        (PI, Motion::identity(), 1.0),
        (0.5 * PI, Motion::identity(), 1.0),
        (0.0, turned, 1.0),
        (PI, turned, 3.0),
    ]
}

/// The volume a fillet of the edge through `at` takes off `b`, the result valid with one face
/// more.
fn fillet_takes(k: &mut NativeKernel, b: BodyId, at: nalgebra::Point3<f64>, r: f64) -> f64 {
    let edge = k.edge_at(b, at).unwrap();
    let out = k
        .fillet_with(b, &[edge], &FilletSpec::radius(r))
        .unwrap_or_else(|e| panic!("{at:?}, r {r}: {e}"))
        .bodies[0];
    let (was, is) = (k.get(b).unwrap(), k.get(out).unwrap());
    assert!(is.check().is_empty(), "{at:?}, r {r}");
    assert_eq!(is.faces.len(), was.faces.len() + 1, "{at:?}, r {r}");
    k.mass_properties(b).unwrap().volume - k.mass_properties(out).unwrap().volume
}

/// Asserts the fillets of the edges through `p` and its mirror image in x = 0 of a
/// [`notched_ball_shell`] take the same volume, in every frame and at each of `radii`.
fn assert_notched_ball_shell_twins(p: [f64; 3], radii: &[f64]) {
    use nalgebra::Point3;
    for (seam, to, scale) in notched_ball_shell_frames() {
        let mut k = NativeKernel::new();
        let b = notched_ball_shell(&mut k, seam, &to, scale);
        for r in radii {
            let [one, twin] = [1.0, -1.0].map(|side| {
                let at = to.point(&Point3::new(side * p[0], p[1], p[2])) * scale;
                fillet_takes(&mut k, b, at, r * scale)
            });
            assert!(
                one > 0.0 && (one - twin).abs() < 1e-6 * one,
                "seam {seam}, scale {scale}, r {r}: {one} and {twin}"
            );
        }
    }
}

/// Tangent propagation from a wall's edge on a ball stops where the ball's seam runs on.
#[test]
fn a_tangent_chain_stops_at_a_seam() {
    use nalgebra::Point3;
    for (seam, to, scale) in notched_ball_shell_frames() {
        let mut k = NativeKernel::new();
        let b = notched_ball_shell(&mut k, seam, &to, scale);
        for x in [84f64.sqrt(), -(84f64.sqrt())] {
            let edge = k
                .edge_at(b, to.point(&Point3::new(x, 0.0, 4.0)) * scale)
                .unwrap();
            let chain = k.tangent_chain(b, edge).unwrap();
            assert_eq!(chain, [edge], "seam {seam}, scale {scale}");
        }
    }
    let mut k = NativeKernel::new();
    let bowl =
        k.insert(bodyio::read(include_bytes!("data/docs/bowl_slot_floor_edge.body")).unwrap());
    for edge in [17, 37] {
        assert_eq!(k.tangent_chain(bowl, EdgeId(edge)).unwrap(), [EdgeId(edge)]);
    }
}

/// A fillet of a wall's edge on a ball ends on the floor where the ball's seam runs on from it.
#[test]
fn a_fillet_ending_where_a_seam_runs_on_ends_on_the_face_beyond() {
    assert_notched_ball_shell_twins([84f64.sqrt(), 0.0, 4.0], &[0.5, 1.0, 2.0]);
    assert_notched_ball_shell_twins([33f64.sqrt(), 0.0, 4.0], &[0.5, 1.0, 2.0]);
    // The bowl's slot walls on its spheres' seams (edges 17 and 37) and their twins.
    let mut k = NativeKernel::new();
    let bowl =
        k.insert(bodyio::read(include_bytes!("data/docs/bowl_slot_floor_edge.body")).unwrap());
    let mids: Vec<_> = k.edges(bowl).unwrap().iter().map(|e| e.mid).collect();
    for (one, twin) in [(17, 15), (37, 35)] {
        for r in [0.5, 2.0, 4.0, 7.0] {
            let [a, c] = [one, twin].map(|e| fillet_takes(&mut k, bowl, mids[e], r));
            assert!((a - c).abs() < 1e-4 * a, "edge {one}, r {r}: {a} and {c}");
        }
    }
}

/// A fillet's end cut on a ball that starts on the line of the ball's seam isn't split there.
#[test]
fn a_fillet_end_starting_on_a_seams_line_is_not_split_there() {
    assert_notched_ball_shell_twins([6.0, 0.0, 6.0], &[1.0, 3.0, 3.5]);
    // The bowl's tab edge at its inner sphere's seam (41) and its twin.
    let mut k = NativeKernel::new();
    let bowl =
        k.insert(bodyio::read(include_bytes!("data/docs/bowl_slot_floor_edge.body")).unwrap());
    let mids: Vec<_> = k.edges(bowl).unwrap().iter().map(|e| e.mid).collect();
    for r in [0.5, 2.0, 4.0, 5.0, 7.0] {
        let [a, c] = [41, 40].map(|e| fillet_takes(&mut k, bowl, mids[e], r));
        assert!((a - c).abs() < 1e-4 * a, "r {r}: {a} and {c}");
    }
}

/// A rod and a rod (or half of one) of its radius joined on over its end, a hair off its axis
/// and turned a hair from it: the two round faces are all but one cylinder, which only a
/// retry at a coarser tolerance makes of them, and its edges round the ends then meet a
/// little off their vertices.
#[test]
fn rod_joined_on_a_hair_off_the_axis_of_another() {
    use nalgebra::{Point2, Point3, Unit, Vector3};
    let radius = 23.5;
    let disc = |y: f64, tilt: f64, shift: f64, half: bool| {
        let plane = Plane {
            origin: Point3::new(shift, y, 0.0),
            x_dir: Vector3::x_axis(),
            normal: Unit::new_normalize(Vector3::new(0.0, 1.0, tilt)),
        };
        let curves = if half {
            vec![
                Curve2::Arc {
                    center: Point2::origin(),
                    radius,
                    start_angle: 0.0,
                    sweep: std::f64::consts::PI,
                    source: None,
                },
                Curve2::Line {
                    a: Point2::new(-radius, 0.0),
                    b: Point2::new(radius, 0.0),
                    source: None,
                },
            ]
        } else {
            vec![Curve2::Circle {
                center: Point2::origin(),
                radius,
                source: None,
            }]
        };
        Profile::new(
            plane,
            vec![Region {
                outer: Loop { curves },
                holes: vec![],
                source: None,
            }],
        )
    };
    let area = std::f64::consts::PI * radius * radius;
    for (tilt, shift, half) in [
        (3.9e-7, 3.8e-5, false),
        (3.9e-7, 3.8e-5, true),
        (3.9e-7, -3.8e-5, true),
        (4e-6, 0.0, false),
    ] {
        let what = format!("turned {tilt}, {shift} off, half {half}");
        let mut k = NativeKernel::new();
        let rod = k
            .extrude(&disc(0.0, 0.0, 0.0, false), Extent::Blind(60.0))
            .unwrap()
            .bodies[0];
        let more = k
            .extrude(&disc(52.0, tilt, shift, half), Extent::Blind(20.0))
            .unwrap()
            .bodies[0];
        let out = k
            .boolean(BoolOp::Union, rod, &[more])
            .unwrap_or_else(|e| panic!("{what}: {e}"))
            .bodies[0];
        assert!(k.get(out).unwrap().check().is_empty(), "{what}");
        let volume = k.mass_properties(out).unwrap().volume;
        let expected = area * if half { 66.0 } else { 72.0 };
        assert!((volume - expected).abs() < 0.1, "{what}: {volume}");
    }
}

/// A disc r 20, 5 thick, with a boss r 5, 5 tall on it, `gap` inside the disc's rim at the
/// angle `at` round it and turned by `spin` about its own axis (a z cylinder's seam is a
/// quarter turn round), then moved by `to` and scaled: the body and an edge of the boss's foot.
fn boss_by_a_disc_s_rim(
    k: &mut NativeKernel,
    (gap, at, spin): (f64, f64, f64),
    to: &Motion,
    scale: f64,
) -> (BodyId, EdgeId) {
    use nalgebra::{Point3, Vector3};
    let d = 15.0 - gap;
    let c = Point3::new(d * at.cos(), d * at.sin(), 5.0);
    let mut solid = |p: Primitive| k.primitive(&p).unwrap().bodies[0];
    let disc = solid(Primitive::cylinder(
        Point3::origin(),
        Vector3::z(),
        20.0,
        5.0,
    ));
    let boss = solid(Primitive::cylinder(c, Vector3::z(), 5.0, 5.0));
    let about = Motion::rotation(&Axis::new(c, Vector3::z()), spin);
    let boss = k.transform_motion(boss, &about).unwrap().bodies[0];
    let body = k.boolean(BoolOp::Union, disc, &[boss]).unwrap().bodies[0];
    let moved = k.transform_motion(body, to).unwrap().bodies[0];
    let b = k.scale(moved, Point3::origin(), scale).unwrap().bodies[0];
    let back = to.inverse();
    let foot = k
        .edges(b)
        .unwrap()
        .iter()
        .find(|e| {
            let p = back.point(&(e.mid / scale));
            (p.z - 5.0).abs() < 1e-6 && ((p - c).norm() - 5.0).abs() < 1e-6
        })
        .expect("no foot edge")
        .id;
    (b, foot)
}

/// Issue 596: a round at the foot of a boss whose circle touches the rim of the disc it stands
/// on from inside (the sketch's circles tangent), or lies a little inside it. Where the round
/// is wider than the disc beside the boss it ends on the disc's side run up past the rim, in a
/// point at the line where boss and side touch. It hung out past the side all the way round:
/// the foot has a vertex where it touches the rim, each of its edges' rails leaving the disc's
/// top before the vertex and coming back after it, in the next edge. The touching point on the
/// disc's seam, the boss's, both and neither; as built, and turned, moved and scaled.
#[test]
fn a_round_at_a_boss_s_foot_ends_at_the_rim_the_boss_touches() {
    use nalgebra::{Point3, Vector3};
    use std::f64::consts::{FRAC_PI_2, PI, TAU};
    let turned = Motion::rotation(
        &Axis::new(Point3::new(1.0, 2.0, 3.0), Vector3::new(1.0, -2.0, 4.0)),
        0.7,
    );
    let seams = [
        (FRAC_PI_2, 0.0),
        (FRAC_PI_2, 1.0),
        (0.0, -FRAC_PI_2),
        (1.1, 0.3),
    ];
    for (to, scale) in [(Motion::identity(), 1.0), (turned, 0.25)] {
        for gap in [0.0, 1e-7, 0.5] {
            for (at, spin) in seams {
                for r in [1.0, 2.0] {
                    let what = format!("scale {scale}, gap {gap}, at {at}, spin {spin}, r {r}");
                    let mut k = NativeKernel::new();
                    let (b, foot) = boss_by_a_disc_s_rim(&mut k, (gap, at, spin), &to, scale);
                    let v0 = k.mass_properties(b).unwrap().volume;
                    let out = k
                        .fillet_with(b, &[foot], &FilletSpec::radius(r * scale))
                        .unwrap_or_else(|e| panic!("{what}: {e}"))
                        .bodies[0];
                    let issues = k.get(out).unwrap().check_with(topo::CheckLevel::Full);
                    assert!(issues.is_empty(), "{what}: {issues:?}");
                    // Nothing outside the disc's cylinder and the boss's, or their heights.
                    let d = 15.0 - gap;
                    let c = Point3::new(d * at.cos(), d * at.sin(), 5.0);
                    let back = to.inverse();
                    let mesh = k.tessellate(out, Tessellation::default()).unwrap();
                    for p in &mesh.positions {
                        let p = back.point(&(p / scale));
                        let past = (p.coords.xy().norm() - 20.0).min((p - c).xy().norm() - 5.0);
                        assert!(
                            past < 1e-5 && (-1e-5..10.0 + 1e-5).contains(&p.z),
                            "{what}: {p:?} is {past} outside"
                        );
                    }
                    // The round's height over each ring about the boss's axis, x from the
                    // boss, on the part of the ring over the disc: less than the whole ring's
                    // (Pappus) by what would hang past the rim.
                    let over_disc = |x: f64| {
                        let rho = 5.0 + x;
                        let cos = (400.0 - d * d - rho * rho) / (2.0 * d * rho);
                        let part = 1.0 - cos.clamp(-1.0, 1.0).acos() / PI;
                        (r - (r * r - (r - x) * (r - x)).sqrt()) * rho * TAU * part
                    };
                    let want = integral(&over_disc, 0.0, r, 20_000);
                    let gain = (k.mass_properties(out).unwrap().volume - v0) / scale.powi(3);
                    assert!(
                        (gain - want).abs() < 1e-4 * want,
                        "{what}: {gain} for {want}"
                    );
                }
            }
        }
    }
}

/// A rod cut aslant, the cut's rim rounded: the round is a rolling ball's surface between
/// ellipses, not a fitted strip, and survives a body file, STEP (as its B-spline), a turn and
/// meshing.
#[test]
fn a_slant_cut_rods_rim_rounds_in_closed_form() {
    use nalgebra::{Point3, Unit, Vector3};
    let mut k = NativeKernel::new();
    let rod = k
        .primitive(&Primitive::cylinder(
            Point3::origin(),
            Vector3::z(),
            5.0,
            20.0,
        ))
        .unwrap()
        .first()
        .unwrap();
    let side = Plane {
        origin: Point3::new(0.0, -10.0, 0.0),
        x_dir: Vector3::x_axis(),
        normal: Unit::new_normalize(-Vector3::y()),
    };
    let outline = Loop::from_point([-10.0, 12.0])
        .line_to([10.0, 16.0])
        .line_to([10.0, 30.0])
        .line_to([-10.0, 30.0])
        .close();
    let wedge = k
        .extrude_with(
            &Profile::of(side, vec![outline]),
            &ExtrudeSpec::blind(Vector3::y_axis(), 20.0),
        )
        .unwrap()
        .first()
        .unwrap();
    let cut = k
        .boolean(BoolOp::Subtract, rod, &[wedge])
        .unwrap()
        .first()
        .unwrap();
    let rim: Vec<EdgeId> = k
        .edges(cut)
        .unwrap()
        .iter()
        .filter(|e| e.curve == CurveKind::Ellipse)
        .map(|e| e.id)
        .collect();
    assert_eq!(rim.len(), 1);
    let round = k.fillet(cut, &rim, 1.0).unwrap().first().unwrap();
    let ellipses = |k: &NativeKernel, b| {
        let es = k.edges(b).unwrap();
        (
            es.iter().filter(|e| e.curve == CurveKind::Ellipse).count(),
            es.iter().filter(|e| e.curve == CurveKind::Other).count(),
        )
    };
    assert_eq!(ellipses(&k, round), (2, 0));
    let radii: Vec<f64> = k
        .faces(round)
        .unwrap()
        .iter()
        .filter_map(|f| f.fillet_radius)
        .collect();
    assert_eq!(radii, [1.0]);
    // The way back from it, a strip fitted to the same sections: the same round.
    let fitted = fillet::fitted_rounds(|| k.fillet(cut, &rim, 1.0))
        .unwrap()
        .first()
        .unwrap();
    assert_eq!(ellipses(&k, fitted), (0, 2));
    let (a, b) = (
        k.mass_properties(round).unwrap().volume,
        k.mass_properties(fitted).unwrap().volume,
    );
    assert!((a - b).abs() < 1e-7 * a, "{a} vs {b}");
    let volume = |k: &NativeKernel, b| k.mass_properties(b).unwrap().volume;
    let v = volume(&k, round);
    assert!(v < volume(&k, cut) && v > volume(&k, cut) - 8.0, "{v}");

    let file = cadrs_kernel::native::exchange::write_body(&k, round).unwrap();
    let read = cadrs_kernel::native::exchange::read_body(&mut k, &file).unwrap();
    assert_eq!(volume(&k, read), v);

    let step = k.export_step(&[round]).unwrap();
    let back = k.import_step(&step).unwrap();
    assert_eq!(back.len(), 1);
    let w = volume(&k, back[0]);
    assert!((w - v).abs() < 1e-8 * v, "{w} vs {v}");

    let turn = Transform::from_parts(
        nalgebra::Translation3::new(1.0, 2.0, 3.0),
        nalgebra::UnitQuaternion::from_axis_angle(
            &Unit::new_normalize(Vector3::new(1.0, 1.0, 0.5)),
            0.7,
        ),
    );
    let turned = k.transform(round, &turn).unwrap().first().unwrap();
    let w = volume(&k, turned);
    assert!((w - v).abs() < 1e-10 * v, "{w} vs {v}");
    assert_eq!(ellipses(&k, turned), (2, 0));

    let mesh = k.tessellate(round, Tessellation::default()).unwrap();
    assert!(tess::check_tri_mesh(&mesh).is_watertight());
}

/// The blend tool round the foot of a pie-shaped boss on a plate: its rail on the boss's round
/// face stays on that face within the merge distance (away from the arc's ends, where the tool
/// runs on straight), where uneven steps along the arc took it 4·10⁻⁵ off.
#[test]
fn chain_tool_rail_stays_on_a_round_face() {
    use nalgebra::{Point2, Point3};
    let line = |a, b| Curve2::Line { a, b, source: None };
    let region = |curves| Region {
        outer: Loop { curves },
        holes: vec![],
        source: None,
    };
    let p = Point2::new;
    for (radius, r, sweep) in [
        (23.5, 4.0, 90.0_f64),
        (23.5, 4.0, 60.0),
        (23.5, 4.0, 180.0),
        (10.0, 2.0, 90.0),
    ] {
        let what = format!("radius {radius}, fillet {r}, {sweep}°");
        let sweep = sweep.to_radians();
        let mut k = NativeKernel::new();
        let plate = k
            .extrude(
                &Profile::new(
                    Plane::top(),
                    vec![region(vec![
                        line(p(-50., -50.), p(50., -50.)),
                        line(p(50., -50.), p(50., 50.)),
                        line(p(50., 50.), p(-50., 50.)),
                        line(p(-50., 50.), p(-50., -50.)),
                    ])],
                ),
                Extent::Blind(10.0),
            )
            .unwrap()
            .bodies[0];
        let boss = k
            .extrude(
                &Profile::new(
                    Plane::top(),
                    vec![region(vec![
                        line(p(0., 0.), p(radius, 0.)),
                        Curve2::Arc {
                            center: p(0., 0.),
                            radius,
                            start_angle: 0.0,
                            sweep,
                            source: None,
                        },
                        line(p(radius * sweep.cos(), radius * sweep.sin()), p(0., 0.)),
                    ])],
                ),
                Extent::Blind(30.0),
            )
            .unwrap()
            .bodies[0];
        let out = k.boolean(BoolOp::Union, plate, &[boss]).unwrap().bodies[0];
        let body = (**k.get(out).unwrap()).clone();
        // The arc where the boss's round face meets the plate's top (z = 10).
        let ef = body.edge_faces();
        let (foot, round) = (0..body.edges.len())
            .find_map(|e| {
                let round = ef[e]
                    .iter()
                    .copied()
                    .find(|&f| matches!(body.faces[f].surf, surface::Surface::Cylinder { .. }))?;
                let ed = &body.edges[e];
                ed.t.iter()
                    .all(|&t| (ed.point(t).z - 10.0).abs() < 1e-9)
                    .then_some((e, round))
            })
            .unwrap();
        let tool = blend::chain_tool(
            &body,
            out,
            &[(foot, true)],
            &|_| blend::SectionKind::Circle { r },
            false,
            (0.0, 1.0),
            (true, true),
        )
        .unwrap();
        let along = |q: &Point3<f64>| {
            let a = q.y.atan2(q.x).rem_euclid(std::f64::consts::TAU);
            a > 0.25 && a < sweep - 0.25
        };
        // Each of the tool's edges' greatest distance from the round face along the arc: the
        // rail's is the least.
        let off = tool
            .body
            .edges
            .iter()
            .filter(|e| !e.degenerate)
            .filter_map(|e| {
                (0..=2000)
                    .map(|i| e.point(e.t[0] + (e.t[1] - e.t[0]) * i as f64 / 2000.0))
                    .filter(along)
                    .map(|q| body.faces[round].surf.distance(&q))
                    .reduce(f64::max)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(off < tol::POINT, "{what}: the rail is {off:e} off the face");
    }
}

/// A spherical sector's rim chamfered by a distance down the cone and an angle past the one the
/// cone and the ball meet at (a right angle): the chamfer's line misses the ball's tangent at
/// the rim and ends on the ball itself (brep-bench's `chamfer/sector-rim-distance-angle`, its
/// probes on and past square).
#[test]
fn chamfer_a_sectors_rim_at_an_angle_past_its_faces() {
    use std::f64::consts::PI;
    let (radius, alpha, distance) = (5.0f64, 60f64.to_radians(), 2.0f64);
    for angle in [90f64, 90.00009, 93.0] {
        let theta = angle.to_radians();
        let mut k = NativeKernel::new();
        let origin = nalgebra::Point3::origin();
        let ball = k
            .primitive(&Primitive::ball(origin, radius))
            .unwrap()
            .bodies[0];
        let height = 1.6 * radius;
        let cone = k
            .primitive(&Primitive::cone(
                origin,
                nalgebra::Vector3::z(),
                0.0,
                height * alpha.tan(),
                height,
            ))
            .unwrap()
            .bodies[0];
        let sector = k.boolean(BoolOp::Intersect, ball, &[cone]).unwrap().bodies[0];
        let faces = k.faces(sector).unwrap();
        let balls: Vec<FaceId> = faces
            .iter()
            .filter(|f| f.kind == SurfaceKind::Sphere)
            .map(|f| f.id)
            .collect();
        let rim: Vec<EdgeId> = k
            .edges(sector)
            .unwrap()
            .iter()
            .filter(|e| {
                e.faces
                    .iter()
                    .flatten()
                    .filter(|f| balls.contains(f))
                    .count()
                    == 1
            })
            .map(|e| e.id)
            .collect();
        let mut opts = ChamferOpts::new(ChamferSpec::DistanceAngle {
            distance,
            angle: theta,
        });
        opts.first_on = faces
            .iter()
            .filter(|f| f.kind != SurfaceKind::Sphere)
            .map(|f| f.id)
            .collect();
        let out = k
            .chamfer_with(sector, &rim, &opts)
            .unwrap_or_else(|e| panic!("{angle}: {e}"))
            .bodies[0];
        assert!(k.get(out).unwrap().check().is_empty(), "{angle}");
        // The cone up to P, the chamfer's frustum from P to Q on the ball, the ball's cap above.
        let b = radius - distance;
        let (rho0, z0) = (b * alpha.sin(), b * alpha.cos());
        let gamma = theta - (b * theta.sin() / radius).asin();
        let s = radius * gamma.sin() / theta.sin();
        let beta = alpha - gamma;
        let rho1 = radius * beta.sin();
        let h = 2.0 * radius * (beta / 2.0).sin().powi(2);
        let volume = PI * rho0 * rho0 * z0 / 3.0
            + PI * s * (alpha - theta).cos() * (rho0 * rho0 + rho0 * rho1 + rho1 * rho1) / 3.0
            + PI * h * h * (3.0 * radius - h) / 3.0;
        let area = PI * rho0 * b + PI * (rho0 + rho1) * s + 2.0 * PI * radius * h;
        let m = k.mass_properties(out).unwrap();
        assert!(
            (m.volume - volume).abs() < 1e-9 * volume,
            "{angle}: {} vs {volume}",
            m.volume
        );
        assert!(
            (m.surface_area - area).abs() < 1e-9 * area,
            "{angle}: {} vs {area}",
            m.surface_area
        );
    }
}

/// A pocket 20 by 16 at its mouth, its corners rounded 1.5 there, its walls leaning 5° in down
/// to its floor 5 below, where its corners (cones) have ρ = 1.5 − 5 tan 5°; the floor's rim
/// rounded r = 2. Wider than the corners, so the ball's centre runs back round each corner's
/// axis, d past it, and the corner's round is the lemon of a spindle torus cut off at the axis.
/// In a plane of the axis (s out from it, h up from the floor) the wall is s = ρ + h tan 5° and
/// the ball's centre (−d, r), d = r sec 5° − r tan 5° − ρ. Along the sides the fill is
/// r² (cot(θ/2) − (π − θ)/2) a unit length, θ = 95° between floor and wall; at the corners, by
/// Pappus, a quarter turn of the first moment about the axis of what lies between floor, wall,
/// arc and axis, M = ∮ s²/2 dh round it; less, at each corner, what the two sides' rounds have
/// in common past the axis, ∫₀ᵈ 2(d − w)(r − √(r² − w²)) dw.
#[test]
fn fillet_round_a_drafted_pocket_floor_wider_than_its_corners() {
    use std::f64::consts::PI;
    let (mouth, r, depth, alpha) = (1.5f64, 2.0f64, 5.0f64, 5f64.to_radians());
    let mut k = NativeKernel::new();
    let body = |s: draw::Shape| match s {
        draw::Shape::Body(b) => b,
        _ => panic!("not a body"),
    };
    let bx = body(k.box_(40.0, 30.0, 10.0).unwrap());
    let p = body(k.box_at(10.0, 7.0, 5.0, 20.0, 16.0, 6.0).unwrap());
    let uprights: Vec<EdgeId> = [[10.0, 7.0], [30.0, 7.0], [30.0, 23.0], [10.0, 23.0]]
        .iter()
        .map(|c| edge_at(&k, p, [c[0], c[1], 8.0]))
        .collect();
    let p = k.fillet(p, &uprights, mouth).unwrap().bodies[0];
    let sides = k
        .faces_where(p, &|f| (f.center.z - 8.0).abs() < 1e-9)
        .unwrap();
    assert_eq!(sides.len(), 8);
    // Drafted about the mouth's plane, the block's top.
    let rho = mouth - depth * alpha.tan();
    let z = nalgebra::Vector3::z();
    let top = nalgebra::Point3::new(0.0, 0.0, 10.0);
    let p = k
        .draft(p, &DraftSpec::new(sides, alpha, -z, top))
        .unwrap()
        .bodies[0];
    let b = k.boolean(BoolOp::Subtract, bx, &[p]).unwrap().bodies[0];
    let v0 = k.mass_properties(b).unwrap().volume;
    let on_floor = |p: &nalgebra::Point3<f64>| (p.z - 5.0).abs() < 1e-9;
    let rim = k
        .edges_where(b, &|e| {
            on_floor(&e.start) && on_floor(&e.mid) && on_floor(&e.end)
        })
        .unwrap();
    assert_eq!(rim.len(), 8);
    let out = k.fillet(b, &rim, r).unwrap().bodies[0];
    assert!(
        k.get(out).unwrap().check().is_empty(),
        "{:?}",
        k.get(out).unwrap().check()
    );
    let faces = k.faces(out).unwrap();
    let count = |kind: SurfaceKind| faces.iter().filter(|f| f.kind == kind).count();
    assert_eq!(
        (count(SurfaceKind::Cylinder), count(SurfaceKind::Torus)),
        (4, 4)
    );
    let (sin, cos, tan) = (alpha.sin(), alpha.cos(), alpha.tan());
    let d = r / cos - r * tan - rho;
    assert!(d > 0.0);
    // Up the wall from the floor to the ball's contact, then back along the arc (φ from −α to
    // where it meets the axis) and down the axis, where s is 0.
    let (sw, hw) = (r * cos - d, r - r * sin);
    let wall = hw * (rho * rho + rho * sw + sw * sw) / 6.0;
    let arc = |phi: f64| {
        let (s, c) = phi.sin_cos();
        r / 2.0 * (d * d * s - d * r * (phi + s * c) + r * r * (s - s.powi(3) / 3.0))
    };
    let moment = wall + arc(-(d / r).acos()) - arc(-alpha);
    let theta = PI / 2.0 + alpha;
    let section = r * r * (1.0 / (theta / 2.0).tan() - (PI - theta) / 2.0);
    let straight = 2.0 * ((20.0 - 2.0 * mouth) + (16.0 - 2.0 * mouth));
    // Each side's round runs on past the axis at its ends, d wide and thin, and at a corner the
    // two cross: over the square of side d there the lower of them, counted once.
    let root = (r * r - d * d).sqrt();
    let crossed = r * d * d - d * d * root - d * r * r * (d / r).asin()
        + 2.0 / 3.0 * (r.powi(3) - root.powi(3));
    let want = section * straight + 2.0 * PI * moment - 4.0 * crossed;
    let added = k.mass_properties(out).unwrap().volume - v0;
    assert!((added - want).abs() < 1e-9, "{added} vs {want}");
}

/// An elliptical pad on a wall leaning 2°, its flank drafted 3° (a closed spline surface), its
/// root filled r = 2, at x = 50 and mirrored at x = −50 (NIST CTC-02's side pads). The rail on
/// the flank is a closed cut from the flank's seam, and on one side its fitted p-curve ran the
/// turn before the face's: the local fillet gave up, and the blend tool's loft failed here and
/// on the part left its two end sections in the solid, back to back.
#[test]
fn fillet_round_a_drafted_pads_root_either_way_round() {
    use nalgebra::{Point3, Vector3};
    let lean = 2f64.to_radians();
    let made: Vec<(usize, f64, f64)> = [1.0, -1.0]
        .into_iter()
        .map(|sx| {
            let mut k = NativeKernel::new();
            let draw::Shape::Body(wall) = k.box_at(-50.0, 0.0, 0.0, 100.0, 100.0, 100.0).unwrap()
            else {
                panic!("not a body")
            };
            let (x, y) = (Vector3::x() * sx, Vector3::y());
            let side = k
                .faces_where(wall, &|f| (f.center.x - sx * 50.0).abs() < 1e-9)
                .unwrap();
            let leaning = DraftSpec::new(side, lean, Vector3::z(), Point3::origin());
            let wall = k.draft(wall, &leaning).unwrap().bodies[0];
            let face = Plane::new(Point3::new(sx * 60.0, 50.0, 50.0), y, x);
            let profile = Profile::of(face, vec![Loop::ellipse([0.0, 0.0], 24.0, 18.0)]);
            let pad = k
                .extrude_with(&profile, &ExtrudeSpec::normal_to(&profile, -16.0))
                .unwrap()
                .bodies[0];
            let flank = k
                .faces_where(pad, &|f| f.kind != SurfaceKind::Plane)
                .unwrap();
            let spec = DraftSpec::new(flank, 3f64.to_radians(), x, face.origin);
            let pad = k.draft(pad, &spec).unwrap().bodies[0];
            let b = k.boolean(BoolOp::Union, wall, &[pad]).unwrap().bodies[0];
            let before = k.mass_properties(b).unwrap();
            let on_wall = |p: &Point3<f64>| (50.0 - p.z * lean.tan() - p.x * sx).abs() < 1e-6;
            let root = k
                .edges_where(b, &|e| {
                    on_wall(&e.start) && on_wall(&e.mid) && e.curve != CurveKind::Line
                })
                .unwrap();
            assert!(!root.is_empty());
            let out = k.fillet(b, &root, 2.0).unwrap().bodies[0];
            assert!(k.get(out).unwrap().check().is_empty());
            let after = k.mass_properties(out).unwrap();
            (
                k.faces(out).unwrap().len(),
                after.volume - before.volume,
                after.surface_area - before.surface_area,
            )
        })
        .collect();
    let [
        (faces, added, area),
        (faces_mirrored, added_mirrored, area_mirrored),
    ] = made[..]
    else {
        panic!()
    };
    assert_eq!(faces, faces_mirrored);
    assert!(
        (added - added_mirrored).abs() < 1e-4,
        "{added} {added_mirrored}"
    );
    assert!(
        (area - area_mirrored).abs() < 1e-4,
        "{area} {area_mirrored}"
    );
}

/// A pocket's floor rim rounded by a law: 6 at each side's middle, falling to the corners' own
/// 4 at its ends, and 4 round each corner, an eighth of a ball (brep-bench's
/// `fillet/pocket-floor-round-eased-through-tighter-corners`).
#[test]
fn fillet_a_pocket_floor_by_a_law_eased_to_its_corners() {
    use std::f64::consts::PI;
    let (rho, mid, a) = (4.0f64, 6.0f64, 25.0f64);
    let mut k = NativeKernel::new();
    let body = |s: draw::Shape| match s {
        draw::Shape::Body(b) => b,
        _ => panic!("not a body"),
    };
    let bx = body(k.box_at(-40.0, -40.0, 0.0, 80.0, 80.0, 16.0).unwrap());
    let p = body(k.box_at(-a, -a, 6.0, 2.0 * a, 2.0 * a, 11.0).unwrap());
    let uprights: Vec<EdgeId> = [[-a, -a], [a, -a], [a, a], [-a, a]]
        .iter()
        .map(|c| edge_at(&k, p, [c[0], c[1], 11.5]))
        .collect();
    let p = k.fillet(p, &uprights, rho).unwrap().bodies[0];
    let b = k.boolean(BoolOp::Subtract, bx, &[p]).unwrap().bodies[0];
    let on_floor = |p: &nalgebra::Point3<f64>| (p.z - 6.0).abs() < 1e-9;
    let rim = k
        .edges_where(b, &|e| {
            on_floor(&e.start) && on_floor(&e.mid) && on_floor(&e.end)
        })
        .unwrap();
    assert_eq!(rim.len(), 8);
    let edges = k.edges(b).unwrap();
    let laws: Vec<FilletLaw> = rim
        .iter()
        .map(|&edge| {
            let straight = edges
                .iter()
                .any(|e| e.id == edge && e.curve == CurveKind::Line);
            let radii = if straight {
                vec![(0.0, rho), (0.5, mid), (1.0, rho)]
            } else {
                vec![(0.0, rho), (1.0, rho)]
            };
            FilletLaw {
                edge,
                radii,
                by_length: false,
            }
        })
        .collect();
    let out = k.fillet_variable(b, &laws, true).unwrap().bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let m = k.mass_properties(out).unwrap();
    let want = 82296.0 - 3608.0 * PI / 3.0;
    assert!(
        (m.volume - want).abs() < 1e-9 * want,
        "{} vs {want}",
        m.volume
    );
    let area = 17920.0 + 64.0 * PI + 840.0 * 1.571438280885978;
    assert!(
        (m.surface_area - area).abs() < 1e-9 * area,
        "{} vs {area}",
        m.surface_area
    );
}

/// A boat's rail (brep-bench's `integration/benchy`), the upper rims of both its sides rounded
/// 0.2 in one fillet: 19 edges over planes, cylinders and a loft, with strips under 0.6 long
/// between rolls. 40 faces: a roll just before a vertex hands the next edge's strip its start
/// (52, 13 of them slivers down to 0.0009 mm², when each roll was a piece of its own).
#[test]
fn fillet_a_rails_upper_rims_on_both_sides() {
    let mut k = NativeKernel::new();
    let b =
        k.insert(bodyio::read(include_bytes!("data/fillet_rail_rims_both_sides.body")).unwrap());
    let rims: Vec<EdgeId> = [
        1, 5, 7, 8, 9, 15, 16, 17, 18, 25, 28, 30, 35, 37, 38, 39, 40, 41, 42,
    ]
    .map(EdgeId)
    .to_vec();
    let r = k.fillet(b, &rims, 0.2).unwrap().bodies[0];
    assert!(k.get(r).unwrap().check_with(CheckLevel::Full).is_empty());
    let m = k.mass_properties(r).unwrap();
    assert_eq!(k.faces(r).unwrap().len(), 40);
    assert!((m.volume - 2727.58602589).abs() < 1e-6, "{}", m.volume);
    assert!(
        (m.surface_area - 3468.107718092).abs() < 1e-6,
        "{}",
        m.surface_area
    );
}

/// A valley between two mirrored slopes, each a plane running smoothly into a cylinder along a
/// line askew to the valley: the ball of a fillet along it crosses from plane to cylinder on
/// both sides in the same place (brep-bench's `integration/benchy`, its stem inside).
#[test]
fn fillet_a_valley_whose_sides_both_change_face_in_one_place() {
    use nalgebra::{Point3, Unit, Vector3};
    let mut k = NativeKernel::new();
    let (sn, cs) = 20f64.to_radians().sin_cos();
    let mut slope = |side: f64| {
        let up = Vector3::new(0.0, side * sn, cs);
        let along = Vector3::new(0.75f64.sqrt(), side * 0.5 * cs, -0.5 * sn);
        let across = up.cross(&along) * side;
        let outline = Loop::from_point([-12.0, 0.0])
            .line_to([0.0, 0.0])
            .arc_about([0.0, -10.0], -std::f64::consts::FRAC_PI_2)
            .line_to([10.0, -20.0])
            .line_to([-12.0, -20.0])
            .close();
        let plane = Plane {
            origin: Point3::origin() - along * (20.0 * side),
            x_dir: Unit::new_normalize(across),
            normal: Unit::new_normalize(along * side),
        };
        k.extrude(&Profile::of(plane, vec![outline]), Extent::Blind(40.0))
            .unwrap()
            .bodies[0]
    };
    let (a, b) = (slope(1.0), slope(-1.0));
    let both = k.boolean(BoolOp::Union, a, &[b]).unwrap().bodies[0];
    let mut base = Plane::top();
    base.origin.z = -10.0;
    let block = k
        .extrude(
            &Profile::of(base, vec![Loop::rectangle(-6.0, -8.0, 8.0, 8.0)]),
            Extent::Blind(20.0),
        )
        .unwrap()
        .bodies[0];
    let body = k.boolean(BoolOp::Intersect, both, &[block]).unwrap().bodies[0];
    let valley: Vec<EdgeId> = k
        .edges(body)
        .unwrap()
        .into_iter()
        .filter(|e| [e.start, e.mid, e.end].iter().all(|p| p.y.abs() < 1e-9) && e.mid.z > -9.0)
        .map(|e| e.id)
        .collect();
    assert_eq!(valley.len(), 2);
    let before = k.mass_properties(body).unwrap().volume;
    let r = k.fillet(body, &valley, 1.0).unwrap().bodies[0];
    assert!(k.get(r).unwrap().check_with(CheckLevel::Full).is_empty());
    let filled = k.mass_properties(r).unwrap().volume - before;
    assert!((filled - 0.3523288244946343).abs() < 1e-6, "{filled}");
}

/// brep-bench's `integration/benchy`, its deck well's stem: the crease between two rounds of 1
/// that leave the foredeck there, rounded 0.6. Its ball is on the deck at the crease's foot, and
/// the search for where it rolls there found that 3e-8 of the span short of the foot on one
/// side alone.
#[test]
fn fillet_a_crease_between_rounds_that_leave_a_floor_at_its_foot() {
    let mut k = NativeKernel::new();
    let b = k.insert(
        bodyio::read(include_bytes!(
            "data/fillet_crease_of_rounds_on_a_floor.body"
        ))
        .unwrap(),
    );
    let before = k.mass_properties(b).unwrap().volume;
    let r = k.fillet(b, &[EdgeId(12)], 0.6).unwrap().bodies[0];
    assert!(k.get(r).unwrap().check_with(CheckLevel::Full).is_empty());
    let m = k.mass_properties(r).unwrap();
    let filled = m.volume - before;
    assert!((filled - 0.03410340381881305).abs() < 1e-6, "{filled}");
    assert!(
        (m.surface_area - 34.67703314264114).abs() < 1e-6,
        "{}",
        m.surface_area
    );
}

/// The edge whose middle is nearest `p`.
fn edge_near(k: &NativeKernel, b: BodyId, p: [f64; 3]) -> EdgeId {
    let p = nalgebra::Point3::from(p);
    k.edges(b)
        .unwrap()
        .iter()
        .min_by(|x, y| (x.mid - p).norm().total_cmp(&(y.mid - p).norm()))
        .unwrap()
        .id
}

/// A shelled ring cut through by a slot (walls 8 mm, inner corners rounded 5 and 7 mm), the
/// slot's corners rounded 20 mm. On the inner wall each round's contact on the slot's short
/// side runs past that side's end onto the 5 mm round, tangent to the wall: the end's cut
/// crosses onto it there (the wall's signed distance never changes sign on it), and at the far
/// end the rail leaves over the 7 mm round's arc, tangent to the wall's edge, not on that edge's
/// extension. No folded slivers: 48 faces, none under 5 mm².
#[test]
fn rounds_ending_past_a_wall_onto_its_rounds() {
    let mut k = NativeKernel::new();
    let b = k
        .insert(bodyio::read(include_bytes!("data/rounds_over_shell_corner_rounds.body")).unwrap());
    let edges = [89, 88, 46, 43, 41, 36, 87, 86].map(EdgeId);
    let out = k.fillet(b, &edges, 20.0).unwrap().bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    let faces = k.faces(out).unwrap();
    assert_eq!(faces.len(), 48);
    assert!(
        faces.iter().all(|f| f.area > 5.0),
        "{:?}",
        faces.iter().map(|f| f.area).fold(f64::MAX, f64::min)
    );
}

/// The same part's slot rims rounded 1 mm by tangent propagation from one edge each: inside,
/// each rim runs closed round the slot's end, over the 20 mm rounds' ends and the 5 and 7 mm
/// rounds; outside, round both slots. About the chains' length (986 mm) times (1 − π/4) mm².
#[test]
fn rims_rounded_over_the_rounds_ends() {
    let mut k = NativeKernel::new();
    let b = k
        .insert(bodyio::read(include_bytes!("data/rounds_over_shell_corner_rounds.body")).unwrap());
    let edges = [89, 88, 46, 43, 41, 36, 87, 86].map(EdgeId);
    let r20 = k.fillet(b, &edges, 20.0).unwrap().bodies[0];
    let v0 = k.mass_properties(r20).unwrap().volume;
    let inner =
        [[29.2673, 74.9767, 7.3151], [-29.2673, 74.9767, 7.3151]].map(|p| edge_near(&k, r20, p));
    let outer =
        [[-7.6763, 34.8165, 20.6491], [7.0, 16.4550, 23.0565]].map(|p| edge_near(&k, r20, p));
    for (picks, lo, hi) in [
        (&inner[..], 64.5, 66.0),
        (&[inner, outer].concat()[..], 211.5, 213.5),
    ] {
        let out = k.fillet(r20, picks, 1.0).unwrap().bodies[0];
        assert!(k.get(out).unwrap().check().is_empty());
        let removed = v0 - k.mass_properties(out).unwrap().volume;
        assert!((lo..hi).contains(&removed), "{removed}");
    }
    // One face per rim stretch across each junction, as Onshape's 104 (the ball rolling onto the
    // next edge's faces before their vertex made a sliver there), and the rims mitred at their
    // 4.5° turn round the slot end's crease (a three-sided corner there was a sliver too).
    let out = k.fillet(r20, &[inner, outer].concat(), 1.0).unwrap().bodies[0];
    let faces = k.faces(out).unwrap();
    let slivers = faces.iter().filter(|f| f.area < 0.3).count();
    assert!(
        faces.len() <= 104 && slivers == 0,
        "{} faces, {slivers} slivers",
        faces.len()
    );
}

/// The same rail after its upper rims are rounded and its port side is cut to its support, the
/// lower rims of both sides rounded 0.2 in one fillet (20 edges). A strip between two
/// neighbours whose balls both roll onto its faces before their vertices is handed both rolls.
/// (Handed one, it was taken for a rolled piece at its other end and left out, where a hash
/// map's order had it so: "the fillet's ball is lost along the edge", and the boat not built.)
#[test]
fn fillet_a_rails_lower_rims_on_both_sides() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/fillet_rail_lower_rims.body")).unwrap());
    let rims: Vec<EdgeId> = [
        3, 6, 7, 8, 9, 20, 21, 22, 25, 28, 30, 55, 56, 57, 59, 60, 61, 62, 64, 65,
    ]
    .map(EdgeId)
    .to_vec();
    let v0 = k.mass_properties(b).unwrap().volume;
    let r = k.fillet(b, &rims, 0.2).unwrap().bodies[0];
    assert!(k.get(r).unwrap().check_with(CheckLevel::Full).is_empty());
    assert_eq!(k.faces(r).unwrap().len(), k.faces(b).unwrap().len() + 20);
    // The rims' 162.24 mm times 0.2² (1 − π/4), less 1.2% round their bends.
    let removed = v0 - k.mass_properties(r).unwrap().volume;
    assert!((1.37..1.385).contains(&removed), "{removed}");
}

/// A rounded block's top cut aslant and its rim rounded: each strip's ball rolls onto the next
/// side's face before the junction it climbs to, and the piece past the roll goes to that
/// side's strip: one face a stretch (8 new ones), none a sliver. (An edge's own strip that ends
/// at a roll was handed to the next edge's rolled piece, whose spine is the wrong one for it.)
#[test]
fn a_rim_cut_aslant_is_one_face_a_stretch() {
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let draw::Shape::Body(block) = k.box_(40.0, 30.0, 20.0).unwrap() else {
        panic!("not a body")
    };
    let uprights: Vec<EdgeId> = k
        .edges(block)
        .unwrap()
        .iter()
        .filter(|e| (e.end.z - e.start.z).abs() > 1.0)
        .map(|e| e.id)
        .collect();
    let rounded = k.fillet(block, &uprights, 8.0).unwrap().bodies[0];
    let draw::Shape::Body(above) = k.box_at(-50.0, -50.0, 12.0, 150.0, 150.0, 50.0).unwrap() else {
        panic!("not a body")
    };
    let lean = Motion::rotation(
        &Axis::new(Point3::new(20.0, 15.0, 12.0), Vector3::new(1.0, -1.0, 0.0)),
        0.2,
    );
    let above = k.transform_motion(above, &lean).unwrap().bodies[0];
    let cut = k
        .boolean(BoolOp::Subtract, rounded, &[above])
        .unwrap()
        .bodies[0];
    let top = k
        .faces(cut)
        .unwrap()
        .into_iter()
        .max_by(|a, z| a.center.z.total_cmp(&z.center.z))
        .unwrap()
        .id;
    let rim: Vec<EdgeId> = k
        .edges(cut)
        .unwrap()
        .iter()
        .filter(|e| e.faces.contains(&Some(top)))
        .map(|e| e.id)
        .collect();
    assert_eq!(rim.len(), 8);
    let before = k.faces(cut).unwrap().len();
    let v0 = k.mass_properties(cut).unwrap().volume;
    let r = k.fillet(cut, &rim, 1.0).unwrap();
    let out = r.bodies[0];
    assert!(k.get(out).unwrap().check().is_empty());
    assert_eq!(k.faces(out).unwrap().len(), before + 8);
    for e in &rim {
        let own = |o: &Origin| matches!(o, Origin::FromEdge { edge, .. } if edge == e);
        assert!(
            r.history.generated.iter().any(|(_, o)| own(o)),
            "no face from {e:?}"
        );
    }
    // About the rim's length (127 mm) times the section between faces 78° to 102° apart
    // (0.34 to 0.13 mm²).
    let removed = v0 - k.mass_properties(out).unwrap().volume;
    assert!((28.0..28.7).contains(&removed), "{removed}");
}

/// A plate's end face (face 21) whose rim runs round a sphere, a 2.8 mm arc on a cylinder and a
/// longer one on another: the rounds of the sphere's rim and the longer arc's chain meet on the
/// end face across the short arc, welded there, at one vertex where their shared rail leaves
/// it; with the short arc picked too, its strip meets theirs at corners, unwelded.
#[test]
fn rim_rounds_either_side_of_a_short_arc() {
    let mut k = NativeKernel::new();
    let b = k.insert(bodyio::read(include_bytes!("data/rim_round_a_short_arc.body")).unwrap());
    let all = [61, 56, 38, 2, 65, 63, 62, 55].map(EdgeId);
    for (picks, r) in [
        (&[EdgeId(2), EdgeId(62)][..], 1.0),
        (&[EdgeId(2), EdgeId(62)], 2.0),
        (&all, 1.25),
        (&all, 3.0),
    ] {
        let out = k
            .fillet(b, picks, r)
            .unwrap_or_else(|e| panic!("{picks:?} r {r}: {e}"))
            .bodies[0];
        let issues = k.get(out).unwrap().check_with(topo::CheckLevel::Full);
        assert!(issues.is_empty(), "{picks:?} r {r}: {issues:?}");
        let small = k
            .faces(out)
            .unwrap()
            .iter()
            .filter(|f| f.area < 0.3)
            .count();
        assert_eq!(small, 0, "{picks:?} r {r}");
    }
}

/// A rod through a ball off its axis, joined to it and cut from it, one rim rounded: the round
/// is the tube about the way the ball's centre goes, on the rod's and the ball's surfaces each
/// moved by the radius, and its every point lies the radius from that curve. (The sections'
/// arcs, drawn square to the rim and not to the centre's way, lay up to 0.016 mm inside it.)
#[test]
fn the_round_of_a_rod_off_a_ball_s_axis_is_the_rolling_ball_s() {
    use nalgebra::{Point3, Vector3};
    let (ball, rod, aside, r) = (10.0, 3.0, 4.0, 1.0);
    for (op, centres) in [(BoolOp::Union, ball + r), (BoolOp::Subtract, ball - r)] {
        let mut k = NativeKernel::new();
        let a = k
            .primitive(&Primitive::Sphere {
                center: Point3::origin(),
                radius: ball,
                axis: Vector3::z_axis(),
                seam: Vector3::x_axis(),
            })
            .unwrap()
            .bodies[0];
        let b = k
            .primitive(&Primitive::Cylinder {
                base: Point3::new(aside, 0.0, -14.0),
                axis: Vector3::z_axis(),
                radius: rod,
                height: 28.0,
            })
            .unwrap()
            .bodies[0];
        let c = k.boolean(op, a, &[b]).unwrap().bodies[0];
        let on_both = |p: &Point3<f64>| {
            let round = (p.x - aside).hypot(p.y);
            (round - rod).abs() < 1e-5 && (p.coords.norm() - ball).abs() < 1e-5
        };
        let rim: Vec<EdgeId> = k
            .edges(c)
            .unwrap()
            .iter()
            .filter(|e| e.mid.z > 0.0 && on_both(&e.mid) && on_both(&e.start))
            .map(|e| e.id)
            .collect();
        let out = k.fillet(c, &rim, r).unwrap().bodies[0];
        let out = k.get(out).unwrap();
        assert!(out.check_with(topo::CheckLevel::Full).is_empty(), "{op:?}");
        // The centre's way by the angle round the rod, and how far from it a point is.
        let way = |a: f64| {
            let (x, y) = (aside + (rod + r) * a.cos(), (rod + r) * a.sin());
            Point3::new(x, y, (centres * centres - x * x - y * y).sqrt())
        };
        let from_way = |p: &Point3<f64>| {
            let mut a = p.y.atan2(p.x - aside);
            let mut h = 0.1;
            while h > 1e-12 {
                let off = |a: f64| (way(a) - p).norm();
                match [a + h, a - h].into_iter().find(|&b| off(b) < off(a)) {
                    Some(b) => a = b,
                    None => h *= 0.5,
                }
            }
            (way(a) - p).norm()
        };
        let mut rounds = 0;
        for f in &out.faces {
            let surface::Surface::Nurbs(n) = &f.surf else {
                continue;
            };
            rounds += 1;
            let ((u0, u1), (v0, v1)) = n.range();
            for i in 0..=300 {
                for j in 0..=8 {
                    let (x, y) = (i as f64 / 300.0, j as f64 / 8.0);
                    let p = n.point(u0 + (u1 - u0) * y, v0 + (v1 - v0) * x);
                    let off = (from_way(&p) - r).abs();
                    assert!(off < 1e-5, "{op:?}: {p:?} is {off:e} off the round");
                }
            }
        }
        assert!(rounds > 0, "{op:?}");
    }
}
