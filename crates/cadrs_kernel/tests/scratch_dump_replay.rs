//! (Scratch, not for committing: replays a dumped blend from CADRS_REPLAY=<dump stem>.)
use cadrs_kernel::native::*;
use cadrs_kernel::*;

#[test]
#[ignore = "a debugging aid: set CADRS_REPLAY=<dump stem>"]
fn replay_dump() {
    let stem = std::env::var("CADRS_REPLAY").unwrap();
    let body = bodyio::read(&std::fs::read(format!("{stem}.body")).unwrap()).unwrap();
    let txt = std::fs::read_to_string(format!("{stem}.txt")).unwrap();
    let ids: Vec<EdgeId> = txt
        .split("EdgeId(")
        .skip(1)
        .map(|x| EdgeId(x.split(')').next().unwrap().parse().unwrap()))
        .collect();
    let r: f64 = txt
        .split("radius ")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let ids: Vec<EdgeId> = match std::env::var("CADRS_REPLAY_EDGES") {
        Ok(x) => x.split(',').map(|x| EdgeId(x.parse().unwrap())).collect(),
        Err(_) => ids,
    };
    let r: f64 = std::env::var("CADRS_REPLAY_R").map_or(r, |x| x.parse().unwrap());
    let mut k = NativeKernel::new();
    let b = k.insert(body);
    let v0 = k.mass_properties(b).unwrap();
    let res = k.fillet(b, &ids, r);
    if let Ok(r) = &res {
        let m = k.mass_properties(r.bodies[0]).unwrap();
        println!(
            "volume {} -> {} ({}), area {} -> {}, check {:?}",
            v0.volume,
            m.volume,
            m.volume - v0.volume,
            v0.surface_area,
            m.surface_area,
            k.get(r.bodies[0])
                .unwrap()
                .check_with(CheckLevel::Full)
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
        );
    }
    println!(
        "{:?}",
        res.as_ref()
            .map(|r| r.bodies.len())
            .map_err(|e| e.to_string())
    );
}

#[test]
#[ignore = "a debugging aid: set CADRS_REPLAY=<dump stem>"]
fn show_dump_entities() {
    let stem = std::env::var("CADRS_REPLAY").unwrap();
    let b = bodyio::read(&std::fs::read(format!("{stem}.body")).unwrap()).unwrap();
    for e in std::env::var("CADRS_EDGES")
        .unwrap()
        .split(',')
        .map(|x| x.parse::<usize>().unwrap())
    {
        let ed = &b.edges[e];
        let fs: Vec<(usize, bool)> = b
            .faces
            .iter()
            .enumerate()
            .flat_map(|(fi, f)| {
                f.loops
                    .iter()
                    .flatten()
                    .filter(move |c| c.edge == e)
                    .map(move |c| (fi, c.fwd))
            })
            .collect();
        println!(
            "edge {e}: {:?} .. {:?}  faces {:?}",
            ed.point(ed.t[0]),
            ed.point(ed.t[1]),
            fs
        );
        for (fi, _) in &fs {
            let f = &b.faces[*fi];
            let surf = format!("{:?}", f.surf);
            println!(
                "  face {fi}: {} loops {:?}",
                &surf[..surf.len().min(160)],
                f.loops
                    .iter()
                    .map(|l| l.iter().map(|c| c.edge).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            );
        }
    }
}

fn describe(name: &str, b: &Body) {
    let ef = b.edge_faces();
    let odd: Vec<(usize, usize)> = ef
        .iter()
        .enumerate()
        .filter(|(_, f)| f.len() != 2)
        .map(|(e, f)| (e, f.len()))
        .collect();
    let issues = b.check_with(CheckLevel::Full);
    eprintln!(
        "{name}: {} faces {} edges {} verts, shells {:?}, edges not used twice {:?}, issues {:?}",
        b.faces.len(),
        b.edges.len(),
        b.verts.len(),
        b.shells
            .iter()
            .map(|s| (s.faces.len(), s.closed))
            .collect::<Vec<_>>(),
        &odd[..odd.len().min(12)],
        issues
            .iter()
            .take(4)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
    );
}

#[test]
#[ignore = "a debugging aid: CADRS_TARGET=<stem> CADRS_TOOL=<stem> CADRS_OP=union|cut|common"]
fn replay_boolean() {
    let read = |v: &str| {
        bodyio::read(&std::fs::read(format!("{}.body", std::env::var(v).unwrap())).unwrap())
            .unwrap()
    };
    let (a, t) = (read("CADRS_TARGET"), read("CADRS_TOOL"));
    describe("target", &a);
    describe("tool", &t);
    for (gi, g) in t.faces.iter().enumerate() {
        let Surface::Nurbs(n) = &g.surf else { continue };
        for (fi, f) in a.faces.iter().enumerate() {
            let Surface::Plane { f: fr } = &f.surf else {
                continue;
            };
            let z = fr.x.cross(&fr.y);
            let d = n
                .cps
                .iter()
                .flatten()
                .map(|h| (nurbs::dehom(h) - fr.o).dot(&z).abs())
                .fold(0.0, f64::max);
            if d < 1e-3 {
                eprintln!(
                    "tool face {gi} lies within {d:e} of target plane {fi}; recognized {:?}",
                    recognize::surface(n).is_some()
                );
            }
        }
    }
    if let Ok(spec) = std::env::var("CADRS_GRAZE") {
        let v: Vec<usize> = spec.split(',').map(|x| x.parse().unwrap()).collect();
        let (e, f) = (&t.edges[v[0]], &a.faces[v[1]]);
        let mut out = Vec::new();
        for i in 0..=20 {
            let p = e.point(e.t[0] + (e.t[1] - e.t[0]) * i as f64 / 20.0);
            let (u, w) = f.surf.project(&p, None);
            let n = f.surf.normal(u, w) * if f.sense { 1.0 } else { -1.0 };
            out.push(format!("{:.1e}", (p - f.surf.eval(u, w)).dot(&n)));
        }
        eprintln!(
            "tool edge {} outside target face {} by {}",
            v[0],
            v[1],
            out.join(" ")
        );
    }
    if let Ok(spec) = std::env::var("CADRS_GRID") {
        let v: Vec<usize> = spec.split(',').map(|x| x.parse().unwrap()).collect();
        let (g, f) = (&t.faces[v[0]], &a.faces[v[1]]);
        let Surface::Nurbs(n) = &g.surf else { panic!() };
        let ((u0, u1), (v0, v1)) = n.range();
        for j in 0..=8 {
            let mut out = Vec::new();
            for i in 0..=10 {
                let p = g.surf.eval(
                    u0 + (u1 - u0) * i as f64 / 10.0,
                    v0 + (v1 - v0) * j as f64 / 8.0 * 0.25,
                );
                let (u, w) = f.surf.project(&p, None);
                let nn = f.surf.normal(u, w) * if f.sense { 1.0 } else { -1.0 };
                out.push(format!("{:+.1e}", (p - f.surf.eval(u, w)).dot(&nn)));
            }
            eprintln!("grid v{j}: {}", out.join(" "));
        }
    }
    if let Ok(spec) = std::env::var("CADRS_BETWEEN") {
        let v: Vec<usize> = spec.split(',').map(|x| x.parse().unwrap()).collect();
        let ef = a.edge_faces();
        for (e, fs) in ef.iter().enumerate() {
            if fs.contains(&v[0]) && fs.contains(&v[1]) {
                let ed = &a.edges[e];
                let mut worst = [0.0f64; 2];
                for i in 0..=40 {
                    let p = ed.point(ed.t[0] + (ed.t[1] - ed.t[0]) * i as f64 / 40.0);
                    for k in 0..2 {
                        let sf = &a.faces[v[k]].surf;
                        let (u, w) = sf.project(&p, None);
                        worst[k] = worst[k].max((sf.eval(u, w) - p).norm());
                    }
                }
                eprintln!(
                    "target edge {e} between {fs:?}: tol {:e}, ends {:?} {:?} (tols {:e} {:e}), off the surfaces by {:e} {:e}",
                    ed.tol,
                    a.verts[ed.v[0]].p,
                    a.verts[ed.v[1]].p,
                    a.verts[ed.v[0]].tol,
                    a.verts[ed.v[1]].tol,
                    worst[0],
                    worst[1]
                );
            }
        }
        for f in &v {
            eprintln!("face {f}: {:?}", a.faces[*f].surf.kind());
        }
    }
    if std::env::var("CADRS_PROBE49").is_ok() {
        let sf = &a.faces[18].surf;
        let p = P3::new(25.1872082466153, -3.374782094861365, 19.60962270757476);
        let (u, w) = sf.project(&p, None);
        eprintln!(
            "v49 projects to ({u}, {w}), off by {:e}",
            (sf.eval(u, w) - p).norm()
        );
        for (u, w) in [
            (42.908051552378595, 0.9995564389614664),
            (42.90859340574489, 1.0),
        ] {
            eprintln!(
                "S({u}, {w}) = {:?}, {:e} from v49",
                sf.eval(u, w),
                (sf.eval(u, w) - p).norm()
            );
        }
        let e = &a.edges[21];
        let s = e.curve.closest(&p, e.t[0].min(e.t[1]), e.t[0].max(e.t[1]));
        eprintln!(
            "edge 21 at its nearest {s}: {:e} from v49; t {:?}",
            (e.point(s) - p).norm(),
            e.t
        );
        for c in a.faces[18].loops.iter().flatten().filter(|c| c.edge == 21) {
            let q = c.pc.point(s);
            eprintln!(
                "its p-curve there ({}, {}), S there {:e} from v49",
                q.x,
                q.y,
                (sf.eval(q.x, q.y) - p).norm()
            );
        }
    }
    if std::env::var("CADRS_BOXES").is_ok() {
        for (name, b) in [("target", &a), ("tool", &t)] {
            for (fi, f) in b.faces.iter().enumerate() {
                let bb = b.face_bbox(fi);
                eprintln!(
                    "{name} face {fi} {:?} sense {} box {:.3?} .. {:.3?}, {} loops of {:?} edges",
                    f.surf.kind(),
                    f.sense,
                    bb.min.coords.as_slice(),
                    bb.max.coords.as_slice(),
                    f.loops.len(),
                    f.loops.iter().map(|l| l.len()).collect::<Vec<_>>()
                );
            }
        }
    }
    if let Ok(spec) = std::env::var("CADRS_PLANE_SIGN") {
        let v: Vec<usize> = spec.split(',').map(|x| x.parse().unwrap()).collect();
        let Surface::Plane { f: fr } = &a.faces[v[0]].surf else {
            panic!()
        };
        let z = fr.x.cross(&fr.y);
        let Surface::Nurbs(n) = &t.faces[v[1]].surf else {
            panic!()
        };
        let ((u0, u1), (v0, v1)) = n.range();
        let bb = a.face_bbox(v[0]);
        eprintln!(
            "range u {u0}..{u1} v {v0}..{v1}; degrees {} {}; cps {}x{}; ku {:?}",
            n.du,
            n.dv,
            n.cps.len(),
            n.cps[0].len(),
            &n.ku
        );
        let m = 400;
        let at = |i: usize, j: usize| {
            t.faces[v[1]].surf.eval(
                u0 + (u1 - u0) * i as f64 / m as f64,
                v0 + (v1 - v0) * j as f64 / m as f64,
            )
        };
        let mut hits = 0;
        for i in 0..m {
            for j in 0..m {
                let (p, q) = (at(i, j), at(i + 1, j));
                if ((p - fr.o).dot(&z) > 0.0) != ((q - fr.o).dot(&z) > 0.0)
                    && bb.grow(1e-3).contains(&p)
                {
                    hits += 1;
                    if hits < 3 || hits % 40 == 0 {
                        eprintln!(
                            "crossing near {:.4?} at u {} v {}",
                            p.coords.as_slice(),
                            u0 + (u1 - u0) * i as f64 / m as f64,
                            v0 + (v1 - v0) * j as f64 / m as f64
                        );
                    }
                }
            }
        }
        eprintln!("{hits} crossings inside the plane face's box");
    }
    let mut k = NativeKernel::new();
    let (a, t) = (k.insert(a), k.insert(t));
    let op = match std::env::var("CADRS_OP").as_deref() {
        Ok("cut") => BoolOp::Subtract,
        Ok("common") => BoolOp::Intersect,
        _ => BoolOp::Union,
    };
    match k.boolean(op, a, &[t]) {
        Ok(r) => {
            for b in &r.bodies {
                describe("result", &k.get(*b).unwrap());
                eprintln!("{:?}", k.mass_properties(*b));
            }
        }
        Err(e) => eprintln!("refused: {e}"),
    }
}

#[test]
#[ignore = "a debugging aid: cuts a dump down to a box and rounds the edges inside it"]
fn cut_down_dump() {
    let stem = std::env::var("CADRS_REPLAY").unwrap();
    let nums: Vec<f64> = std::env::var("CADRS_BOX")
        .unwrap()
        .split(',')
        .map(|x| x.parse().unwrap())
        .collect();
    let mut k = NativeKernel::new();
    let body = k.insert(bodyio::read(&std::fs::read(format!("{stem}.body")).unwrap()).unwrap());
    let mut base = Plane::top();
    base.origin.z = nums[2];
    let block = k
        .extrude(
            &Profile::of(
                base,
                vec![Loop::rectangle(nums[0], nums[1], nums[3], nums[4])],
            ),
            Extent::Blind(nums[5] - nums[2]),
        )
        .unwrap()
        .bodies[0];
    let part = k.boolean(BoolOp::Intersect, body, &[block]).unwrap().bodies[0];
    describe("part", &k.get(part).unwrap());
    let picks: Vec<EdgeId> = k
        .edges(part)
        .unwrap()
        .into_iter()
        .filter(|e| {
            [e.start, e.mid, e.end].iter().all(|p| p.y.abs() < 1e-9)
                && e.mid.z < nums[6]
                && e.mid.x < nums[7]
        })
        .map(|e| e.id)
        .collect();
    eprintln!("picks {picks:?}");
    let out = std::env::var("CADRS_OUT").unwrap();
    std::fs::write(&out, bodyio::write(&k.get(part).unwrap())).unwrap();
    let before = k.mass_properties(part).unwrap();
    match k.fillet(part, &picks, 0.6) {
        Ok(r) => {
            let m = k.mass_properties(r.bodies[0]).unwrap();
            eprintln!(
                "filled {} area {} issues {:?}",
                m.volume - before.volume,
                m.surface_area,
                k.get(r.bodies[0]).unwrap().check_with(CheckLevel::Full)
            );
        }
        Err(e) => eprintln!("refused: {e}"),
    }
}

#[test]
#[ignore = "a debugging aid: the faces' normals along the edges CADRS_EDGES of a dump"]
fn show_edge_normals() {
    let stem = std::env::var("CADRS_REPLAY").unwrap();
    let b = bodyio::read(&std::fs::read(format!("{stem}.body")).unwrap()).unwrap();
    for e in std::env::var("CADRS_EDGES")
        .unwrap()
        .split(',')
        .map(|x| x.parse::<usize>().unwrap())
    {
        let ed = &b.edges[e];
        eprintln!(
            "edge {e}: t {:?} tol {:e} length {}",
            ed.t,
            ed.tol,
            (ed.point(ed.t[1]) - ed.point(ed.t[0])).norm()
        );
        for i in 0..=8 {
            let t = ed.t[0] + (ed.t[1] - ed.t[0]) * i as f64 / 8.0;
            let d = ed.curve.tangent(t).normalize();
            let mut line = format!(
                "  t {t:.6} p {:.5?} d {:.4?}",
                ed.point(t).coords.as_slice(),
                d.as_slice()
            );
            for (fi, f) in b.faces.iter().enumerate() {
                for c in f.loops.iter().flatten().filter(|c| c.edge == e) {
                    let q = c.pc.point(t);
                    let n = f.surf.normal(q.x, q.y) * if f.sense { 1.0 } else { -1.0 };
                    line += &format!(
                        " | f{fi} fwd {} n {:.4?} off {:.1e}",
                        c.fwd,
                        n.as_slice(),
                        (f.surf.eval(q.x, q.y) - ed.point(t)).norm()
                    );
                }
            }
            eprintln!("{line}");
        }
    }
}

/// The body in `CADRS_BODY` tumbled as brep-bench's `swept/tumbling-benchy` tumbles the boat.
#[test]
#[ignore = "scratch"]
fn tumble_body() {
    use std::f64::consts::PI;
    let path = std::env::var("CADRS_BODY").unwrap();
    let mut k = NativeKernel::new();
    let b = k.read_body(&std::fs::read(path).unwrap()).unwrap();
    let o = nalgebra::Point3::new(0.0, 0.0, 15.0);
    let turn = |x: f64, y: f64, z: f64, to: f64| {
        RigidStep::turn(Axis::new(o, nalgebra::Vector3::new(x, y, z)), 0.0, to)
    };
    let motion = SolidMotion::rigid(vec![
        turn(1.0, 0.0, 0.0, 2.0 * PI),
        turn(0.0, 1.0, 0.0, PI),
        turn(0.0, 0.0, 1.0, PI / 2.0),
        RigidStep::glide([
            nalgebra::Vector3::zeros(),
            nalgebra::Vector3::new(80.0, 0.0, 0.0),
            nalgebra::Vector3::new(120.0, 80.0, 60.0),
            nalgebra::Vector3::new(200.0, 80.0, 60.0),
        ]),
    ]);
    let t0 = std::time::Instant::now();
    let r = k.sweep_solid(b, &motion).unwrap().bodies[0];
    eprintln!(
        "swept in {:?}: volume {}",
        t0.elapsed(),
        k.mass_properties(r).unwrap().volume
    );
}

/// The body in `CADRS_BODY` swept as brep-bench's `swept/tapered-thread-turned-once-in-mesh`.
#[test]
#[ignore = "scratch"]
fn thread_sweep() {
    use std::f64::consts::TAU;
    let path = std::env::var("CADRS_BODY").unwrap();
    let mut k = NativeKernel::new();
    let b = k.read_body(&std::fs::read(path).unwrap()).unwrap();
    let axis = |o: [f64; 3], d: [f64; 3]| {
        Axis::new(
            nalgebra::Point3::new(o[0], o[1], o[2]),
            nalgebra::Vector3::new(d[0], d[1], d[2]),
        )
    };
    let motion = SolidMotion::rigid(vec![
        RigidStep::turn(axis([0.0, 30.0, 6.0], [1.0, 0.0, 0.0]), 0.0, TAU),
        RigidStep::turn(
            axis([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            0.0,
            -0.20943951023931953,
        ),
    ]);
    let t0 = std::time::Instant::now();
    let r = k.sweep_solid(b, &motion).unwrap().bodies[0];
    eprintln!(
        "thread: swept in {:?}, {} faces, volume {:.6}, area {:.6}",
        t0.elapsed(),
        k.faces(r).unwrap().len(),
        k.mass_properties(r).unwrap().volume,
        k.mass_properties(r).unwrap().surface_area
    );
    if let Ok(out) = std::env::var("CADRS_OUT") {
        std::fs::write(out, k.export_step(&[r]).unwrap()).unwrap();
    }
}

/// Every edge of `CADRS_BODY` rounded alone at `CADRS_R`: those refused, with their faces.
#[test]
#[ignore = "scratch"]
fn try_each_edge() {
    let path = std::env::var("CADRS_BODY").unwrap();
    let r: f64 = std::env::var("CADRS_R").unwrap().parse().unwrap();
    let body = bodyio::read(&std::fs::read(path).unwrap()).unwrap();
    let ef = body.edge_faces();
    let mut k = NativeKernel::new();
    let b = k.insert(body.clone());
    let (mut ok, mut bad) = (0, 0);
    for e in k.edges(b).unwrap() {
        let i = e.id.0 as usize;
        match k.fillet(b, &[e.id], r) {
            Ok(_) => ok += 1,
            Err(err) => {
                bad += 1;
                let kinds: Vec<String> = ef[i]
                    .iter()
                    .map(|&f| format!("{f}:{:?}", body.faces[f].surf.kind()))
                    .collect();
                println!(
                    "edge {i} {:.3?} .. {:.3?} faces {kinds:?}: {err}",
                    e.start.coords.as_slice(),
                    e.end.coords.as_slice()
                );
            }
        }
    }
    println!("{ok} rounded, {bad} refused");
}

/// A geodesic polyhedron of `CADRS_N` subdivisions tumbled as the boat is: how the exact
/// polyhedron sweep scales.
#[test]
#[ignore = "scratch"]
fn tumble_geodesic() {
    use nalgebra::{Point3, Vector3};
    use std::f64::consts::PI;
    let n: usize = std::env::var("CADRS_N").map_or(1, |x| x.parse().unwrap());
    let g = (1.0 + 5f64.sqrt()) / 2.0;
    let v: Vec<Vector3<f64>> = [
        [-1.0, g, 0.0],
        [1.0, g, 0.0],
        [-1.0, -g, 0.0],
        [1.0, -g, 0.0],
        [0.0, -1.0, g],
        [0.0, 1.0, g],
        [0.0, -1.0, -g],
        [0.0, 1.0, -g],
        [g, 0.0, -1.0],
        [g, 0.0, 1.0],
        [-g, 0.0, -1.0],
        [-g, 0.0, 1.0],
    ]
    .iter()
    .map(|p| Vector3::new(p[0], p[1], p[2]).normalize())
    .collect();
    let f = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let mut tris: Vec<[Vector3<f64>; 3]> = f.iter().map(|t| [v[t[0]], v[t[1]], v[t[2]]]).collect();
    for _ in 0..n {
        tris = tris
            .iter()
            .flat_map(|t| {
                let m = |a: Vector3<f64>, b: Vector3<f64>| (a + b).normalize();
                let (a, b, c) = (m(t[0], t[1]), m(t[1], t[2]), m(t[2], t[0]));
                [[t[0], a, c], [t[1], b, a], [t[2], c, b], [a, b, c]]
            })
            .collect();
    }
    let o = Point3::new(0.0, 0.0, 15.0);
    let scale = Vector3::new(30.0, 15.0, 24.0);
    let tris: Vec<[Point3<f64>; 3]> = tris
        .iter()
        .map(|t| t.map(|p| o + p.component_mul(&scale)))
        .collect();
    let mut k = NativeKernel::new();
    let b = k.mesh_solid(&tris, 1e-9).unwrap();
    eprintln!("{} faces", k.faces(b).unwrap().len());
    let turn = |x: f64, y: f64, z: f64, to: f64| {
        RigidStep::turn(Axis::new(o, Vector3::new(x, y, z)), 0.0, to)
    };
    let motion = SolidMotion::rigid(vec![
        turn(1.0, 0.0, 0.0, 2.0 * PI),
        turn(0.0, 1.0, 0.0, PI),
        turn(0.0, 0.0, 1.0, PI / 2.0),
        RigidStep::glide([
            Vector3::zeros(),
            Vector3::new(80.0, 0.0, 0.0),
            Vector3::new(120.0, 80.0, 60.0),
            Vector3::new(200.0, 80.0, 60.0),
        ]),
    ]);
    let t0 = std::time::Instant::now();
    let r = k.sweep_solid(b, &motion);
    match r {
        Ok(r) => {
            let r = r.bodies[0];
            eprintln!(
                "swept in {:?}: volume {}, {} faces, check {:?}",
                t0.elapsed(),
                k.mass_properties(r).unwrap().volume,
                k.faces(r).unwrap().len(),
                k.get(r).unwrap().check().len()
            );
        }
        Err(e) => eprintln!("refused in {:?}: {e}", t0.elapsed()),
    }
}

/// A block turned about a skew axis and slid: the survey of its meshed boundary's makers.
#[test]
#[ignore = "scratch"]
fn survey_block() {
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let b = k
        .primitive(&Primitive::Box {
            min: Point3::origin(),
            max: Point3::new(10.0, 6.0, 4.0),
        })
        .unwrap()
        .bodies[0];
    let motion = SolidMotion::rigid(vec![
        RigidStep::turn(
            Axis::new(Point3::new(3.0, -8.0, 1.0), Vector3::new(0.3, 0.2, 1.0)),
            0.0,
            1.2,
        ),
        RigidStep::turn(
            Axis::new(Point3::new(5.0, 3.0, 2.0), Vector3::new(1.0, 0.1, 0.0)),
            0.0,
            0.9,
        ),
    ]);
    let t0 = std::time::Instant::now();
    let r = k.sweep_solid(b, &motion).unwrap().bodies[0];
    eprintln!(
        "swept in {:?}: volume {}",
        t0.elapsed(),
        k.mass_properties(r).unwrap().volume
    );
}

/// brep-bench's swept/tumbling-benchy, the boat read from the STEP file cadrs wrote of it
/// (`CADRS_STEP`); `CADRS_UNTIL=<0..1>` sweeps only that much of the motion from its start.
#[test]
#[ignore = "scratch"]
fn benchy_sweep() {
    use nalgebra::{Point3, Vector3};
    use std::f64::consts::PI;
    let mut k = NativeKernel::new();
    let t0 = std::time::Instant::now();
    // (`CADRS_BODY`: one part of the boat, as the bench's runner writes it with
    // `BENCHY_STAGE=<part> BREP_BODY=<file>`.)
    let read = match std::env::var("CADRS_BODY") {
        Ok(path) => vec![k.read_body(&std::fs::read(path).unwrap()).unwrap()],
        Err(_) => k
            .import_step(&std::fs::read(std::env::var("CADRS_STEP").unwrap()).unwrap())
            .unwrap(),
    };
    let b = read[0];
    eprintln!(
        "benchy: read {} bodies in {:?}; {} faces, {} edges, volume {:.6}",
        read.len(),
        t0.elapsed(),
        k.faces(b).unwrap().len(),
        k.edges(b).unwrap().len(),
        k.mass_properties(b).unwrap().volume
    );
    if std::env::var("CADRS_FACES").is_ok() {
        let shell = k.get(b).unwrap();
        for (i, f) in shell.faces.iter().enumerate() {
            let pts: Vec<_> = f
                .loops
                .iter()
                .flatten()
                .flat_map(|c| {
                    let e = &shell.edges[c.edge];
                    (0..=8).map(move |k| c.pc.point(e.t[0] + (e.t[1] - e.t[0]) * k as f64 / 8.0))
                })
                .collect();
            let lo = pts.iter().fold(pts[0], |a, p| a.inf(p));
            let hi = pts.iter().fold(pts[0], |a, p| a.sup(p));
            eprintln!(
                "  face {i}: {:?}, {} loops of {:?} edges, closed in u {} v {}, (u, v) {:.3?}..{:.3?}",
                f.surf.kind(),
                f.loops.len(),
                f.loops.iter().map(|l| l.len()).collect::<Vec<_>>(),
                f.surf.u_periodic(),
                f.surf.v_periodic(),
                (lo.x, lo.y),
                (hi.x, hi.y)
            );
            if let cadrs_kernel::native::surface::Surface::Nurbs(n) = &f.surf {
                let mult = |ks: &[f64]| {
                    let mut out: Vec<(f64, usize)> = Vec::new();
                    for &k in ks {
                        match out.last_mut() {
                            Some(l) if (l.0 - k).abs() < 1e-12 => l.1 += 1,
                            _ => out.push((k, 1)),
                        }
                    }
                    out
                };
                eprintln!(
                    "    degree ({}, {}), {} by {} poles, knots in u {:?}, in v {:?}",
                    n.du,
                    n.dv,
                    n.cps.len(),
                    n.cps[0].len(),
                    mult(&n.ku),
                    mult(&n.kv)
                );
                // How far the normal turns across each knot line, at its middle.
                for (along_u, ks, other) in [(true, &n.ku, &n.kv), (false, &n.kv, &n.ku)] {
                    let mid = 0.5 * (other[0] + other[other.len() - 1]);
                    for (k, m) in mult(ks) {
                        if k <= ks[0] || k >= ks[ks.len() - 1] {
                            continue;
                        }
                        let h = 1e-9;
                        let nrm = |x: f64| {
                            if along_u {
                                f.surf.normal(x, mid)
                            } else {
                                f.surf.normal(mid, x)
                            }
                        };
                        let turn = nrm(k - h).angle(&nrm(k + h));
                        if turn > 1e-7 {
                            eprintln!(
                                "    knot {} {k:.4} (x{m}): the normal turns {turn:.3e} rad across it",
                                if along_u { "u" } else { "v" }
                            );
                        }
                    }
                }
            }
        }
    }
    let o = Point3::new(0.0, 0.0, 15.0);
    let until: f64 = std::env::var("CADRS_UNTIL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let turn = |x: f64, y: f64, z: f64, to: f64| {
        RigidStep::turn(Axis::new(o, Vector3::new(x, y, z)), 0.0, to * until)
    };
    let poles = [
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(80.0, 0.0, 0.0),
        Vector3::new(120.0, 80.0, 60.0),
        Vector3::new(200.0, 80.0, 60.0),
    ];
    let motion = SolidMotion::rigid(vec![
        turn(1.0, 0.0, 0.0, 2.0 * PI),
        turn(0.0, 1.0, 0.0, PI),
        turn(0.0, 0.0, 1.0, PI / 2.0),
        RigidStep::glide(RigidStep::glide_part(&poles, 0.0, until)),
    ]);
    let t0 = std::time::Instant::now();
    match k.sweep_solid(b, &motion) {
        Ok(r) => {
            let s = r.bodies[0];
            eprintln!(
                "benchy: swept in {:?}, {} faces, volume {:.6}",
                t0.elapsed(),
                k.faces(s).unwrap().len(),
                k.mass_properties(s).unwrap().volume
            );
            if let Ok(out) = std::env::var("CADRS_SOLID_OUT") {
                std::fs::write(out, k.write_body(s).unwrap()).unwrap();
            }
            // (`CADRS_VERIFY=<n>`: the solid against the sweep's own definition at n points
            // each way: a point of the body at an instant is in the solid, and a point in
            // the solid is in the body at some instant.)
            if let Some(n) = std::env::var("CADRS_VERIFY")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
            {
                use nalgebra::Rotation3;
                let place = |t: f64| {
                    let u = until * t;
                    let r = Rotation3::from_axis_angle(&Vector3::z_axis(), PI / 2.0 * u)
                        * Rotation3::from_axis_angle(&Vector3::y_axis(), PI * u)
                        * Rotation3::from_axis_angle(&Vector3::x_axis(), 2.0 * PI * u);
                    let w = 1.0 - u;
                    let glide = poles[0] * (w * w * w)
                        + poles[1] * (3.0 * w * w * u)
                        + poles[2] * (3.0 * w * u * u)
                        + poles[3] * (u * u * u);
                    (r, glide)
                };
                let world = |q: &Point3<f64>, t: f64| {
                    let (r, g) = place(t);
                    o + r * (q - o) + g
                };
                let home = |x: &Point3<f64>, t: f64| {
                    let (r, g) = place(t);
                    o + r.inverse() * (x - g - o)
                };
                let mut seed = 0x2545F4914F6CDD1Du64;
                let mut rnd = move || {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed >> 11) as f64 / (1u64 << 53) as f64
                };
                let bb = k.bounding_box(b).unwrap();
                let size = (bb.max - bb.min).norm();
                let near = 1e-6 * size;
                let inside_body =
                    |q: &Point3<f64>| k.classify(b, *q, near).unwrap() != PointClass::Outside;
                let clock = std::time::Instant::now();
                // Each way: a point of the body at an instant must be in the solid.
                let (mut tried, mut out_of) = (0, 0);
                let mut worst: Option<(Point3<f64>, f64)> = None;
                for _ in 0..200 * n {
                    if tried == n {
                        break;
                    }
                    let q = Point3::new(
                        bb.min.x + (bb.max.x - bb.min.x) * rnd(),
                        bb.min.y + (bb.max.y - bb.min.y) * rnd(),
                        bb.min.z + (bb.max.z - bb.min.z) * rnd(),
                    );
                    if k.classify(b, q, near).unwrap() != PointClass::Inside {
                        continue;
                    }
                    tried += 1;
                    let t = rnd();
                    let x = world(&q, t);
                    if k.classify(s, x, near).unwrap() == PointClass::Outside {
                        out_of += 1;
                        worst.get_or_insert((x, t));
                    }
                }
                eprintln!(
                    "verify: {out_of} of {tried} points of the body at an instant are out of the solid{} ({:?})",
                    worst.map_or(String::new(), |(x, t)| format!(
                        ", the first {:.5} {:.5} {:.5} at t {t:.6}",
                        x.x, x.y, x.z
                    )),
                    clock.elapsed()
                );
                // The other: a point in the solid must be in the body at some instant.
                const SCAN: usize = 4096;
                // How far a point of the body's frame moves between two of the scan's instants, at most.
                let reach = (0..SCAN)
                    .map(|i| {
                        let (a, z) = (i as f64 / SCAN as f64, (i + 1) as f64 / SCAN as f64);
                        [bb.min, bb.max]
                            .iter()
                            .map(|c| (world(c, z) - world(c, a)).norm())
                            .fold(0.0, f64::max)
                    })
                    .fold(0.0, f64::max)
                    * 1.5
                    + 0.05 * size;
                let (mut tried, mut bare) = (0, 0);
                let mut first: Option<(Point3<f64>, f64)> = None;
                for _ in 0..2000 * n {
                    if tried == n {
                        break;
                    }
                    // (Beside the sweep: a point of the body's box at an instant, moved by
                    // up to the box's size.)
                    let q = Point3::new(
                        bb.min.x + (bb.max.x - bb.min.x) * rnd(),
                        bb.min.y + (bb.max.y - bb.min.y) * rnd(),
                        bb.min.z + (bb.max.z - bb.min.z) * rnd(),
                    );
                    let x = world(&q, rnd())
                        + Vector3::new(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5) * size;
                    if k.classify(s, x, near).unwrap() != PointClass::Inside {
                        continue;
                    }
                    tried += 1;
                    // How far out of the body's box x is at an instant.
                    let off = |t: f64| {
                        let q = home(&x, t);
                        (0..3)
                            .map(|a| (bb.min[a] - q[a]).max(q[a] - bb.max[a]).max(0.0))
                            .fold(0.0, f64::max)
                    };
                    let mut covered = false;
                    let mut least = f64::INFINITY;
                    'scan: for i in 0..=SCAN {
                        let t = i as f64 / SCAN as f64;
                        let d = off(t);
                        least = least.min(d);
                        if d > reach {
                            continue;
                        }
                        for j in -32..=32 {
                            let tt = (t + j as f64 / (64.0 * SCAN as f64)).clamp(0.0, 1.0);
                            if inside_body(&home(&x, tt)) {
                                covered = true;
                                break 'scan;
                            }
                        }
                    }
                    if !covered {
                        bare += 1;
                        first.get_or_insert((x, least));
                    }
                }
                eprintln!(
                    "verify: {bare} of {tried} points in the solid are in the body at no instant{} ({:?})",
                    first.map_or(String::new(), |(x, d)| format!(
                        ", the first {:.5} {:.5} {:.5}, {d:.3e} out of the body's box at its nearest",
                        x.x, x.y, x.z
                    )),
                    clock.elapsed()
                );
            }
        }
        Err(e) => eprintln!("benchy: refused in {:?}: {e:?}", t0.elapsed()),
    }
}

/// A ball swept by `CADRS_CASE`: `glide` along an S (the sweep papers' figure), `swing` a
/// quarter turn, `tight` a swing about a line through it (it covers its own contact).
#[test]
#[ignore = "scratch"]
fn ball_sweep() {
    use cadrs_kernel::Primitive;
    use nalgebra::{Point3, Vector3};
    let mut k = NativeKernel::new();
    let r = 3.0;
    let b = k
        .primitive(&match std::env::var("CADRS_POLES").as_deref() {
            // (Poles square to a flat motion stay in contact throughout: the special case.)
            Ok("z") => Primitive::ball(Point3::new(0.0, 0.0, 0.0), r),
            _ => Primitive::ball_about(Point3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 2.0, 3.0), r),
        })
        .unwrap()
        .bodies[0];
    // (As the papers' figures have it: the ball in four faces, none with a seam.)
    let pole = Axis::new(Point3::new(0.0, 0.0, 0.0), Vector3::new(1.0, 2.0, 3.0));
    let first = cadrs_kernel::Plane::through_axis(&pole);
    let second = cadrs_kernel::Plane::new(
        first.origin,
        first.x_dir.into_inner(),
        first.normal.cross(&first.x_dir),
    );
    let mut b = b;
    let shape = std::env::var("CADRS_SHAPE").unwrap_or("ball".into());
    if shape == "torus" {
        b = k
            .primitive(&Primitive::torus(
                Point3::new(3.0, 0.0, 2.0),
                Vector3::new(0.0, 0.0, 1.0),
                1.0,
                0.5,
            ))
            .unwrap()
            .bodies[0];
        // (Four faces with no seam: cut by the plane of its core circle and one through its axis.)
        for plane in [
            cadrs_kernel::Plane::new(
                Point3::new(3.0, 0.0, 2.0),
                Vector3::new(0.0, 0.0, 1.0),
                Vector3::new(1.0, 0.0, 0.0),
            ),
            cadrs_kernel::Plane::new(
                Point3::new(3.0, 0.0, 2.0),
                Vector3::new(0.0, 1.0, 0.0),
                Vector3::new(1.0, 0.0, 0.0),
            ),
        ]
        .into_iter()
        .filter(|_| std::env::var("CADRS_WHOLE").is_err())
        {
            let faces: Vec<_> = k.faces(b).unwrap().iter().map(|f| f.id).collect();
            match k.split_faces(b, &faces, &cadrs_kernel::SplitTool::Plane(plane)) {
                Ok(r) => b = r.bodies[0],
                Err(e) => eprintln!("torus: split refused: {e:?}"),
            }
            eprintln!(
                "torus: {} faces, {} edges",
                k.faces(b).unwrap().len(),
                k.edges(b).unwrap().len()
            );
        }
    } else if shape == "box" {
        b = k
            .primitive(&Primitive::block(
                Point3::new(-2.0, -1.5, -1.0),
                Point3::new(2.5, 1.0, 1.5),
            ))
            .unwrap()
            .bodies[0];
    } else if shape == "ell" {
        // (A block with a corner cut out along z: one hollow edge.)
        let block = k
            .primitive(&Primitive::block(
                Point3::new(-2.0, -1.5, -1.0),
                Point3::new(2.5, 1.0, 1.5),
            ))
            .unwrap()
            .bodies[0];
        let corner = k
            .primitive(&Primitive::block(
                Point3::new(0.5, -0.25, -2.0),
                Point3::new(3.0, 2.0, 2.0),
            ))
            .unwrap()
            .bodies[0];
        b = k
            .boolean(BoolOp::Subtract, block, &[corner])
            .unwrap()
            .bodies[0];
        eprintln!(
            "ell: {} faces, {} edges, volume {:.6}",
            k.faces(b).unwrap().len(),
            k.edges(b).unwrap().len(),
            k.mass_properties(b).unwrap().volume
        );
    } else if std::env::var("CADRS_POLES").is_err() {
        for plane in [first, second] {
            let faces: Vec<_> = k.faces(b).unwrap().iter().map(|f| f.id).collect();
            b = k
                .split_faces(b, &faces, &cadrs_kernel::SplitTool::Plane(plane))
                .unwrap()
                .bodies[0];
        }
        eprintln!("ball: {} faces", k.faces(b).unwrap().len());
    }
    let case = std::env::var("CADRS_CASE").unwrap_or("glide".into());
    let z = Vector3::new(0.0, 0.0, 1.0);
    let (motion, want) = match case.as_str() {
        "glide" => (
            SolidMotion::rigid(vec![RigidStep::glide([
                Vector3::new(0.0, 0.0, 0.0),
                Vector3::new(30.0, 0.0, 0.0),
                Vector3::new(10.0, 30.0, 0.0),
                Vector3::new(40.0, 30.0, 0.0),
            ])]),
            None,
        ),
        "swing" => {
            let big = 20.0;
            let a = std::f64::consts::FRAC_PI_2;
            (
                SolidMotion::rigid(vec![RigidStep::turn(
                    Axis::new(Point3::new(0.0, big, 0.0), z),
                    0.0,
                    a,
                )]),
                Some(
                    std::f64::consts::PI * r * r * big * a
                        + 4.0 / 3.0 * std::f64::consts::PI * r * r * r,
                ),
            )
        }
        // (`CADRS_AXIS=x,y`, `CADRS_ANGLE=<rad>`: a turn about z through that point.)
        "about" => {
            let at: Vec<f64> = std::env::var("CADRS_AXIS")
                .unwrap()
                .split(',')
                .map(|v| v.parse().unwrap())
                .collect();
            let angle: f64 = std::env::var("CADRS_ANGLE").unwrap().parse().unwrap();
            (
                SolidMotion::rigid(vec![RigidStep::turn(
                    Axis::new(Point3::new(at[0], at[1], 0.0), z),
                    0.0,
                    angle,
                )]),
                None,
            )
        }
        // (`CADRS_AXIS=x,y`, `CADRS_ANGLE=<rad>`, `CADRS_RISE=<mm>`: a screw about z through
        // that point.)
        "screw" => {
            let at: Vec<f64> = std::env::var("CADRS_AXIS")
                .unwrap()
                .split(',')
                .map(|v| v.parse().unwrap())
                .collect();
            let angle: f64 = std::env::var("CADRS_ANGLE").unwrap().parse().unwrap();
            let rise: f64 = std::env::var("CADRS_RISE").unwrap().parse().unwrap();
            (
                SolidMotion::rigid(vec![
                    RigidStep::turn(Axis::new(Point3::new(at[0], at[1], 0.0), z), 0.0, angle),
                    RigidStep::slide(Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.0, 0.0, rise)),
                ]),
                None,
            )
        }
        // (Its end overlaps its start.)
        "overlap" => (
            SolidMotion::rigid(vec![RigidStep::turn(
                Axis::new(Point3::new(0.0, 5.0, 0.0), z),
                0.0,
                5.9,
            )]),
            None,
        ),
        // (Each turn overlaps the last: the papers' capsule along a helix.)
        // (brep-bench's swept/tumbling-torus.)
        "tumble" => (
            SolidMotion::rigid(vec![
                RigidStep::turn(
                    Axis::new(Point3::new(2.0, 0.0, 0.0), z),
                    -(75f64.to_radians()) / 4.0,
                    75f64.to_radians() / 4.0,
                ),
                RigidStep::turn(
                    Axis::new(Point3::new(0.0, 0.5, 0.5), Vector3::new(1.0, 0.0, 0.0)),
                    75f64.to_radians(),
                    -(75f64.to_radians()),
                ),
            ]),
            None,
        ),
        "helix" => (
            SolidMotion::rigid(vec![
                RigidStep::turn(Axis::new(Point3::new(0.0, 8.0, 0.0), z), 0.0, 9.0),
                RigidStep::slide(Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.0, 0.0, 5.0)),
            ]),
            None,
        ),
        _ => (
            SolidMotion::rigid(vec![RigidStep::turn(
                Axis::new(Point3::new(0.0, 1.5, 0.0), z),
                0.0,
                2.0,
            )]),
            None,
        ),
    };
    let t0 = std::time::Instant::now();
    let s = k.sweep_solid(b, &motion).unwrap().bodies[0];
    eprintln!(
        "ball {case}: swept in {:?}, volume {:.6}, wanted {want:?}",
        t0.elapsed(),
        k.mass_properties(s).unwrap().volume
    );
    if let Ok(out) = std::env::var("CADRS_OUT") {
        std::fs::write(out, k.export_step(&[s]).unwrap()).unwrap();
    }
}

/// Two saved solids (`CADRS_A`, `CADRS_B`): each less the other, by volume and box.
#[test]
#[ignore]
fn diff_solids() {
    let mut k = NativeKernel::new();
    let a = k
        .read_body(&std::fs::read(std::env::var("CADRS_A").unwrap()).unwrap())
        .unwrap();
    let b = k
        .read_body(&std::fs::read(std::env::var("CADRS_B").unwrap()).unwrap())
        .unwrap();
    for (x, y, name) in [(a, b, "A less B"), (b, a, "B less A")] {
        let x2 = k.read_body(&k.write_body(x).unwrap()).unwrap();
        let y2 = k.read_body(&k.write_body(y).unwrap()).unwrap();
        match k.boolean(BoolOp::Subtract, x2, &[y2]) {
            Ok(r) => {
                for &d in &r.bodies {
                    let bb = k.bounding_box(d).unwrap();
                    eprintln!(
                        "{name}: volume {:.6}, box {:.3?}..{:.3?}, {} faces",
                        k.mass_properties(d).unwrap().volume,
                        bb.min,
                        bb.max,
                        k.faces(d).unwrap().len()
                    );
                }
                if r.bodies.is_empty() {
                    eprintln!("{name}: nothing");
                }
            }
            Err(e) => eprintln!("{name}: {e:?}"),
        }
    }
}

/// Two saved solids (`CADRS_A`, `CADRS_B`): their faces by area and centre, those of one
/// with no face of the other alike.
#[test]
#[ignore]
fn diff_faces() {
    let mut k = NativeKernel::new();
    let a = k
        .read_body(&std::fs::read(std::env::var("CADRS_A").unwrap()).unwrap())
        .unwrap();
    let b = k
        .read_body(&std::fs::read(std::env::var("CADRS_B").unwrap()).unwrap())
        .unwrap();
    let faces = |x| {
        let body = k.get(x).unwrap();
        (0..body.faces.len())
            .map(|f| cadrs_kernel::native::mass::face_area(body, f))
            .collect::<Vec<_>>()
    };
    let (fa, fb) = (faces(a), faces(b));
    for (name, xs, ys) in [("A", &fa, &fb), ("B", &fb, &fa)] {
        for (i, x) in xs.iter().enumerate() {
            let alike = ys
                .iter()
                .any(|y| (x.0 - y.0).abs() <= 1e-6 * x.0.max(1.0) && (x.1 - y.1).norm() <= 1e-4);
            if !alike {
                eprintln!("{name} face {i}: area {:.6}, centre {:.4?}", x.0, x.1);
            }
        }
    }
}

/// Points (`CADRS_POINTS`: `x,y,z;…`) of the tumbling benchy's sweep of `CADRS_BODY`: the
/// instants (of 20000) the body holds each, and where saved solids (`CADRS_A`, `CADRS_B`)
/// put it.
#[test]
#[ignore]
fn probe_sweep() {
    use nalgebra::{Point3, Rotation3, Vector3};
    use std::f64::consts::PI;
    let mut k = NativeKernel::new();
    let b = k
        .read_body(&std::fs::read(std::env::var("CADRS_BODY").unwrap()).unwrap())
        .unwrap();
    let solids: Vec<(String, BodyId)> = ["CADRS_A", "CADRS_B"]
        .iter()
        .filter_map(|v| {
            let path = std::env::var(v).ok()?;
            Some((
                v.to_string(),
                k.read_body(&std::fs::read(path).unwrap()).unwrap(),
            ))
        })
        .collect();
    let o = Point3::new(0.0, 0.0, 15.0);
    let poles = [
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(80.0, 0.0, 0.0),
        Vector3::new(120.0, 80.0, 60.0),
        Vector3::new(200.0, 80.0, 60.0),
    ];
    let home = |x: &Point3<f64>, u: f64| {
        let r = Rotation3::from_axis_angle(&Vector3::z_axis(), PI / 2.0 * u)
            * Rotation3::from_axis_angle(&Vector3::y_axis(), PI * u)
            * Rotation3::from_axis_angle(&Vector3::x_axis(), 2.0 * PI * u);
        let w = 1.0 - u;
        let g = poles[0] * (w * w * w)
            + poles[1] * (3.0 * w * w * u)
            + poles[2] * (3.0 * w * u * u)
            + poles[3] * (u * u * u);
        o + r.inverse() * (x - g - o)
    };
    let pts = std::env::var("CADRS_POINTS").unwrap();
    for p in pts.split(';').filter(|p| !p.is_empty()) {
        let c: Vec<f64> = p.split(',').map(|x| x.trim().parse().unwrap()).collect();
        let x = Point3::new(c[0], c[1], c[2]);
        let n = 20000;
        let held: Vec<f64> = (0..=n)
            .map(|i| i as f64 / n as f64)
            .filter(|&u| k.classify(b, home(&x, u), 1e-9).unwrap() == PointClass::Inside)
            .collect();
        let solid: Vec<String> = solids
            .iter()
            .map(|(name, s)| format!("{name} {:?}", k.classify(*s, x, 1e-9).unwrap()))
            .collect();
        eprintln!(
            "point {x:.4?}: held at {} instants {:?}; {solid:?}",
            held.len(),
            held.first().zip(held.last())
        );
    }
}
