//! A short side whose two ends are both rounded, one call after the other, the rounds reaching
//! past each other along it: where the second round's ball can't roll on the first, it keeps its
//! radius and the two meet in a crease, whichever came first. (Brep-conformance's
//! `fillets/onto-an-earlier-round`.) Every volume is worked by hand from the section.

use std::f64::consts::PI;

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::Point3;

/// A round of radius `r` at an end of the side: how far along the side it starts (`t`), for
/// sides meeting at `angle`.
fn reach(r: f64, angle: f64) -> f64 {
    r / (angle / 2.0).tan()
}

/// The section two rounds take from (or fill at) the corners, `angle` each, of a side `len` long:
/// each one's corner, less what both take, which is under the lower of the two arcs.
fn section(len: f64, angle: f64, [ra, rb]: [f64; 2]) -> f64 {
    let corner = |r: f64| r * reach(r, angle) - r * r * (PI - angle) / 2.0;
    // An arc's height over the side `s` past its contact, and the area under it.
    let height = |r: f64, s: f64| r - (r * r - s * s).sqrt();
    let under =
        |r: f64, s: f64| r * s - (s * (r * r - s * s).sqrt() + r * r * (s / r).asin()) / 2.0;
    let (a, b) = (reach(ra, angle), len - reach(rb, angle));
    assert!(a > b, "the rounds overlap");
    // Where the arcs cross.
    let (mut lo, mut hi) = (b, a);
    for _ in 0..80 {
        let x = (lo + hi) / 2.0;
        if height(rb, x - b) < height(ra, a - x) {
            lo = x;
        } else {
            hi = x;
        }
    }
    corner(ra) + corner(rb) - under(rb, lo - b) - under(ra, a - lo)
}

/// The edge of `body` through `p`, if one's middle is there.
fn edge_at(k: &NativeKernel, body: BodyId, p: Point3<f64>) -> EdgeId {
    let edges = k.edges(body).unwrap();
    edges.iter().find(|e| (e.mid - p).norm() < 1e-6).unwrap().id
}

/// The volume rounding the upright edges at both ends of a side `len` long adds to a prism `h`
/// tall, or to a block with the prism's outline as a pocket: the side's neighbours at `angle` to
/// it, the ends rounded `r` each, the second end first where `swapped`.
fn rounded(len: f64, angle: f64, r: [f64; 2], pocket: bool, swapped: bool) -> f64 {
    let (h, far) = (5.0, 5.0 * len);
    let out = -far / angle.tan();
    let outline = Loop::polygon(&[[0.0, 0.0], [len, 0.0], [len + out, far], [-out, far]]);
    let profile = if pocket {
        let block = Loop::rectangle(-out - 4.0, -4.0, len + out + 4.0, far + 4.0);
        Profile::with_holes(Plane::xy(0.0), block, vec![outline])
    } else {
        Profile::with_holes(Plane::xy(0.0), outline, vec![])
    };
    let mut k = NativeKernel::new();
    let mut body = k.extrude(&profile, Extent::Blind(h)).unwrap().bodies[0];
    let before = k.mass_properties(body).unwrap().volume;
    let mut ends = [(0.0, r[0]), (len, r[1])];
    if swapped {
        ends.reverse();
    }
    for (x, r) in ends {
        let edge = edge_at(&k, body, Point3::new(x, 0.0, h / 2.0));
        body = k.fillet(body, &[edge], r).unwrap().bodies[0];
    }
    assert_eq!(k.get(body).unwrap().check(), Vec::<String>::new());
    (k.mass_properties(body).unwrap().volume - before) / h
}

#[test]
fn rounds_at_both_ends_of_a_short_side_meet_in_a_crease() {
    let (square, leaning) = (PI / 2.0, 2.0 * PI / 3.0);
    // (No ball of the second radius fits on the first round in either order.)
    for (len, angle, r) in [
        (2.5, square, [2.0, 2.0]),
        (2.5, square, [1.4, 1.4]),
        (2.15, square, [1.77, 1.66]),
        (2.5, leaning, [3.6, 3.6]),
        (2.55, leaning, [3.54, 3.8]),
    ] {
        let area = section(len, angle, r);
        for (pocket, swapped) in [(false, false), (false, true), (true, false), (true, true)] {
            let got = rounded(len, angle, r, pocket, swapped);
            let want = if pocket { area } else { -area };
            assert!(
                (got - want).abs() < 1e-6,
                "{len} {r:?} pocket {pocket} swapped {swapped}: {got}, not {want}"
            );
        }
    }
}

/// A larger round than the one it reaches: no ball of its radius rolls on that one, and the far
/// wall isn't its to run to.
#[test]
fn a_round_reaching_a_smaller_one_is_trimmed_by_it() {
    for (len, angle, r) in [
        (2.655, PI / 2.0, [1.03, 2.02]),
        (2.44, PI / 2.0, [0.82, 1.92]),
        (2.3, 2.0 * PI / 3.0, [0.56, 3.58]),
    ] {
        let area = section(len, angle, r);
        assert!((rounded(len, angle, r, false, false) + area).abs() < 1e-6);
        assert!((rounded(len, angle, r, true, false) - area).abs() < 1e-6);
    }
}

/// The same on a disc 2.5 thick, both its rims rounded 2.
#[test]
fn rounds_on_both_rims_of_a_thin_disc_meet_in_a_crease() {
    let (radius, h, r) = (10.0, 2.5, 2.0);
    let mut k = NativeKernel::new();
    let disc = Profile::with_holes(Plane::xy(0.0), Loop::circle([0.0, 0.0], radius), vec![]);
    let mut body = k.extrude(&disc, Extent::Blind(h)).unwrap().bodies[0];
    for z in [0.0, h] {
        let edges = k.edges(body).unwrap();
        let rim = edges
            .iter()
            .find(|e| (e.mid.z - z).abs() < 1e-9 && (e.length - 2.0 * PI * radius).abs() < 1e-6)
            .unwrap()
            .id;
        body = k.fillet(body, &[rim], r).unwrap().bodies[0];
    }
    assert_eq!(k.get(body).unwrap().check(), Vec::<String>::new());
    // Two halves, each the discs from its face, under the torus, to the middle: radius
    // a + √(r² − s²) at s from the torus's middle, a = radius − r.
    let a = radius - r;
    let over = |s: f64| {
        let w = (r * r - s * s).sqrt();
        a * a * s + a * (s * w + r * r * (s / r).asin()) + r * r * s - s * s * s / 3.0
    };
    let want = 2.0 * PI * (over(r) - over(r - h / 2.0));
    let got = k.mass_properties(body).unwrap().volume;
    assert!((got - want).abs() < 1e-5, "{got}, not {want}");
}
