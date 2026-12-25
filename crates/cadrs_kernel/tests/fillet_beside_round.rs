//! Fillets of the edges of a face one of which is an earlier round's: the round runs into the face
//! smoothly there, which marks no corner, and picking that edge too changes nothing, also where
//! the new radius is the round's own.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use cadrs_kernel::native::kernel::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point2, Point3};

const SIZE: [f64; 3] = [60.0, 40.0, 20.0];
const ROUND: f64 = 5.0;

fn edge_at(k: &NativeKernel, b: BodyId, p: [f64; 3]) -> EdgeId {
    let p = Point3::from(p);
    k.edges(b)
        .unwrap()
        .into_iter()
        .min_by(|x, y| (x.mid - p).norm().total_cmp(&(y.mid - p).norm()))
        .unwrap()
        .id
}

fn volume(k: &NativeKernel, b: BodyId) -> f64 {
    assert!(k.get(b).unwrap().check().is_empty());
    k.mass_properties(b).unwrap().volume
}

/// The box with its top front edge rounded.
fn rounded(k: &mut NativeKernel) -> BodyId {
    let [x, y, z] = SIZE;
    let at = |i: usize| [[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]][i % 4];
    let outer = Loop {
        curves: (0..4)
            .map(|i| Curve2::Line {
                a: Point2::from(at(i)),
                b: Point2::from(at(i + 1)),
                source: None,
            })
            .collect(),
    };
    let region = Region {
        outer,
        holes: vec![],
        source: None,
    };
    let b = k
        .extrude(&Profile::new(Plane::top(), vec![region]), Extent::Blind(z))
        .unwrap()
        .bodies[0];
    let e = edge_at(k, b, [x / 2.0, 0.0, z]);
    k.fillet(b, &[e], ROUND).unwrap().bodies[0]
}

#[test]
fn a_smooth_edge_picked_too_changes_nothing() {
    let [x, y, z] = SIZE;
    for r in [3.0, ROUND, 6.0] {
        let mut k = NativeKernel::new();
        let b = rounded(&mut k);
        let mid = (y + ROUND) / 2.0;
        let sharp = [[0.0, mid, z], [x, mid, z], [x / 2.0, y, z]].map(|p| edge_at(&k, b, p));
        let smooth = edge_at(&k, b, [x / 2.0, ROUND, z]);
        for edges in [&sharp[..1], &sharp[..2], &sharp[..]] {
            let with: Vec<EdgeId> = edges.iter().copied().chain([smooth]).collect();
            let without = k.fillet(b, edges, r).unwrap().bodies[0];
            let with = k.fillet(b, &with, r).unwrap().bodies[0];
            let (a, c) = (volume(&k, without), volume(&k, with));
            assert!((a - c).abs() < 1e-6 * a, "R{r}: {a} without, {c} with it");
        }
        // Only that edge: there is nothing to round.
        assert!(matches!(
            k.fillet(b, &[smooth], r),
            Err(KernelError::TangentFaces { .. })
        ));
    }
}

/// One side's edge at the round's own radius: it runs on round the round's end and down the
/// upright edge. What goes is the section's corner, (1 − π/4)·r², along the two straight pieces
/// and, its centroid r·(10 − 3π)/(12 − 3π) in from the rim, a quarter turn about the round's axis.
#[test]
fn a_side_at_the_rounds_own_radius() {
    let [_, y, z] = SIZE;
    let mut k = NativeKernel::new();
    let b = rounded(&mut k);
    let before = volume(&k, b);
    let side = edge_at(&k, b, [0.0, (y + ROUND) / 2.0, z]);
    let smooth = edge_at(&k, b, [SIZE[0] / 2.0, ROUND, z]);
    let after = k.fillet(b, &[side, smooth], ROUND).unwrap().bodies[0];
    let pi = std::f64::consts::PI;
    let area = (1.0 - FRAC_PI_4) * ROUND * ROUND;
    let inset = ROUND * (10.0 - 3.0 * pi) / (12.0 - 3.0 * pi);
    let along = (y - ROUND) + (z - ROUND) + FRAC_PI_2 * (ROUND - inset);
    let gone = before - volume(&k, after);
    assert!(
        (gone - area * along).abs() < 1e-6 * gone,
        "{gone} for {}",
        area * along
    );
}
