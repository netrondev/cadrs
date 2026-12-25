//! What a hand picks in the room: what the desktop's view would pick looking from the hand along
//! its ray ([`hand_view`]), by the same rules. An edge or a corner beside the ray comes before
//! the face it bounds, nothing hidden from the hand is taken, and an open dialog takes only the
//! kinds of thing it asks for. A default plane or a sketch's region is picked like a face.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::sketch_ray::plane_hit;
use crate::camera::ViewState;
use crate::parts::{PartCache, PickFilter};
use crate::viewport::{ActiveKind, Pick, PickFilterOverride, PlanesVisible, Selection};

/// The angle (radians) one of the desktop's pixels is to a hand: a tenth of a degree, so that
/// what is picked from a few pixels off with a mouse is picked from about half a degree off
/// with a hand's ray, whatever its distance.
pub const HAND_PIXEL: f32 = 0.1 * std::f32::consts::PI / 180.0;

/// What may be picked now, and from what.
#[derive(SystemParam)]
pub struct Picker<'w> {
    kind: Option<Res<'w, ActiveKind>>,
    planes: Option<Res<'w, PlanesVisible>>,
    sketch: Option<Res<'w, crate::sketch::SketchSession>>,
    extrude: Option<Res<'w, crate::extrude::ExtrudeSession>>,
    applied: Option<Res<'w, crate::applied::AppliedSession>>,
    create: Option<Res<'w, crate::create_selection::CreateSelection>>,
    forced: Option<Res<'w, PickFilterOverride>>,
    selection: Option<Res<'w, Selection>>,
}

/// How much further off a hand takes an edge while a fillet or a chamfer asks for edges: as a
/// finger does. An edge is a thin thing to point at, and the face beside it, taken by a near
/// miss, is all of its edges.
const EDGES_ASKED: f32 = 2.2;

/// ... and how many times further off again where the face is wide: the edge is taken from the
/// quarter of the face beside it, and what is left of the face takes the face. A thin face is not
/// all edge.
const FACE_TO_SPARE: f32 = 2.0;

/// How far (radians) past the outline of the model a ray is still beside it, not on what stands
/// behind: twice as far as the furthest an edge is taken from. The monitor shows the same model,
/// and a pull a little past an edge of a tall part took another edge there.
const BESIDE: f32 = crate::parts::EDGE_PICK_PX * EDGES_ASKED * FACE_TO_SPARE * 2.0 * HAND_PIXEL;

/// The origin is on a face, not behind it, when it is no further past it than this (mm): as a
/// sketch's region is ([`crate::parts::pick_scene_selected`]).
const ON_FACE: f32 = 1e-2;

/// The view from a hand at `o` along the unit `d` (world), its focus `dist` mm ahead: the ray
/// through its middle is the hand's.
pub fn hand_view(o: Vec3, d: Vec3, dist: f32) -> ViewState {
    view_of(o, d, dist, HAND_PIXEL)
}

fn view_of(o: Vec3, d: Vec3, dist: f32, pixel: f32) -> ViewState {
    let scale = dist * pixel.tan();
    let up = if d.z.abs() > 0.99 { Vec3::Y } else { Vec3::Z };
    ViewState {
        focus: o + d * dist,
        scale,
        perspective: true,
        focal: dist / scale,
        ..default()
    }
    .with_rotation(Transform::IDENTITY.looking_to(d, up).rotation)
}

/// How far along the ray `o`, `d` the model is that it passes close by ([`BESIDE`]): the nearest
/// that rays round it meet, all the way out and half of it.
pub fn beside(cache: &PartCache, o: Vec3, d: Vec3) -> Option<f32> {
    let (u, v) = d.any_orthonormal_pair();
    let round = (0..8).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4));
    round
        .flat_map(|at| [at, at / 2.0])
        .filter_map(|at| {
            let past = (u * at.x + v * at.y) * BESIDE.tan();
            crate::parts::pick_face_on_ray(cache, o, (d + past).normalize()).map(|(.., t)| t)
        })
        .min_by(f32::total_cmp)
}

impl Picker<'_> {
    /// The kinds of thing a click takes now, as in the desktop's view.
    pub fn filter(&self) -> Option<PickFilter> {
        let forced = self.forced.as_deref().and_then(|f| f.0);
        let asked = forced.or(crate::viewport::pick_filter(
            self.planes.as_deref().map_or([false; 3], |p| p.0),
            self.sketch.as_deref(),
            self.extrude.as_deref(),
            self.applied.as_deref(),
            self.create.as_deref(),
        ));
        match self.kind.as_deref()? {
            ActiveKind::PartStudio => asked,
            ActiveKind::Assembly if forced.is_none() => {
                asked.map(|_| crate::assembly::pick_filter())
            }
            ActiveKind::Assembly | ActiveKind::CamStudio => forced,
            _ => None,
        }
    }

    /// The default planes step aside in the room: there is a part to point at and nothing asks
    /// for a plane. (They stand through the part and larger than a small one, and lit up as the
    /// ray went past it.)
    pub fn planes_rest(&self, cache: &PartCache) -> bool {
        cache.shown_bounds().is_some()
            && (!self.asked() || self.filter().is_some_and(|f| !f.planes.contains(&true)))
    }

    /// Something is waiting for a pick: a sketch for its plane, a feature's dialog.
    pub fn asked(&self) -> bool {
        self.sketch.as_ref().is_some_and(|s| s.waiting_for_plane)
            || self.extrude.is_some()
            || self.applied.is_some()
            || self.create.is_some()
            || self.forced.as_deref().is_some_and(|f| f.0.is_some())
    }

    /// The edge a hand at `o` along `d` takes for the fillet or chamfer that is open, and where on
    /// it, from further off than anything else; `dist` as for [`hand_view`].
    pub fn asked_edge(
        &self,
        cache: &PartCache,
        (o, d): (Vec3, Vec3),
        dist: f32,
    ) -> Option<(Pick, Vec3)> {
        use crate::applied::{AppliedField, AppliedKind};
        let s = self.applied.as_deref()?;
        let edges = matches!(s.kind, AppliedKind::Fillet | AppliedKind::Chamfer)
            && s.field == AppliedField::Entities;
        if !edges {
            return None;
        }
        let skip = Some(s.feature.0);
        let near = |reach: f32| {
            let view = view_of(o, d, dist, HAND_PIXEL * reach);
            let (part, edge, _) = crate::parts::pick_edge_skipping(cache, &view, Vec2::ZERO, skip)?;
            let pick = Pick::Edge(part, edge);
            snapped(cache, pick, &view).map(|at| (pick, at))
        };
        // A pull on a round there is takes it off: it is its edge that is meant, the one of them
        // that is selected where the round runs on over several.
        let round = || {
            let view = hand_view(o, d, dist);
            let (part, edge, at) = crate::parts::edge_of_round(cache, &view, s.feature.0)?;
            let solid = &crate::parts::before(cache, part)?.solid;
            let chosen = self.selection.as_deref()?.0.iter().find(|p| match p {
                Pick::Edge(q, e) => {
                    *q == part
                        && (*e == edge || crate::applied::tangent_chain(solid, e).contains(&edge))
                }
                _ => false,
            })?;
            Some((*chosen, at))
        };
        near(1.0)
            .or_else(round)
            .or_else(|| near(EDGES_ASKED))
            .or_else(|| {
                near(EDGES_ASKED * FACE_TO_SPARE).filter(|(_, at)| {
                    // The ray as far on over the face, away from the edge, as leaves the edge within
                    // a quarter of the way across.
                    let view = hand_view(o, d, dist);
                    let face = |offset| match self.by_hand(cache, &view, offset) {
                        Some(Pick::Face(p, f)) => Some((p, f)),
                        _ => None,
                    };
                    let here = face(Vec2::ZERO);
                    here.is_none() || here == face(view.project(*at) * -3.0)
                })
            })
    }

    /// What a hand picks at `offset` from the middle of its `view`. (The desktop's origin is drawn
    /// over the part and taken through it. A hand takes what it sees, and the origin lies behind
    /// the middle of a part drawn round it.)
    pub fn by_hand(&self, cache: &PartCache, view: &ViewState, offset: Vec2) -> Option<Pick> {
        let (eye, _) = view.ray(Vec2::ZERO);
        let to = -eye;
        // (With nothing asking, a face it lies on is what a pull there means, too: nothing is seen
        // of the origin, and nothing seemed to happen.)
        let on_face = if self.asked() { -ON_FACE } else { ON_FACE };
        let hidden = || {
            crate::parts::pick_face_on_ray(cache, eye, to.normalize())
                .is_some_and(|(.., t)| t < to.length() + on_face)
        };
        // (Nothing is drawn on the origin: a pull there is on a plane, in its middle.)
        let for_plane = self.sketch.as_ref().is_some_and(|s| s.waiting_for_plane);
        match self.pick(cache, view, offset) {
            Some(Pick::Origin) if for_plane || hidden() => self.pick_of(cache, view, offset, false),
            pick => pick,
        }
    }

    /// What a click picks at `offset` from the middle of the desktop's `view`.
    pub fn pick(&self, cache: &PartCache, view: &ViewState, offset: Vec2) -> Option<Pick> {
        self.pick_of(cache, view, offset, true)
    }

    fn pick_of(
        &self,
        cache: &PartCache,
        view: &ViewState,
        offset: Vec2,
        origin: bool,
    ) -> Option<Pick> {
        let selected = self.selection.as_deref().map_or(&[][..], |s| &s.0);
        let mut filter = self.filter()?;
        if self.planes_rest(cache) {
            filter.planes = [false; 3];
        }
        filter.origin &= origin;
        crate::parts::pick_scene_selected(cache, view, offset, filter, selected)
    }
}

/// How far along the ray `o`, `d` a pick that is on no part is: a default plane, a sketch's
/// region, curve or point (on the sketch's plane), the origin.
pub fn flat_distance(cache: &PartCache, pick: Pick, o: Vec3, d: Vec3) -> Option<f32> {
    match pick {
        Pick::Plane(k) => plane_hit(o, d, Vec3::ZERO, k.u().cross(k.v())),
        Pick::Region(f, _) | Pick::SketchCurve(f, _) | Pick::SketchPoint(f, _) => {
            let r = cache.regions.iter().find(|r| r.sketch == f)?;
            let v = |p: [f64; 3]| Vec3::from_array(p.map(|x| x as f32));
            plane_hit(o, d, v(r.frame.origin), v(r.frame.normal()).normalize())
        }
        Pick::Origin => Some((-o).dot(d)).filter(|t| *t > 0.0),
        _ => None,
    }
}

/// The point of the edge or corner `pick` nearest the middle of `view`, which picked it.
pub fn snapped(cache: &PartCache, pick: Pick, view: &ViewState) -> Option<Vec3> {
    match pick {
        Pick::Edge(..) => crate::parts::pick_edge_point(cache, view, Vec2::ZERO),
        Pick::Vertex(..) => crate::parts::pick_vertex_point(cache, view, Vec2::ZERO),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hand's view looks from the hand along its ray, whichever way that is, and a desktop
    /// pixel in it is [`HAND_PIXEL`] wide at any distance.
    #[test]
    fn the_hand_is_the_views_eye() {
        let o = Vec3::new(120.0, -300.0, 90.0);
        for d in [
            Vec3::new(0.3, 0.8, -0.5),
            Vec3::new(-1.0, 0.1, 0.0),
            Vec3::NEG_Z,
        ] {
            let d = d.normalize();
            for dist in [50.0, 700.0] {
                let v = hand_view(o, d, dist);
                let (eye, ray) = v.ray(Vec2::ZERO);
                assert!(eye.distance(o) < 1e-2, "{eye} is not {o}");
                assert!(ray.distance(d) < 1e-4, "{ray} is not {d}");
                let (_, beside) = v.ray(Vec2::X);
                assert!((beside.angle_between(ray) / HAND_PIXEL - 1.0).abs() < 0.05);
            }
        }
    }
}
