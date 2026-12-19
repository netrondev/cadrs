//! The client's half of cadrt's protocol, against `fake_cadrt.py`: the words it writes for each
//! request, and what it makes of each reply.

use std::process::Command;

use cadrs_kernel::cadrt::CadrtKernel;
use cadrs_kernel::{BodyId, BoolOp, ChamferSpec, EdgeId, Kernel, KernelError, Primitive, SurfaceKind};
use nalgebra::{Point3, Vector3};

fn hex(x: f64) -> String {
    format!("{:x}", x.to_bits())
}

/// A session on the fake program, and the file its requests are written to.
fn session(name: &str, version: &str) -> (CadrtKernel, std::path::PathBuf) {
    let log = std::env::temp_dir().join(format!("cadrt-client-{name}-{}.log", std::process::id()));
    let _ = std::fs::remove_file(&log);
    let mut fake = Command::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake_cadrt.py"));
    fake.env("FAKE_LOG", &log).env("FAKE_VERSION", version);
    (CadrtKernel::with_command(fake), log)
}

fn requests(log: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(log).unwrap().lines().map(str::to_string).collect()
}

#[test]
fn a_box_is_sent_with_its_corner_frame_and_sizes_bit_for_bit() {
    let (mut k, log) = session("box", "1");
    let r = k.primitive(&Primitive::Box { min: Point3::new(0.1, -2.0, 3.0), max: Point3::new(1.0, 2.0, 7.5) }).unwrap();
    assert_eq!(r.bodies, vec![BodyId(7)]);
    let words: Vec<String> = [0.1, -2.0, 3.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0 - 0.1, 2.0 - -2.0, 7.5 - 3.0]
        .iter()
        .map(|&x| hex(x))
        .collect();
    assert_eq!(requests(&log), vec!["hello".to_string(), format!("block {}", words.join(" "))]);
}

#[test]
fn a_subtraction_names_the_target_then_the_tools() {
    let (mut k, log) = session("cut", "1");
    k.boolean(BoolOp::Subtract, BodyId(3), &[BodyId(4), BodyId(5)]).unwrap();
    k.boolean(BoolOp::Union, BodyId(3), &[BodyId(4)]).unwrap();
    assert_eq!(requests(&log)[1..], ["cut 3 2 4 5".to_string(), "join 2 3 4".to_string()]);
}

#[test]
fn mass_bounds_faces_and_edges_are_read_back_exactly() {
    let (k, _) = session("read", "1");
    let m = k.mass_properties(BodyId(7)).unwrap();
    assert_eq!((m.surface_area, m.volume), (52.0, 24.0));
    assert_eq!(m.center_of_mass, Point3::new(1.0, 1.5, 2.0));
    assert_eq!(m.inertia[(1, 2)], 5.0);
    let b = k.bounding_box(BodyId(7)).unwrap();
    assert_eq!((b.min, b.max), (Point3::origin(), Point3::new(2.0, 3.0, 4.0)));
    let f = k.faces(BodyId(7)).unwrap();
    assert_eq!(f.len(), 1);
    assert_eq!((f[0].kind, f[0].area), (SurfaceKind::Plane, 6.0));
    assert_eq!(f[0].plane.unwrap().normal.into_inner(), -Vector3::z());
    assert_eq!(f[0].center, Point3::new(1.0, 1.5, 0.0));
    let e = k.edges(BodyId(7)).unwrap();
    assert_eq!(e[0].faces, [Some(cadrs_kernel::FaceId(0)), Some(cadrs_kernel::FaceId(3))]);
    assert_eq!((e[0].length, e[0].mid), (2.0, Point3::new(1.0, 0.0, 0.0)));
}

#[test]
fn a_chamfer_puts_its_first_width_on_the_edges_first_face() {
    let (mut k, log) = session("chamfer", "1");
    k.chamfer(BodyId(7), &[EdgeId(0)], ChamferSpec::TwoDistances(1.0, 2.0)).unwrap();
    let (a, b) = (hex(1.0), hex(2.0));
    assert_eq!(requests(&log).last().unwrap(), &format!("chamfer 7 1 1 0 0 {a} {b} {a} {b}"));
}

#[test]
fn refusals_keep_their_kind() {
    let (mut k, _) = session("refusals", "1");
    assert_eq!(
        k.fillet(BodyId(7), &[EdgeId(0)], 1.0),
        Err(KernelError::OperationFailed("a ball of that radius finds nowhere to roll".to_string()))
    );
    assert_eq!(k.tessellate(BodyId(7), Default::default()), Err(KernelError::Unsupported("tessellation")));
}

#[test]
fn another_protocol_version_is_reported_by_every_operation() {
    let (k, _) = session("version", "2");
    match k.mass_properties(BodyId(0)) {
        Err(KernelError::OperationFailed(why)) => assert!(why.contains("cadrt 2"), "{why}"),
        other => panic!("{other:?}"),
    }
}
