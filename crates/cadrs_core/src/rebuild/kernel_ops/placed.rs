//! Rebuilding a placed instance the studio's features take parts of (the model is
//! [`crate::assembly::placed`]). A child of `rebuild::kernel_ops`, so it shares its helpers.
//!
//! As for a Derived feature, the source's features are rebuilt inside this rebuild
//! ([`Rebuilder::sub_build`]) and each part is a copy of the source's body, moved to where the
//! instance's constraints put it. The copy goes by the id a pick of the instance's part names,
//! and its faces, edges and vertices answer to the names they have in the source too: what was
//! picked on the instance when it was only placed is found on the part made of it.

use super::*;
use cadrs_kernel::{Kernel, Motion};
use nalgebra::{Matrix3, Vector3};

use super::pattern::instance_body_names;
use super::transform::Map;
use crate::assembly::Pose;
use crate::assembly::placed::{PlacedBody, PlacedFeature, face_name};
use crate::pcb::board3d;

/// A pose as the kernel's rigid motion.
fn motion(p: &Pose) -> Motion {
    let [x, y, z] = p.rotation;
    Motion {
        linear: Matrix3::from_row_slice(&[x, y, z].concat()),
        translation: Vector3::from(p.translation),
    }
}

impl Rebuilder {
    /// The parts of a placed instance, as the features after it take them.
    pub(in crate::rebuild) fn placed(
        &mut self,
        id: FeatureId,
        p: &PlacedFeature,
        state: &Arc<State>,
    ) -> Result<Output, String> {
        let mut next = (**state).clone();
        let mut owned: Vec<BodyId> = Vec::new();
        let mut missing = 0;
        let mut failing = false;
        for s in &p.bodies {
            let made = self.sub_build(&s.features).and_then(|(build, source)| {
                failing |= !build.errors.is_empty();
                for b in &s.bodies {
                    match source.part(b.source) {
                        Some(from) => {
                            let part = self.placed_part(id, b, from, state, &mut owned)?;
                            next.parts.push(part);
                        }
                        None => missing += 1,
                    }
                }
                Ok(())
            });
            if let Err(e) = made {
                for b in owned {
                    self.kernel.release(b);
                }
                return Err(e);
            }
        }
        if missing > 0 && next.parts.len() == state.parts.len() {
            return Err(format!(
                "The part {} places no longer exists in its studio",
                p.name
            ));
        }
        let warning = if missing > 0 {
            Some(format!(
                "Some of the parts {} places no longer exist in their studio",
                p.name
            ))
        } else {
            failing.then(|| format!("The studio of {} has features that fail", p.name))
        };
        Ok(Output {
            state: Arc::new(next),
            error: None,
            warning,
            contacts: None,
            owned,
            stage: None,
            axis: None,
            arrows: Vec::new(),
            dots: None,
            uses: Vec::new(),
        })
    }

    /// The part `b` made of its source's part `from`, its body noted in `owned`.
    fn placed_part(
        &mut self,
        id: FeatureId,
        b: &PlacedBody,
        from: &PartState,
        state: &State,
        owned: &mut Vec<BodyId>,
    ) -> Result<PartState, String> {
        let m = motion(&b.pose);
        let name = format!(
            "{} <{}>",
            b.name.as_deref().unwrap_or(&from.part.name),
            b.index
        );
        let part = |solid: crate::solid::Solid, mass| Part {
            id: b.part,
            feature: id,
            name,
            kind: from.part.kind,
            palette: from.part.palette,
            solid: Arc::new(solid).into(),
            mass,
            features: vec![id],
            source: None,
            // The source part's settings are in the host's (`placed::refresh`).
            derived: None,
        };
        // A board's component is a mesh: its solid moved and renamed as this copy's.
        let Some(body) = from.body else {
            let solid = board3d::renamed_by(&board3d::moved(&from.part.solid, &m), |n| {
                face_name(id, b.part, &n)
            });
            return Ok(PartState {
                part: Arc::new(part(solid, None)),
                body: None,
                names: Arc::default(),
            });
        };
        let r = (self.kernel.transform_motion(body, &m))
            .map_err(|e| format!("Placing {} failed: {e}", from.part.name))?;
        let new = r.bodies[0];
        owned.push(new);
        // (The source's edge and vertex numbers kept, so its names for them hold here.)
        let source = &from.names;
        let moved = self.carried_names(body, new, &r.history, source, id.0, &Map::Rigid(m))?;
        let mut names = instance_body_names(id.0, &moved, b.part.index + 1);
        let of_source = (moved.faces.iter().map(|n| (*n, *n)))
            .chain(moved.aliases.iter().copied())
            .map(|(other, n)| (other, face_name(id, b.part, &n)));
        for (other, n) in of_source {
            if !names.aliases.iter().any(|(a, _)| *a == other) {
                names.aliases.push((other, n));
            }
        }
        let mut solid = crate::brep::solid_of(&self.kernel, new, &names, &state.geoms, Some(id.0))?;
        solid.looks = (from.part.solid.looks.iter())
            .map(|(n, l)| (face_name(id, b.part, n), *l))
            .collect();
        let mass = (self.kernel.mass_properties(new)).map_err(|e| e.to_string())?;
        Ok(PartState {
            part: Arc::new(part(solid, Some(mass))),
            body: Some(new),
            names: Arc::new(names),
        })
    }
}
