//! Points classified against a part's exact body (issue #787: the MCP tool `classify_points`):
//! whether each point is inside the part's material, outside it or on its boundary.
//!
//! - The test runs on the kernel thread ([`classify`], a [`crate::rebuild::task::Task`]) against
//!   the part's exact trimmed faces at the kernel's merge distance
//!   (`cadrs_kernel::native::tol::point`, 1e-6 mm by default), not its display mesh: a point on a
//!   cylinder's wall is on it, though the mesh's chords pass inside it.
//! - A point on the boundary comes with every face that holds it, by its persistent name, with
//!   the outward unit normal of each there: one face inside a face, the faces that meet there on
//!   an edge or at a vertex. Pieces of one named face (the kernel splits a face across a seam)
//!   are given once. A face with no persistent name (none a rebuild makes) is left out, and the
//!   normal is left out where the face has none (a cone's tip, a ball's pole).
//! - Only solids are classified: a surface has no inside, and a part with no exact body (a
//!   derived board's component, a gear drawn as a mesh) has nothing exact to classify against.
//!   An imported mesh (STL) is a solid of flat faces and is classified against those.

use serde::{Deserialize, Serialize};

use crate::document::Feature;
use crate::ids::PartId;
#[cfg(feature = "brep")]
use cadrs_kernel::FaceId;
use cadrs_kernel::PointClass;
use cadrs_kernel::naming::FaceName;

/// The most points one request classifies.
pub const MAX_POINTS: usize = 256;

/// A point's place relative to a part ([`classify`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Classified {
    pub class: PointClass,
    /// For a point on the boundary, each face that holds it in the body's face order (empty
    /// for a point inside or outside).
    pub faces: Vec<OnFace>,
}

/// A face a boundary point lies on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OnFace {
    pub face: FaceName,
    /// The face's outward unit normal at the point, each component to 1e-12 (so an axis reads
    /// exactly, with no -0); `None` where the surface has none there.
    pub normal: Option<[f64; 3]>,
}

/// Classifies `points` (in the Part Studio's coordinates, mm) against `part` of the Part Studio
/// whose features are `features`, on the kernel thread (see the module docs). An error for a
/// part that is gone, a surface, one with no exact body ([`crate::rebuild::Rebuilder::exact_solid`]'s,
/// worded to follow the part's name), or points [`check_points`] refuses.
/// `None` from the job: the kernel stopped.
pub fn classify(
    features: Vec<Feature>,
    part: PartId,
    points: Vec<[f64; 3]>,
) -> crate::rebuild::PendingJob<Result<Vec<Classified>, String>> {
    crate::rebuild::task::run(ClassifyPoints {
        features,
        part,
        points,
    })
}

/// [`classify`] as a [`crate::rebuild::task::Task`].
#[derive(Serialize, Deserialize)]
pub(crate) struct ClassifyPoints {
    features: Vec<Feature>,
    part: PartId,
    points: Vec<[f64; 3]>,
}

impl crate::rebuild::task::Task for ClassifyPoints {
    const NAME: &'static str = "classify-points";
    type Output = Result<Vec<Classified>, String>;
    fn run(self, r: &mut crate::rebuild::Rebuilder) -> Self::Output {
        check_points(&self.points)?;
        classify_on(r, &self.features, self.part, &self.points)
    }
}

/// An error unless there are 1 to [`MAX_POINTS`] points, each finite.
pub fn check_points(points: &[[f64; 3]]) -> Result<(), String> {
    match points.len() {
        0 => return Err("give at least one point".into()),
        n if n > MAX_POINTS => {
            return Err(format!(
                "{n} points: at most {MAX_POINTS} can be classified at once"
            ));
        }
        _ => {}
    }
    match points.iter().find(|p| p.iter().any(|c| !c.is_finite())) {
        Some(p) => Err(format!("{p:?} is not a point")),
        None => Ok(()),
    }
}

#[cfg(feature = "brep")]
use std::collections::HashMap;

#[cfg(feature = "brep")]
fn classify_on(
    r: &mut crate::rebuild::Rebuilder,
    features: &[Feature],
    part: PartId,
    points: &[[f64; 3]],
) -> Result<Vec<Classified>, String> {
    use nalgebra::Point3;
    let (body, names) = r.exact_solid(features, part)?;
    let k = r.kernel();
    let at: Vec<Point3<f64>> = points.iter().map(|p| Point3::from(*p)).collect();
    let tol = cadrs_kernel::native::tol::point();
    let classes = k
        .classify_faces(body, &at, tol)
        .map_err(|e| e.to_string())?;
    // The normals face by face, all of a face's points in one query.
    let mut on: HashMap<FaceId, Vec<usize>> = HashMap::new();
    for (i, (_, ids)) in classes.iter().enumerate() {
        for id in ids {
            on.entry(*id).or_default().push(i);
        }
    }
    let mut normals: HashMap<(FaceId, usize), Option<[f64; 3]>> = HashMap::new();
    for (id, pts) in on {
        let q: Vec<Point3<f64>> = pts.iter().map(|&i| at[i]).collect();
        let ns = k.face_normals_at(body, id, &q).map_err(|e| e.to_string())?;
        for (i, n) in pts.into_iter().zip(ns) {
            let unit = n.try_normalize(1e-12).map(|n| [n.x, n.y, n.z].map(snap));
            normals.insert((id, i), unit);
        }
    }
    Ok(classes
        .into_iter()
        .enumerate()
        .map(|(i, (class, ids))| {
            let mut faces: Vec<OnFace> = Vec::with_capacity(ids.len());
            for id in ids {
                let Some(face) = names.face(id) else { continue };
                if faces.iter().any(|f| f.face == face) {
                    continue;
                }
                faces.push(OnFace {
                    face,
                    normal: normals.get(&(id, i)).copied().flatten(),
                });
            }
            Classified { class, faces }
        })
        .collect())
}

/// `x` to 1e-12, and 0 for -0: a normal's rounding noise dropped.
#[cfg(feature = "brep")]
fn snap(x: f64) -> f64 {
    let r = (x * 1e12).round() / 1e12;
    if r == 0.0 { 0.0 } else { r }
}

#[cfg(not(feature = "brep"))]
fn classify_on(
    _r: &mut crate::rebuild::Rebuilder,
    _features: &[Feature],
    _part: PartId,
    _points: &[[f64; 3]],
) -> Result<Vec<Classified>, String> {
    Err("classifying points needs the kernel".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_to_max_finite_points() {
        assert!(check_points(&[]).is_err());
        assert!(check_points(&[[0.0; 3]]).is_ok());
        assert!(check_points(&[[1.0; 3]; MAX_POINTS]).is_ok());
        let e = check_points(&[[1.0; 3]; MAX_POINTS + 1]).unwrap_err();
        assert!(e.contains("at most 256"), "{e}");
        assert!(check_points(&[[0.0, f64::NAN, 0.0]]).is_err());
        assert!(check_points(&[[f64::INFINITY, 0.0, 0.0]]).is_err());
    }

    #[cfg(feature = "brep")]
    #[test]
    fn normals_lose_their_rounding_noise() {
        assert_eq!(snap(-2.4492935982947064e-16), 0.0);
        assert!(snap(-0.0).is_sign_positive());
        assert_eq!(snap(1.0 - 1e-15), 1.0);
        let r = snap(std::f64::consts::FRAC_1_SQRT_2);
        assert!((r - std::f64::consts::FRAC_1_SQRT_2).abs() <= 1e-12, "{r}");
    }

    /// The answer comes back from the kernel process as it went (a face's name, a missing
    /// normal), as the process encodes it.
    #[test]
    fn an_answer_survives_the_kernel_process() {
        use cadrs_kernel::naming::FaceOrigin;
        let face = FaceName::new(
            uuid::Uuid::from_u128(7),
            FaceOrigin::Cap {
                region: 3,
                end: false,
            },
        );
        let answer: Result<Vec<Classified>, String> = Ok(vec![
            Classified {
                class: PointClass::Inside,
                faces: vec![],
            },
            Classified {
                class: PointClass::OnBoundary,
                faces: vec![
                    OnFace {
                        face,
                        normal: Some([0.0, 0.0, 1.0]),
                    },
                    OnFace { face, normal: None },
                ],
            },
        ]);
        let bytes = crate::rebuild::process::encode(&answer).unwrap();
        let back: Result<Vec<Classified>, String> =
            crate::rebuild::process::decode(&bytes).unwrap();
        assert_eq!(back, answer);
    }
}
