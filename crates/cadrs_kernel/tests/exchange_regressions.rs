//! STEP and IGES reader fixes, each on a minimal fixture.

use cadrs_kernel::native::{NativeKernel, step};
use cadrs_kernel::*;
use nalgebra::Point2;

fn block(k: &mut NativeKernel) -> BodyId {
    let c = [
        Point2::new(0.0, 0.0),
        Point2::new(100.0, 0.0),
        Point2::new(100.0, 60.0),
        Point2::new(0.0, 60.0),
    ];
    let curves = (0..4)
        .map(|i| Curve2::Line {
            a: c[i],
            b: c[(i + 1) % 4],
            source: None,
        })
        .collect();
    let profile = Profile::new(
        Plane::top(),
        vec![Region {
            outer: Loop { curves },
            holes: vec![],
            source: None,
        }],
    );
    k.extrude(&profile, Extent::Blind(40.0)).unwrap().bodies[0]
}

/// A STEP file whose vertex lies off its edges' ends (by 5e-3 on a 100 mm block, far past the
/// file's stated 1e-6): the vertex's tolerance grows to the gap (ShapeFix's same-parameter), so
/// the block reads clean.
#[test]
fn step_vertex_off_its_edges_reads_clean() {
    let mut k = NativeKernel::new();
    let b = block(&mut k);
    let body = k.get(b).unwrap().as_ref().clone();
    let text = String::from_utf8(step::write("block", &[(&body, "block")], &[])).unwrap();
    // The first vertex's point, moved 5e-3 along z.
    let vp = text
        .lines()
        .find(|l| l.contains("=VERTEX_POINT('',#"))
        .unwrap();
    let pid: String = vp
        .split("#")
        .nth(2)
        .unwrap()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let head = format!("#{pid}=CARTESIAN_POINT('',(");
    let line = text
        .lines()
        .find(|l| l.starts_with(&head))
        .unwrap()
        .to_string();
    let nums: Vec<f64> = line[head.len()..line.find("))").unwrap()]
        .split(',')
        .map(|x| x.trim().parse().unwrap())
        .collect();
    let moved = format!("{head}{},{},{}));", nums[0], nums[1], nums[2] + 5e-3);
    let text = text.replace(&line, &moved);
    let m = step::read(text.as_bytes()).unwrap();
    let errs = m.parts[0].body.check();
    assert!(errs.is_empty(), "{errs:?}");
}

/// A STEP sphere whose one face says it points in (`ADVANCED_FACE` same_sense .F., as
/// PRO7071.stp's spheres and cylinders): its loops alone (a seam) can't tell which side the
/// material is, so the solid would enclose a negative volume; it is turned round instead.
#[test]
fn step_solid_facing_in_is_turned_round() {
    let mut k = NativeKernel::new();
    let half = Loop {
        curves: vec![
            Curve2::Arc {
                center: Point2::origin(),
                radius: 10.0,
                start_angle: -std::f64::consts::FRAC_PI_2,
                sweep: std::f64::consts::PI,
                source: None,
            },
            Curve2::Line {
                a: Point2::new(0.0, 10.0),
                b: Point2::new(0.0, -10.0),
                source: None,
            },
        ],
    };
    let front = Plane {
        origin: nalgebra::Point3::origin(),
        x_dir: nalgebra::Vector3::x_axis(),
        normal: -nalgebra::Vector3::y_axis(),
    };
    let axis = Axis {
        origin: nalgebra::Point3::origin(),
        dir: nalgebra::Vector3::z_axis(),
    };
    let s = k
        .revolve_with(
            &Profile::new(
                front,
                vec![Region {
                    outer: half,
                    holes: vec![],
                    source: None,
                }],
            ),
            &RevolveSpec::solid(axis, None),
        )
        .unwrap()
        .bodies[0];
    let body = k.get(s).unwrap().as_ref().clone();
    let text = String::from_utf8(step::write("ball", &[(&body, "ball")], &[])).unwrap();
    let flipped = text
        .lines()
        .map(|l| {
            if l.contains("=ADVANCED_FACE(") {
                l.replace(",.T.);", ",.F.);")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(flipped, text);
    let m = step::read(flipped.as_bytes()).unwrap();
    let v = cadrs_kernel::native::mass::body_mass(&m.parts[0].body).volume;
    let want = 4.0 / 3.0 * std::f64::consts::PI * 1000.0;
    assert!((v - want).abs() < 1e-6 * want, "{v}");
}

/// A block with two crossing holes, the splines the holes meet along each made to run on past
/// its edge's end (as a kernel leaves an edge on part of a longer curve): the STEP file holds
/// each edge's part only, its ends the edge's vertices, and reads back as the same solid.
#[test]
fn step_edge_along_part_of_a_spline_is_written_as_that_part() {
    use cadrs_kernel::native::curve::Curve;
    let mut k = NativeKernel::new();
    let b = block(&mut k);
    let hole = |k: &mut NativeKernel, plane: Plane, at: [f64; 2], r: f64, len: f64| {
        let profile = Profile::new(
            plane,
            vec![Region {
                outer: Loop {
                    curves: vec![Curve2::Circle {
                        center: Point2::new(at[0], at[1]),
                        radius: r,
                        source: None,
                    }],
                },
                holes: vec![],
                source: None,
            }],
        );
        k.extrude(&profile, Extent::Blind(len)).unwrap().bodies[0]
    };
    let down = hole(&mut k, Plane::top(), [50.0, 30.0], 12.0, 40.0);
    let side = Plane {
        origin: nalgebra::Point3::origin(),
        x_dir: nalgebra::Vector3::y_axis(),
        normal: nalgebra::Vector3::x_axis(),
    };
    let along = hole(&mut k, side, [30.0, 22.0], 9.0, 100.0);
    let holed = k
        .boolean(BoolOp::Subtract, b, &[down, along])
        .unwrap()
        .bodies[0];
    let mut body = k.get(holed).unwrap().as_ref().clone();
    // How many edges run along only a part of a spline.
    let part = |body: &cadrs_kernel::native::topo::Body| {
        body.edges
            .iter()
            .filter(|e| match &e.curve {
                Curve::Nurbs(n) => {
                    let (a, z) = n.range();
                    !e.degenerate && (e.t[0] - a > 1e-6 * (z - a) || z - e.t[1] > 1e-6 * (z - a))
                }
                _ => false,
            })
            .count()
    };
    for e in &mut body.edges {
        if let Curve::Nurbs(n) = &e.curve
            && !e.degenerate
        {
            e.curve = Curve::Nurbs(std::sync::Arc::new(n.joined(&n.reversed())));
        }
    }
    assert!(
        part(&body) >= 4,
        "the holes meet along {} splines",
        part(&body)
    );
    let text = step::write("holed", &[(&body, "holed")], &[]);
    let m = step::read(&text).unwrap();
    let back = &m.parts[0].body;
    assert_eq!(part(back), 0);
    let errs = back.check();
    assert!(errs.is_empty(), "{errs:?}");
    let want = k.mass_properties(holed).unwrap();
    let got = {
        let id = k.insert(back.clone());
        k.mass_properties(id).unwrap()
    };
    assert!(
        (got.volume - want.volume).abs() < 1e-9 * want.volume,
        "{} of {}",
        got.volume,
        want.volume
    );
    assert!((got.surface_area - want.surface_area).abs() < 1e-9 * want.surface_area);
}

/// A cylinder's wall written as the offset of a narrower cylinder (as CATIA and NX write
/// thickened walls) reads as the wall.
#[test]
fn step_reads_an_offset_surface() {
    use cadrs_kernel::native::NativeKernel;
    let mut k = NativeKernel::new();
    let rod = k
        .primitive(&Primitive::cylinder(
            nalgebra::Point3::origin(),
            nalgebra::Vector3::z(),
            5.0,
            12.0,
        ))
        .unwrap()
        .first()
        .unwrap();
    let want = k.mass_properties(rod).unwrap().volume;
    let file = String::from_utf8(k.export_step(&[rod]).unwrap()).unwrap();
    let at = file.find("CYLINDRICAL_SURFACE(").unwrap();
    let start = file[..at].rfind('#').unwrap();
    let end = at + file[at..].find(';').unwrap();
    let record = &file[at..end];
    let axis = record.split(',').nth(1).unwrap();
    let id = &file[start..at].trim_end_matches('=');
    let narrow = format!("#999001=CYLINDRICAL_SURFACE('',{axis},4.);\n");
    let offset = format!("{id}=OFFSET_SURFACE('',#999001,1.,.F.)");
    let edited = format!("{}{narrow}{offset}{}", &file[..start], &file[end..]);
    assert!(
        edited.contains("OFFSET_SURFACE") && edited.matches("CYLINDRICAL_SURFACE").count() == 1
    );
    let read = k.import_step(edited.as_bytes()).unwrap();
    assert_eq!(read.len(), 1);
    assert!(k.get(read[0]).unwrap().check().is_empty());
    let got = k.mass_properties(read[0]).unwrap().volume;
    assert!((got - want).abs() < 1e-9 * want, "{got} vs {want}");
}

/// `body`'s shells without their solids, as a file writes a part's skin as a bare shell.
fn bare_shells(k: &NativeKernel, body: BodyId) -> cadrs_kernel::native::Body {
    let mut b = k.get(body).unwrap().as_ref().clone();
    b.solids.clear();
    b.shells.iter_mut().for_each(|s| s.closed = false);
    b
}

/// An imported shape whose closed shell is in no solid (a 100 × 60 × 40 block's skin, written as
/// a bare shell): [`Kernel::split_imported`] makes it a solid, facing out whichever way the file
/// had its faces.
#[test]
fn imported_closed_loose_shell_becomes_a_solid() {
    let mut k = NativeKernel::new();
    let b = block(&mut k);
    let skin = bare_shells(&k, b);
    let mut inside_out = skin.clone();
    inside_out
        .faces
        .iter_mut()
        .for_each(cadrs_kernel::native::Body::reverse_face);
    for shape in [skin, inside_out] {
        let loose = k.insert(shape);
        assert_eq!(k.solid_count(loose).unwrap(), 0);
        let pieces = k.split_imported(loose).unwrap();
        assert_eq!(pieces.len(), 1);
        let piece = pieces[0].bodies[0];
        assert_eq!(k.solid_count(piece).unwrap(), 1);
        let errs = k.get(piece).unwrap().check();
        assert!(errs.is_empty(), "{errs:?}");
        let v = k.mass_properties(piece).unwrap().volume;
        assert!((v - 240_000.0).abs() < 1e-6, "{v}");
        // Every face continues the shape's face it was.
        let from: Vec<u64> = pieces[0]
            .history
            .modified
            .iter()
            .map(|(_, f)| f.face.0)
            .collect();
        assert_eq!(from, (0..6).collect::<Vec<u64>>());
    }
}

/// An imported shape of a solid, a closed shell in no solid and an open shell (a block, a second
/// block's bare skin and five faces of a third): the solid stays, the closed shell becomes a
/// solid and the open one a surface body, none of them lost.
#[test]
fn imported_loose_shells_stay_beside_the_solids() {
    let mut k = NativeKernel::new();
    let solid = block(&mut k);
    let other = block(&mut k);
    let aside = k
        .transform_affine(
            other,
            nalgebra::Matrix3::identity(),
            nalgebra::Vector3::new(200.0, 0.0, 0.0),
        )
        .unwrap()
        .bodies[0];
    let skin = k.insert(bare_shells(&k, aside));
    let third = block(&mut k);
    let above = k
        .transform_affine(
            third,
            nalgebra::Matrix3::identity(),
            nalgebra::Vector3::new(0.0, 0.0, 100.0),
        )
        .unwrap()
        .bodies[0];
    let five: Vec<FaceId> = (0..5).map(FaceId).collect();
    let open = k.copy_faces(above, &five).unwrap().bodies[0];
    let all = k.compound(&[solid, skin, open]).unwrap().bodies[0];
    assert_eq!(k.solid_count(all).unwrap(), 1);
    let pieces = k.split_imported(all).unwrap();
    let solids: Vec<usize> = pieces
        .iter()
        .map(|p| k.solid_count(p.bodies[0]).unwrap())
        .collect();
    assert_eq!(solids, [1, 1, 0]);
    let faces: Vec<usize> = pieces
        .iter()
        .map(|p| k.faces(p.bodies[0]).unwrap().len())
        .collect();
    assert_eq!(faces, [6, 6, 5]);
    for p in &pieces[..2] {
        let v = k.mass_properties(p.bodies[0]).unwrap().volume;
        assert!((v - 240_000.0).abs() < 1e-6, "{v}");
    }
}

/// A model import tells its hook how far it is, from 0 to 1 and never back, and reads the same
/// model as without one; a hook that answers false stops it, with nothing more told.
#[test]
fn model_import_tells_its_progress_and_stops_when_told() {
    use cadrs_kernel::exchange::ExchangeFormat::Step;
    let mut k = NativeKernel::new();
    let b = block(&mut k);
    let parts: Vec<(BodyId, String)> = (0..8).map(|i| (b, format!("block {i}"))).collect();
    let step = k.export_model(Step, "blocks", &parts, &[]).unwrap();
    let bodies = |k: &NativeKernel, m: &exchange::ImportedModel| -> Vec<Vec<u8>> {
        m.parts
            .iter()
            .map(|p| k.write_body(p.body).unwrap())
            .collect()
    };
    let plain = k.import_model(Step, &step).unwrap();
    assert_eq!(plain.parts.len(), 8);

    let told = std::sync::Mutex::new(Vec::new());
    let hook = |f: f64| {
        told.lock().unwrap().push(f);
        true
    };
    let m = k.import_model_with(Step, &step, &hook).unwrap();
    assert!(bodies(&k, &m) == bodies(&k, &plain) && m.occurrences == plain.occurrences);
    let told = told.into_inner().unwrap();
    assert_eq!((told[0], told[told.len() - 1]), (0.0, 1.0), "{told:?}");
    assert!(told.windows(2).all(|w| w[0] < w[1]), "{told:?}");
    // (The file parsed, then a step for each part built at the least.)
    assert!(told.len() >= 2 + parts.len(), "{told:?}");

    let told = std::sync::Mutex::new(Vec::new());
    let hook = |f: f64| {
        told.lock().unwrap().push(f);
        f < 0.5
    };
    let stopped = k.import_model_with(Step, &step, &hook);
    assert!(
        matches!(stopped, Err(KernelError::Cancelled(_))),
        "{stopped:?}"
    );
    let told = told.into_inner().unwrap();
    let past: Vec<&f64> = told.iter().filter(|f| **f >= 0.5).collect();
    assert!(past.len() == 1 && *past[0] < 0.9, "{told:?}");
}

/// An imported shell of two separate closed skins (a block's and a half-size one's, the second
/// facing whichever way): [`Kernel::split_imported`] makes each a solid facing out, and with five
/// faces of a third block among them those stay one surface body.
#[test]
fn imported_loose_shell_of_several_lumps_becomes_a_solid_each() {
    for (reversed, with_open) in [(false, false), (true, false), (true, true)] {
        let mut k = NativeKernel::new();
        let big = block(&mut k);
        let other = block(&mut k);
        let small = k
            .transform_affine(
                other,
                nalgebra::Matrix3::identity() * 0.5,
                nalgebra::Vector3::new(200.0, 0.0, 0.0),
            )
            .unwrap()
            .bodies[0];
        let mut parts = vec![big, small];
        if with_open {
            let third = block(&mut k);
            let above = k
                .transform_affine(
                    third,
                    nalgebra::Matrix3::identity(),
                    nalgebra::Vector3::new(0.0, 0.0, 100.0),
                )
                .unwrap()
                .bodies[0];
            let five: Vec<FaceId> = (0..5).map(FaceId).collect();
            parts.push(k.copy_faces(above, &five).unwrap().bodies[0]);
        }
        let all = k.compound(&parts).unwrap().bodies[0];
        let mut shape = bare_shells(&k, all);
        shape.shells.truncate(1);
        shape.shells[0].faces = (0..shape.faces.len()).collect();
        if reversed {
            shape.faces[6..12]
                .iter_mut()
                .for_each(cadrs_kernel::native::Body::reverse_face);
        }
        let loose = k.insert(shape);
        let pieces = k.split_imported(loose).unwrap();
        let solids: Vec<usize> = pieces
            .iter()
            .map(|p| k.solid_count(p.bodies[0]).unwrap())
            .collect();
        assert_eq!(solids, if with_open { vec![1, 1, 0] } else { vec![1, 1] });
        for (p, want) in pieces.iter().zip([240_000.0, 30_000.0]) {
            let errs = k.get(p.bodies[0]).unwrap().check();
            assert!(errs.is_empty(), "{errs:?}");
            let v = k.mass_properties(p.bodies[0]).unwrap().volume;
            assert!((v - want).abs() < 1e-6, "{v}");
        }
        if with_open {
            assert_eq!(k.faces(pieces[2].bodies[0]).unwrap().len(), 5);
        }
    }
}

/// A slab whose top is a B-spline surface of a fixed knot pattern, the kind spelled out
/// (`UNIFORM_B_SPLINE_SURFACE`, `QUASI_UNIFORM_B_SPLINE_SURFACE`) as some writers do, for Part
/// 42's `UNIFORM_SURFACE` and `QUASI_UNIFORM_SURFACE`: the face was dropped and its edges left
/// used once. (The files are brep-conformance's fixtures, MIT or Apache-2.0.)
#[test]
fn a_slab_topped_by_a_spelled_out_uniform_spline_reads_closed() {
    for (name, bytes) in [
        ("uniform", &include_bytes!("data/slab-top-uniform.stp")[..]),
        (
            "quasi-uniform",
            &include_bytes!("data/slab-top-quasi-uniform.stp")[..],
        ),
    ] {
        let mut k = NativeKernel::new();
        let read = k.import_step(bytes).unwrap();
        assert_eq!(read.len(), 1, "{name}");
        let b = k.get(read[0]).unwrap();
        assert!(b.check().is_empty(), "{name}: {:?}", b.check());
        assert_eq!(b.faces.len(), 6, "{name}");
        let v = k.mass_properties(read[0]).unwrap().volume;
        assert!(v > 0.0, "{name}: volume {v}");
        // (The uniform top is the plane z = 5 + x/10 + y/20 over 20 × 20.)
        if name == "uniform" {
            assert!((v - 2600.0).abs() < 1e-9 * 2600.0, "volume {v}");
        }
    }
}

/// A box with an edge of no length at one corner, between two vertices at the same point: its
/// two faces' loops met across the edge only once its ends were made one vertex.
/// (brep-conformance's fixture, MIT or Apache-2.0.)
#[test]
fn a_box_with_a_zero_length_edge_reads_closed() {
    let mut k = NativeKernel::new();
    let read = k
        .import_step(include_bytes!("data/box-zero-length-edge.stp"))
        .unwrap();
    assert_eq!(read.len(), 1);
    let b = k.get(read[0]).unwrap();
    assert!(b.check().is_empty(), "{:?}", b.check());
    let mp = k.mass_properties(read[0]).unwrap();
    assert!(
        (mp.volume - 6000.0).abs() < 1e-9 * 6000.0,
        "volume {}",
        mp.volume
    );
    assert!(
        (mp.surface_area - 2200.0).abs() < 1e-9 * 2200.0,
        "area {}",
        mp.surface_area
    );
}

/// A box whose void, a box of the same size, lies 30 clear of it: its shells bound no solid.
/// The checker asked whether a void lies inside its outer shell only at its full level, so the
/// file read as a valid solid. (brep-conformance's fixture, MIT or Apache-2.0.)
#[test]
fn a_void_outside_its_shell_is_found_invalid() {
    let mut k = NativeKernel::new();
    let read = k
        .import_step(include_bytes!("data/void-outside-its-shell.stp"))
        .unwrap();
    assert_eq!(read.len(), 1);
    let b = k.get(read[0]).unwrap();
    assert_eq!(b.solids[0].shells.len(), 2, "the void kept in the solid");
    let errs = b.check();
    assert!(
        errs.iter()
            .any(|e| e.contains("lies outside the outer shell")),
        "{errs:?}"
    );
}

/// A slab whose top is a flat bicubic B-spline, an edge of its top rounded: the round is
/// written as a B-spline, which the reader recognised as a cone of half-angle 8.8e-17 (its
/// fitted normals a hair off square to the axis), apex 1e16 away, and the faces trimmed
/// against it read back 3.5e-2 short. Every point at one radius from the axis is a cylinder.
#[test]
fn a_round_on_a_spline_topped_slab_reads_back_as_written() {
    use nalgebra::{Point3, Unit, Vector3};
    let mut k = DefaultKernel::new();
    let third = 1.0 / 3.0;
    let heights = (0..4)
        .map(|i| {
            (0..4)
                .map(|j| 5.0 + 2.0 * third * i as f64 + third * j as f64)
                .collect()
        })
        .collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let slab = k
        .slab(&SlabSpec {
            origin: Point3::origin(),
            x: Unit::new_normalize(Vector3::x()),
            y: Unit::new_normalize(Vector3::y()),
            size: [20.0, 20.0],
            knots_u: knots.clone(),
            knots_v: knots,
            heights,
        })
        .unwrap()
        .bodies[0];
    // The top's edge along y = 0, from (0, 0, 5) to (20, 0, 7).
    let at = Point3::new(9.348692804964417, 0.0, 5.934869280496442);
    let edge = k
        .edges(slab)
        .unwrap()
        .into_iter()
        .map(|e| {
            let d = k
                .min_distance(
                    &DistanceTarget::Point(at),
                    &DistanceTarget::Edge(slab, e.id),
                )
                .unwrap()
                .distance;
            (d, e.id)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
        .1;
    let spec = FilletSpec {
        ride_rims: true,
        ..FilletSpec::radius(1.0)
    };
    let b = k.fillet_with(slab, &[edge], &spec).unwrap().bodies[0];
    let v = k.mass_properties(b).unwrap().volume;
    let step = k.export_step(&[b]).unwrap();
    let read = k.import_step(&step).unwrap();
    assert_eq!(read.len(), 1);
    assert!(k.get(read[0]).unwrap().check().is_empty());
    let got = k.mass_properties(read[0]).unwrap().volume;
    // (The slab's 2600 less the round's section, cot(θ/2) − (π − θ)/2 at the faces' angle θ,
    // along the 20·√1.01 of edge.)
    let exact = 2596.1621078425546;
    assert!((v - exact).abs() < 1e-6, "made {v} against {exact}");
    assert!(
        (got - exact).abs() < 1e-5,
        "read back {got} against {exact}"
    );
}

/// A spheroid turned from two rational quarter arcs (taken for the ellipse they are), with a slab
/// across one pole united to it, written to STEP and read back: the same solid, by the volume
/// (the spheroid's (4/3)π a² c, the slab's, less the cap between them). The ellipse's first axis
/// lies along the axis turned about (the writer puts the longer one first), so its point at 0 is
/// the pole. Regression: the reader set the surface's frame towards that point, on the axis, so
/// its x fell anywhere off the conic's plane, and the faces whose loops wrap round were dropped.
#[test]
fn a_spheroid_with_a_slab_across_its_pole_reads_back_whole() {
    use nalgebra::{Point3, Rotation3, Unit, Vector3};
    use std::f64::consts::{FRAC_1_SQRT_2, PI};
    let rot = Rotation3::from_euler_angles(-0.3, 1.1, 0.4);
    let (fx, fy, fz) = (rot * Vector3::x(), rot * Vector3::y(), rot * Vector3::z());
    let at = Point3::new(-2.1, -1.0, 4.0);
    let quarter = |p: [(f64, f64); 3]| Curve2::Spline {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        poles: p.iter().map(|q| Point2::new(q.0, q.1)).collect(),
        weights: vec![1.0, FRAC_1_SQRT_2, 1.0],
        source: None,
    };
    // (a out from the axis, c along it, the slab's depth into the spheroid past its pole)
    for (a, c, depth) in [(3.0, 6.0, 6e-6), (3.0, 6.0, 0.6), (5.0, 2.0, 0.5)] {
        let mut k = NativeKernel::new();
        let edges = vec![
            quarter([(0.0, -c), (a, -c), (a, 0.0)]),
            quarter([(a, 0.0), (a, c), (0.0, c)]),
            Curve2::Line {
                a: Point2::new(0.0, c),
                b: Point2::new(0.0, -c),
                source: None,
            },
        ];
        let plane = Plane {
            origin: at,
            x_dir: Unit::new_normalize(fx),
            normal: Unit::new_normalize(-fy),
        };
        let axis = Axis {
            origin: at,
            dir: Unit::new_normalize(fz),
        };
        let s = k
            .revolve_with(
                &Profile::of(plane, vec![Loop::new(edges)]),
                &RevolveSpec::solid(axis, None),
            )
            .unwrap()
            .bodies[0];
        let (half, thick) = (2.0 * a, 2.0);
        let slab = k
            .primitive(&Primitive::Box {
                min: Point3::new(-half, -half, 0.0),
                max: Point3::new(half, half, thick),
            })
            .unwrap()
            .bodies[0];
        let base = (at + fz * (c - depth)).coords;
        let slab = k
            .transform_affine(slab, nalgebra::Matrix3::from_columns(&[fx, fy, fz]), base)
            .unwrap()
            .bodies[0];
        let u = k.boolean(BoolOp::Union, s, &[slab]).unwrap().bodies[0];
        // The cap past the plane at depth δ below the pole: π a² (δ² c − δ³/3) / c².
        let cap = PI * a * a * (depth * depth * c - depth.powi(3) / 3.0) / (c * c);
        let want = 4.0 / 3.0 * PI * a * a * c + (2.0 * half).powi(2) * thick - cap;
        let got = k.mass_properties(u).unwrap().volume;
        assert!(
            (got - want).abs() < 1e-9 * want,
            "({a}, {c}, {depth}): united {got}, not {want}"
        );
        let bytes = k.export_step(&[u]).unwrap();
        let back = k.import_step(&bytes).unwrap();
        assert_eq!(
            back.len(),
            1,
            "({a}, {c}, {depth}): {} bodies read",
            back.len()
        );
        let read = k.mass_properties(back[0]).unwrap().volume;
        assert!(
            (read - want).abs() < 1e-9 * want,
            "({a}, {c}, {depth}): read back {read}, not {want}"
        );
    }
}

/// A lemon and an apple (a circle's arc turned about a chord of it, or about a line through it
/// past its centre) written to STEP and read back: the same solid, by the volume, its faces
/// pointing out. The circle has no middle to set the surface's frame by, and its end farthest
/// from the axis lies across the axis from a lemon's face. The lemon's volume is the closed form
/// π(2R²h − 2h³/3 − 2dR² asin(h/R)), h = √(R² − d²), for a circle of radius R centred d across
/// the axis. Regression: a frame towards that end turned the face inside out.
#[test]
fn a_lemon_and_an_apple_read_back_the_right_way_out() {
    use nalgebra::{Point3, Rotation3, Unit, Vector3};
    use std::f64::consts::PI;
    let rot = Rotation3::from_euler_angles(0.5, -0.8, 2.2);
    let (fx, fy, fz) = (rot * Vector3::x(), rot * Vector3::y(), rot * Vector3::z());
    let at = Point3::new(1.5, -2.0, 0.7);
    let (big, d) = (5.0f64, 3.0f64);
    let h = (big * big - d * d).sqrt();
    // (centre across the axis, or on its side)
    for side in [-1.0f64, 1.0] {
        let mut k = NativeKernel::new();
        let half = (-side * d / big).acos();
        let edges = vec![
            Curve2::Arc {
                center: Point2::new(side * d, 0.0),
                radius: big,
                start_angle: -half,
                sweep: 2.0 * half,
                source: None,
            },
            Curve2::Line {
                a: Point2::new(0.0, h),
                b: Point2::new(0.0, -h),
                source: None,
            },
        ];
        let plane = Plane {
            origin: at,
            x_dir: Unit::new_normalize(fx),
            normal: Unit::new_normalize(-fy),
        };
        let axis = Axis {
            origin: at,
            dir: Unit::new_normalize(fz),
        };
        let b = k
            .revolve_with(
                &Profile::of(plane, vec![Loop::new(edges)]),
                &RevolveSpec::solid(axis, None),
            )
            .unwrap()
            .bodies[0];
        let made = k.mass_properties(b).unwrap().volume;
        if side < 0.0 {
            let want = PI
                * (2.0 * big * big * h
                    - 2.0 * h.powi(3) / 3.0
                    - 2.0 * d * big * big * (h / big).asin());
            assert!(
                (made - want).abs() < 1e-9 * want,
                "the lemon: {made}, not {want}"
            );
        }
        let back = k.import_step(&k.export_step(&[b]).unwrap()).unwrap();
        assert_eq!(back.len(), 1);
        let read = k.mass_properties(back[0]).unwrap().volume;
        assert!(
            (read - made).abs() < 1e-9 * made,
            "side {side}: read back {read}, not {made}"
        );
    }
}

/// A ball unioned with a box whose side runs a micron off the ball's centre, square to the ball's
/// axis tilted off every coordinate axis: the ball's rim runs pole to pole a micron off each, and
/// the poles are its vertices. Written, they are rounded off the poles (by 1e-10 or so), where a
/// p-curve's end moved onto its vertex took the vertex's u (anywhere along the pole) and the
/// half ball read back as the other half, the union as the box less the ball. The union reads
/// back the same, and |a ∪ b| + |a ∩ b| = |a| + |b|.
#[test]
fn a_ball_cut_through_its_poles_reads_back_the_same_side() {
    use nalgebra::{Matrix3, Point3, Unit, Vector3};
    let mut k = NativeKernel::new();
    let v = Vector3::new;
    let ball = k
        .primitive(&Primitive::Sphere {
            center: Point3::new(0.09530624294873835, 3.005846493063041, -2.218057643967196),
            radius: 10.0,
            axis: Unit::new_normalize(v(
                0.9198813235023132,
                0.3697123932829063,
                0.13088581636166008,
            )),
            seam: Unit::new_normalize(v(
                0.1872261791458547,
                -0.7071993781522777,
                0.681773714206903,
            )),
        })
        .unwrap()
        .bodies[0];
    let square = k
        .primitive(&Primitive::Box {
            min: Point3::origin(),
            max: Point3::new(24.0, 24.0, 11.999999),
        })
        .unwrap()
        .bodies[0];
    let turn = Matrix3::from_columns(&[
        v(0.9387413336409147, 0.2212380351646, 0.2642317927702571),
        v(
            2.7755575615628914e-17,
            -0.7667280782666368,
            0.6419720040605744,
        ),
        v(0.3446225594967295, -0.6026456552519543, -0.7197593387319583),
    ]);
    let block = k
        .transform_affine(
            square,
            turn,
            v(-11.169589416119678, 9.551726407641826, -13.092503925696512),
        )
        .unwrap()
        .bodies[0];
    let vol = |k: &NativeKernel, b: BodyId| k.mass_properties(b).unwrap().volume;
    let union = k.boolean(BoolOp::Union, ball, &[block]).unwrap().bodies[0];
    let common = k.boolean(BoolOp::Intersect, ball, &[block]).unwrap().bodies[0];
    let (a, b, u, i) = (
        vol(&k, ball),
        vol(&k, block),
        vol(&k, union),
        vol(&k, common),
    );
    assert!(
        (u + i - a - b).abs() < 1e-6 * (a + b),
        "{u} + {i} vs {a} + {b}"
    );
    let bytes = k.export_step(&[union]).unwrap();
    let back = k.import_step(&bytes).unwrap();
    assert_eq!(back.len(), 1);
    let w = vol(&k, back[0]);
    assert!((w - u).abs() < 1e-6 * u, "read back {w}, written {u}");
}

/// The uncertainty each `ADVANCED_BREP_SHAPE_REPRESENTATION` of a written file states, by the
/// representation's name.
fn stated_uncertainties(text: &str) -> Vec<(String, String)> {
    let record = |id: &str| {
        let head = format!("#{id}=");
        text.lines()
            .find_map(|l| l.strip_prefix(&head))
            .unwrap_or_else(|| panic!("no record #{id}"))
    };
    // The reference that follows `key` in a record.
    let after = |rec: &str, key: &str| {
        let at = rec
            .rfind(key)
            .unwrap_or_else(|| panic!("no {key} in {rec}"))
            + key.len();
        rec[at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
    };
    text.lines()
        .filter_map(|l| l.split_once("=ADVANCED_BREP_SHAPE_REPRESENTATION('"))
        .map(|(_, rest)| {
            let name = rest.split('\'').next().unwrap().to_string();
            let ctx = record(&after(rest, "),#"));
            let unc = record(&after(ctx, "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#"));
            let value = unc
                .split_once("LENGTH_MEASURE(")
                .and_then(|(_, v)| v.split_once(')'))
                .unwrap()
                .0;
            (name, value.to_string())
        })
        .collect()
}

/// Issue 962: a reader takes a representation's uncertainty as its working precision, so each
/// part states its own. A loose part written beside an exact one leaves the exact one exact.
#[test]
fn step_part_states_its_own_uncertainty() {
    use cadrs_kernel::native::topo::TOL_MIN;
    let mut k = NativeKernel::new();
    let b = block(&mut k);
    let exact = k.get(b).unwrap().as_ref().clone();
    // Any tolerance above the floor serves.
    let loose_tol = TOL_MIN.sqrt();
    let mut loose = exact.clone();
    loose.verts[0].tol = loose_tol;
    let text = String::from_utf8(step::write(
        "pair",
        &[(&exact, "exact"), (&loose, "loose")],
        &[],
    ))
    .unwrap();
    let said = stated_uncertainties(&text);
    assert_eq!(
        said,
        vec![
            ("exact".to_string(), step::real(TOL_MIN).to_string()),
            ("loose".to_string(), step::real(loose_tol).to_string()),
        ]
    );
    // Both still read back, each from its own context.
    let model = step::read(text.as_bytes()).unwrap();
    assert_eq!(model.parts.len(), 2);
}
