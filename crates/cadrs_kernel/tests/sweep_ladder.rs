//! A part of the bench's boat tumbled by a share of the bench's motion, for
//! `tools/sweep_ladder.sh`.
use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point3, Vector3};
use std::f64::consts::PI;

/// `CADRS_UNTIL`: the share of the motion to sweep by (0 to 1, default 1).
pub fn until() -> f64 {
    std::env::var("CADRS_UNTIL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0)
}

/// The first `until` of `swept/tumbling-benchy`'s motion: turns about (0, 0, 15) while gliding.
pub fn tumble(until: f64) -> SolidMotion {
    let o = Point3::new(0.0, 0.0, 15.0);
    let turn = |x: f64, y: f64, z: f64, to: f64| {
        RigidStep::turn(Axis::new(o, Vector3::new(x, y, z)), 0.0, to * until)
    };
    let poles = [
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(80.0, 0.0, 0.0),
        Vector3::new(120.0, 80.0, 60.0),
        Vector3::new(200.0, 80.0, 60.0),
    ];
    SolidMotion::rigid(vec![
        turn(1.0, 0.0, 0.0, 2.0 * PI),
        turn(0.0, 1.0, 0.0, PI),
        turn(0.0, 0.0, 1.0, PI / 2.0),
        RigidStep::glide(RigidStep::glide_part(&poles, 0.0, until)),
    ])
}

/// `CADRS_BAND=<mm>`: the sweep by a grid of that step first ([`NativeKernel::sweep_band`]),
/// its counts, volume and time printed; `CADRS_BAND_OUT=<file>` keeps its triangles (STL).
/// Returns it.
pub fn banded(k: &NativeKernel, body: BodyId, motion: &SolidMotion) -> Option<SweptBand> {
    let cell: f64 = std::env::var("CADRS_BAND").ok()?.parse().ok()?;
    let t0 = std::time::Instant::now();
    let band = match k.sweep_band(body, motion, cell) {
        Ok(band) => band,
        Err(e) => {
            eprintln!("band: refused in {:?}: {e:?}", t0.elapsed());
            return None;
        }
    };
    eprintln!(
        "band: cell {cell}, {} cells, {} corners ({} off their neighbour's dip), {} distances asked, {} triangles, area {:.3}, volume {:.6}, in {:?}",
        band.cells.len(),
        band.corners(),
        band.lowered,
        band.asked,
        band.triangles.len(),
        band.area,
        band.volume,
        t0.elapsed()
    );
    if let Ok(out) = std::env::var("CADRS_BAND_OUT") {
        let mut stl = vec![0u8; 80];
        stl.extend((band.triangles.len() as u32).to_le_bytes());
        for t in &band.triangles {
            let n = (t[1] - t[0]).cross(&(t[2] - t[0])).normalize();
            for x in n.iter().chain(t.iter().flat_map(|p| p.iter())) {
                stl.extend((*x as f32).to_le_bytes());
            }
            stl.extend([0u8; 2]);
        }
        std::fs::write(out, stl).unwrap();
    }
    Some(band)
}

/// `CADRS_BODY=<file>` (a body as the bench's runner writes it, `BENCHY_STAGE=<part>
/// BREP_BODY=<file>`) swept by the first `CADRS_UNTIL` (0 to 1, default 1) of
/// `swept/tumbling-benchy`'s motion; `CADRS_SOLID_OUT=<file>` keeps the solid,
/// `CADRS_STEP_OUT=<file>` its STEP; `CADRS_WITNESSES=<n>` checks it at points ([`witnessed`]);
/// `CADRS_BAND=<mm>` sweeps it by a grid first ([`banded`]), `CADRS_BAND_ONLY=1` only so.
#[test]
#[ignore = "a debugging aid: tools/sweep_ladder.sh runs it"]
fn part() {
    let mut k = NativeKernel::new();
    let b = k
        .read_body(&std::fs::read(std::env::var("CADRS_BODY").unwrap()).unwrap())
        .unwrap();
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
            if let Ok(out) = std::env::var("CADRS_SOLID_OUT") {
                std::fs::write(out, k.write_body(s).unwrap()).unwrap();
            }
            if let Ok(out) = std::env::var("CADRS_STEP_OUT") {
                std::fs::write(out, k.export_step(&[s]).unwrap()).unwrap();
            }
        }
        Err(e) => eprintln!("part: refused in {:?}: {e:?}", t0.elapsed()),
    }
}

/// How many witnesses `CADRS_WITNESSES` asks for (default none).
pub fn witnesses() -> usize {
    std::env::var("CADRS_WITNESSES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// `solid` against where `body` goes under `motion`, at `n` points of the solid's box and
/// as many of the body's own: a point is in the sweep when the body, at some instant, holds
/// it. Returns the points the solid lacks (the body passes through them) and the points it
/// fills that the body never reaches, and prints the count of each.
///
/// The instants are those of a walk in steps of `STEP` mm of the point's way through the
/// body's frame, so a point the body holds for less than that is taken for unreached: the
/// second list is looked at again in steps sixteen times finer.
pub fn witnessed(
    k: &NativeKernel,
    body: BodyId,
    solid: BodyId,
    motion: &SolidMotion,
    n: usize,
) -> (Vec<Point3<f64>>, Vec<Point3<f64>>) {
    /// The walk's step through the body's frame, mm.
    const STEP: f64 = 0.1;
    /// How near a face counts as on it, for the solid and for the body.
    const ON: f64 = 1e-6;
    let (of_solid, of_body) = (
        k.bounding_box(solid).unwrap(),
        k.bounding_box(body).unwrap(),
    );
    // (A fixed sequence: the same points every run.)
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut unit = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut within = |b: &Aabb| {
        Point3::new(
            b.min.x + (b.max.x - b.min.x) * unit(),
            b.min.y + (b.max.y - b.min.y) * unit(),
            b.min.z + (b.max.z - b.min.z) * unit(),
        )
    };
    let points: Vec<Point3<f64>> = (0..2 * n)
        .map(|i| within(if i < n { &of_solid } else { &of_body }))
        .collect();
    let filled = k.classify_many(solid, &points, ON).unwrap();
    // How fast a point of the solid's box moves through the body's frame, at most: by the
    // places a thousandth of the motion apart.
    let place = |t: f64| motion.place_at(t).unwrap();
    let far = (of_solid.max - of_solid.min).norm() + of_solid.min.coords.norm();
    let reach = (0..1000)
        .map(|i| {
            let ((ra, da), (rz, dz)) = (place(i as f64 / 1000.0), place((i + 1) as f64 / 1000.0));
            ((rz - ra).norm() * far + (dz - da).norm()) * 1000.0
        })
        .fold(0.0, f64::max);
    let reached = |x: &Point3<f64>, step: f64| {
        let instants = (reach / step).ceil().max(1.0) as usize;
        (0..=instants).any(|i| {
            let (r, d) = place(i as f64 / instants as f64);
            let y = Point3::from(r.transpose() * (x.coords - d));
            (0..3).all(|a| y[a] > of_body.min[a] && y[a] < of_body.max[a])
                && k.classify(body, y, ON).unwrap() == PointClass::Inside
        })
    };
    let (mut lacks, mut over) = (Vec::new(), Vec::new());
    for (x, class) in points.iter().zip(&filled) {
        match class {
            PointClass::OnBoundary => {}
            PointClass::Outside => {
                if reached(x, STEP) {
                    lacks.push(*x);
                }
            }
            PointClass::Inside => {
                if !reached(x, STEP) && !reached(x, STEP / 16.0) {
                    over.push(*x);
                }
            }
        }
    }
    eprintln!(
        "witnesses: {} points, {} within the solid; {} the body passes through lie outside it, {} within it the body never reaches",
        points.len(),
        filled.iter().filter(|c| **c == PointClass::Inside).count(),
        lacks.len(),
        over.len()
    );
    for (what, list) in [("outside", &lacks), ("unreached", &over)] {
        for x in list.iter().take(8) {
            eprintln!("  {what}: [{:.4}, {:.4}, {:.4}]", x.x, x.y, x.z);
        }
    }
    (lacks, over)
}
