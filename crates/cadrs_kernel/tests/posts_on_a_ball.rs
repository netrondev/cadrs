//! A square post standing on a ball, one wall's foot rounded (brep-conformance
//! `fillets/posts-on-a-ball`): the round between the wall and the sphere is turned about the axis
//! square to the wall, run on past the wall's ends and cut there by the side faces' planes.

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point3, Vector3};

fn one(r: OpResult) -> BodyId {
    assert_eq!(r.bodies.len(), 1, "one body");
    r.bodies[0]
}

/// The ball of radius `big` about the origin united with the post from `lo` up `size`, its wall
/// x = lo.x rounded `r` at its foot through `at`; the result's volume and area.
fn foot(big: f64, lo: [f64; 3], size: [f64; 3], at: [f64; 3], r: f64) -> (f64, f64) {
    feet(big, lo, size, &[at], r)
}

/// [`foot`] with the feet through each of `at` rounded in one call.
fn feet(big: f64, lo: [f64; 3], size: [f64; 3], at: &[[f64; 3]], r: f64) -> (f64, f64) {
    let mut k = NativeKernel::new();
    let ball = one(k
        .primitive(&Primitive::Sphere {
            center: Point3::origin(),
            radius: big,
            axis: Vector3::z_axis(),
            seam: Vector3::x_axis(),
        })
        .unwrap());
    let hi = [lo[0] + size[0], lo[1] + size[1], lo[2] + size[2]];
    let post = one(k
        .primitive(&Primitive::Box {
            min: lo.into(),
            max: hi.into(),
        })
        .unwrap());
    let b = one(k.boolean(BoolOp::Union, ball, &[post]).unwrap());
    let body = k.get(b).unwrap();
    let edges: Vec<EdgeId> = at
        .iter()
        .map(|&at| {
            let p = Point3::from(at);
            let e = (0..body.edges.len())
                .find(|&e| {
                    let ed = &body.edges[e];
                    let t = ed.curve.closest(&p, ed.t[0], ed.t[1]);
                    (ed.curve.point(t) - p).norm() < 1e-7
                })
                .expect("no edge there");
            EdgeId(e as u64)
        })
        .collect();
    let out = one(k.fillet(b, &edges, r).unwrap());
    let issues = k.get(out).unwrap().check();
    assert!(issues.is_empty(), "{issues:?}");
    let m = k.mass_properties(out).unwrap();
    if std::env::var_os("POST_DUMP").is_some() {
        let body = k.get(out).unwrap();
        for (i, f) in body.faces.iter().enumerate() {
            let kind = format!("{:?}", f.surf);
            println!(
                "face {i} {}",
                &kind[..kind.find([' ', '(', '{']).unwrap_or(kind.len()).min(60)]
            );
            for l in &f.loops {
                for c in l {
                    let e = &body.edges[c.edge];
                    let kd = format!("{:?}", e.curve);
                    let (a, z) = (e.point(e.t[0]), e.point(e.t[1]));
                    println!(
                        "    e{} {} tol={:.1e} ({:.4},{:.4},{:.4})->({:.4},{:.4},{:.4})",
                        c.edge,
                        &kd[..kd.find([' ', '(', '{']).unwrap_or(kd.len())],
                        e.tol,
                        a.x,
                        a.y,
                        a.z,
                        z.x,
                        z.y,
                        z.z
                    );
                }
            }
        }
    }
    (m.volume, m.surface_area)
}

fn close(what: &str, got: f64, want: f64, rel: f64) {
    assert!(
        (got - want).abs() <= rel * want,
        "{what} {got} vs {want} ({:.1e} off)",
        got - want
    );
}

/// The wall 10⁻⁶ beside the pole, the pole off its end.
#[test]
fn foot_round_beside_the_pole() {
    let (v, a) = foot(
        7.503876907256833,
        [1e-6, 0.12076589717262709, 2.2511630721770497],
        [2.622067566058375, 2.6220675660583748, 8.532074536307777],
        [1e-6, 1.4317996802018147, 7.366011017846454],
        0.3066148835141698,
    );
    close("volume", v, 1794.809651345, 1e-7);
    close("area", a, 745.775910662, 1e-7);
}

/// The wall 0.01 from the pole, the pole beside it.
#[test]
fn foot_round_over_the_pole() {
    let (v, a) = foot(
        8.861967121324453,
        [0.01, -1.3580399343925484, 2.658590136397336],
        [3.5154869282741874, 3.5154869282741874, 9.044528273268625],
        [0.01, 0.39970352974454526, 8.852942920167584],
        0.4109019849099327,
    );
    close("volume", v, 2954.334840673, 1e-7);
    close("area", a, 1031.964674055, 1e-7);
}

/// Two walls beside each other rounded alike: the ball rolls round the post's corner edge
/// between them.
#[test]
fn feet_round_a_corner() {
    let (v, a) = feet(
        5.030689399937631,
        [-0.788732987802348, -0.3736646513707985, 1.5092068199812894],
        [1.5498997988706704, 1.5498997988706704, 7.35696414510028],
        &[
            [-0.788732987802348, 0.40128524806453675, 4.952242548813922],
            [
                -0.013783088367012808,
                -0.3736646513707985,
                5.016773922894657,
            ],
        ],
        0.18734470685483268,
    );
    close("volume", v, 542.665529583, 1e-7);
    close("area", a, 342.210233054, 1e-7);
}
