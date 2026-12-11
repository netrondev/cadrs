//! A part of the bench's boat tumbled by a share of the bench's motion, for
//! `tools/sweep_ladder.sh`.
use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point3, Vector3};
use std::f64::consts::PI;

/// `CADRS_BODY=<file>` (a body as the bench's runner writes it, `BENCHY_STAGE=<part>
/// BREP_BODY=<file>`) swept by the first `CADRS_UNTIL` (0 to 1, default 1) of
/// `swept/tumbling-benchy`'s motion; `CADRS_SOLID_OUT=<file>` keeps the solid.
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
    let until: f64 = std::env::var("CADRS_UNTIL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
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
                "part: swept in {:?}, {} faces, volume {:.6}",
                t0.elapsed(),
                k.faces(s).unwrap().len(),
                k.mass_properties(s).unwrap().volume
            );
            if let Ok(out) = std::env::var("CADRS_SOLID_OUT") {
                std::fs::write(out, k.write_body(s).unwrap()).unwrap();
            }
        }
        Err(e) => eprintln!("part: refused in {:?}: {e:?}", t0.elapsed()),
    }
}
