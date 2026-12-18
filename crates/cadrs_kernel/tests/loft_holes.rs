//! Lofts through sections with holes: each hole runs on to the one in its place in the next
//! section, whatever order the sections list them in (they were matched in their order, and
//! crossed).

use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use std::f64::consts::PI;

type Hole = ([f64; 2], f64);

/// The volume of the solid loft through `sections`: sound.
fn loft(k: &mut NativeKernel, sections: Vec<LoftSection>) -> f64 {
    let out = k
        .loft_with(&LoftSpec {
            body: BodyKind::Solid,
            sections,
            start: LoftEnd::default(),
            end: LoftEnd::default(),
            source: 0,
        })
        .unwrap()
        .bodies[0];
    let problems = k.get(out).unwrap().check();
    assert!(problems.is_empty(), "{problems:?}");
    k.mass_properties(out).unwrap().volume
}

/// The volume of the loft through sections 4 apart, each a square about its centre, `half` its
/// side, less its holes (centre, radius): sound.
fn volume(sections: &[(f64, &[Hole])]) -> f64 {
    let sections = sections
        .iter()
        .enumerate()
        .map(|(i, &(half, holes))| {
            LoftSection::Profile(Profile::with_holes(
                Plane::xy(4.0 * i as f64),
                Loop::rectangle(-half, -half, half, half),
                holes.iter().map(|&(c, r)| Loop::circle(c, r)).collect(),
            ))
        })
        .collect();
    loft(&mut NativeKernel::new(), sections)
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-6 * want, "{got}, want {want}");
}

#[test]
fn holes_listed_in_another_order_run_straight_up() {
    let (a, b) = (([-6.0, 0.0], 3.0), ([6.0, 0.0], 3.0));
    let got = volume(&[(12.0, &[a, b]), (12.0, &[b, a]), (12.0, &[a, b])]);
    close(got, 8.0 * (24.0 * 24.0 - 2.0 * PI * 9.0));
}

/// Scaled by 0.2 about a point: the small section's holes lie nearer the large one's middle than
/// any of its holes, each still the one in its place. Every hole and the square are frusta.
#[test]
fn holes_of_a_scaled_section_are_matched_by_their_place_in_it() {
    let at = [[-8.0, -8.0], [-1.0, -8.0], [6.0, 5.0]];
    let large = at.map(|c| (c, 2.0));
    let small = [at[2], at[0], at[1]].map(|c| (c.map(|x| 0.2 * x), 0.4));
    let frustum = 4.0 * (1.0 + 0.2 + 0.04) / 3.0;
    close(
        volume(&[(12.0, &large), (2.4, &small)]),
        frustum * (24.0 * 24.0 - 3.0 * PI * 4.0),
    );
}

/// A circle to one a fifth its size, or its own, shifted any way: an oblique cone's frustum or
/// a cylinder sheared, the volume of the upright one. (The circles' starts were lined up across
/// the leaning axis, and the side twisted: up to 3% short.)
#[test]
fn a_loft_between_shifted_circles_is_not_twisted() {
    for shift in [[6.4, 6.4], [0.8, 6.4], [-4.8, -4.0], [6.4, 0.0]] {
        for r in [0.4, 2.0] {
            let mut k = NativeKernel::new();
            let section = |z: f64, c: [f64; 2], r: f64| {
                LoftSection::Profile(Profile::with_holes(
                    Plane::xy(z),
                    Loop::circle(c, r),
                    vec![],
                ))
            };
            let sections = vec![section(0.0, [0.0, 0.0], 2.0), section(4.0, shift, r)];
            close(
                loft(&mut k, sections),
                PI * 4.0 * (4.0 + 2.0 * r + r * r) / 3.0,
            );
        }
    }
}
