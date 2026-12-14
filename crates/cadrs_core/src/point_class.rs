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
//!   are given once.
//! - Only solids are classified: a surface has no inside, and a part with no exact body (a
//!   derived board's component, a gear drawn as a mesh) has nothing exact to classify against.
//!   An imported mesh (STL) is a solid of flat faces and is classified against those.

use serde::{Deserialize, Serialize};

use crate::document::Feature;
use crate::ids::PartId;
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
    /// The face's outward unit normal at the point.
    pub normal: [f64; 3],
}

/// Classifies `points` (in the Part Studio's coordinates, mm) against `part` of the Part Studio
/// whose features are `features`, on the kernel thread (see the module docs). An error for a
/// part that is gone, a surface, one with no exact body, or points [`check_points`] refuses.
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
    classes
        .into_iter()
        .zip(&at)
        .map(|((class, ids), p)| {
            let mut faces: Vec<OnFace> = Vec::with_capacity(ids.len());
            for id in ids {
                let Some(face) = names.face(id) else { continue };
                if faces.iter().any(|f| f.face == face) {
                    continue;
                }
                let n = k
                    .face_normals_at(body, id, &[*p])
                    .map_err(|e| e.to_string())?[0];
                let n = n.try_normalize(0.0).unwrap_or(n);
                faces.push(OnFace {
                    face,
                    normal: [n.x, n.y, n.z],
                });
            }
            Ok(Classified { class, faces })
        })
        .collect()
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
}
