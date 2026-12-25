//! Sketching by ray: while a sketch is open, a hand's ray that meets the sketch's plane (before
//! any panel or face) is the mouse there. The point it meets is where the desktop view shows it
//! (`ViewportView::project`), on the monitor the interface draws into, so every sketch tool takes
//! the hand as it takes the mouse: a line from where the trigger went down to where it came up,
//! a circle, a dimension, snapping as the view snaps. The point lies on the plane, so the view's
//! own ray through that pixel meets the plane at the same point.
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::ComputedNode;

use super::input::Aim;
use super::{Stage, VrMonitor, VrPanel};
use crate::ActiveDocument;
use crate::sketch::SketchSession;
use crate::viewport::{ViewportArea, ViewportRect, ViewportView};

/// A ray nearly along the plane meets it nowhere: past this, |cos| of the angle between the
/// ray and the plane's normal is taken as zero (a hand's ray is a unit vector).
const GRAZING: f32 = 1e-4;

/// Three points a pixel off a click, a third of a turn apart.
const ROUND_IT: [Vec2; 3] = [
    Vec2::new(0.0, -1.0),
    Vec2::new(0.866, 0.5),
    Vec2::new(-0.866, 0.5),
];

/// The desktop view as the monitor shows it: where a point of the model is on the monitor, and
/// the open sketch's plane.
#[derive(SystemParam)]
pub struct Desk<'w, 's> {
    session: Option<Res<'w, SketchSession>>,
    doc: Option<Res<'w, ActiveDocument>>,
    view: Res<'w, ViewportView>,
    rect: Res<'w, ViewportRect>,
    area: Query<'w, 's, &'static ComputedNode, With<ViewportArea>>,
    monitor: Query<'w, 's, Entity, (With<VrMonitor>, With<VrPanel>)>,
}

/// The open sketch's plane and how the desktop view shows it.
pub struct OnPlane {
    pub(super) origin: Vec3,
    pub(super) normal: Vec3,
    pub(super) view: crate::camera::ViewState,
    pub(super) rect: Rect,
    /// Physical pixels of the monitor's image per logical pixel of the interface.
    pub(super) px: f32,
    monitor: Entity,
}

/// The 3D view itself: its area, and the gaps between the panels floating over it.
type OfTheView = Or<(With<ViewportArea>, With<crate::document::ViewportBackdrop>)>;

/// What of the interface is on top, as a click there would find it.
#[derive(SystemParam)]
pub struct Bare<'w, 's> {
    stack: Res<'w, bevy::ui::UiStack>,
    #[allow(clippy::type_complexity)]
    nodes: Query<
        'w,
        's,
        (
            &'static ComputedNode,
            &'static bevy::ui::UiGlobalTransform,
            &'static InheritedVisibility,
            Option<&'static bevy::ui::CalculatedClip>,
            Option<&'static bevy::picking::Pickable>,
            &'static bevy::ui::ComputedUiTargetCamera,
        ),
    >,
    cameras: Query<'w, 's, &'static bevy::camera::RenderTarget>,
    view: Query<'w, 's, (), OfTheView>,
    monitor: Query<'w, 's, &'static VrPanel, With<VrMonitor>>,
}

impl Bare<'_, '_> {
    /// Whether the 3D view itself is at `pixel` of `panel`, the monitor: no dialog, menu or
    /// button is over it there.
    pub fn view_at(&self, panel: Entity, pixel: Vec2) -> bool {
        use bevy::camera::RenderTarget;
        let Ok(panel) = self.monitor.get(panel) else {
            return false;
        };
        let on_it = |camera: Entity| matches!(self.cameras.get(camera), Ok(RenderTarget::Image(i)) if i.handle == panel.image);
        let top = self
            .stack
            .partitions()
            .rev()
            .flat_map(|s| s.iter().rev())
            .find(|e| {
                self.nodes
                    .get(**e)
                    .is_ok_and(|(node, place, shown, clip, pickable, camera)| {
                        shown.get()
                            && node.size() != Vec2::ZERO
                            && pickable.is_none_or(|p| p.should_block_lower)
                            && camera.get().is_some_and(on_it)
                            && node.contains_point(*place, pixel)
                            && clip.is_none_or(|c| c.contains_point(pixel))
                    })
            });
        top.is_some_and(|e| self.view.contains(*e))
    }
}

impl Desk<'_, '_> {
    /// The desktop view, its rectangle, the monitor's pixels per logical pixel, the monitor.
    fn view(&self) -> Option<(crate::camera::ViewState, Rect, f32, Entity)> {
        let area = self.area.iter().next()?;
        Some((
            self.view.view,
            self.rect.0,
            1.0 / area.inverse_scale_factor(),
            self.monitor.iter().next()?,
        ))
    }

    /// Whether a click on the monitor's `pixel` picks nothing in the desktop view there.
    pub fn is_empty_at(
        &self,
        cache: &crate::parts::PartCache,
        picker: &super::picker::Picker,
        pixel: Vec2,
    ) -> bool {
        self.view().is_some_and(|(view, rect, px, _)| {
            picker
                .pick(cache, &view, pixel / px - rect.center())
                .is_none()
        })
    }

    /// Where the desktop view shows the model's point `at`, if a click there picks `pick` too
    /// (nothing else is in front of it from where that view looks): the monitor and its pixel.
    /// The click then goes through everything the desktop's clicks do (a double click edits the
    /// feature, a mate takes the connector).
    pub fn shows(
        &self,
        cache: &crate::parts::PartCache,
        picker: &super::picker::Picker,
        at: Vec3,
        pick: crate::viewport::Pick,
    ) -> Option<(Entity, Vec2)> {
        let (view, rect, px, monitor) = self.view()?;
        let offset = view.project(at);
        if !rect.contains(rect.center() + offset) {
            return None;
        }
        // (A face that view sees edge-on is a line on it, where rounding decides whether the
        // click lands on it or on its neighbour: it is shown only where the clicks round the
        // point pick it too. No line through the point has all three on it.)
        std::iter::once(offset)
            .chain(ROUND_IT.map(|by| offset + by))
            .all(|o| picker.pick(cache, &view, o) == Some(pick))
            .then_some((monitor, (rect.center() + offset) * px))
    }

    /// The open sketch's plane, once it has one (none while it waits for its plane).
    pub fn sketch_plane(&self) -> Option<OnPlane> {
        let s = self.session.as_deref().filter(|s| !s.waiting_for_plane)?;
        let plane = self
            .doc
            .as_deref()?
            .doc
            .element(s.element)?
            .feature(s.feature)?
            .sketch()?
            .plane?;
        let f = plane.frame();
        let (view, rect, px, monitor) = self.view()?;
        Some(OnPlane {
            origin: v3(f.origin),
            normal: v3(f.normal()).normalize(),
            view,
            rect,
            px,
            monitor,
        })
    }
}

impl OnPlane {
    /// Where the room ray `o`, `d` meets the plane, as an aim: none when it misses, meets it
    /// behind the hand, or meets it outside the desktop view.
    pub fn aim(&self, stage: &Stage, o: Vec3, d: Vec3) -> Option<Aim> {
        let (wo, wd) = (stage.to_world(o), stage.dir_to_world(d));
        let t = plane_hit(wo, wd, self.origin, self.normal)?;
        let at = wo + wd * t;
        let screen = self.rect.center() + self.view.project(at);
        if !self.rect.contains(screen) {
            return None;
        }
        Some(Aim::Sketch {
            at,
            panel: self.monitor,
            pixel: screen * self.px,
            dist: t / stage.scale,
        })
    }
}

/// How far along the ray `o + t·d` (`d` a unit vector) it meets the plane through `origin`
/// with the unit normal `n`: ahead only.
pub fn plane_hit(o: Vec3, d: Vec3, origin: Vec3, n: Vec3) -> Option<f32> {
    let cos = n.dot(d);
    if cos.abs() < GRAZING {
        return None;
    }
    let t = n.dot(origin - o) / cos;
    (t > 0.0).then_some(t)
}

fn v3(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ray down from 10 above the plane z = 2 meets it 8 along; along the plane, or with the
    /// plane behind, it doesn't.
    #[test]
    fn a_ray_meets_the_plane_ahead() {
        let n = Vec3::Z;
        let at = Vec3::new(0.0, 0.0, 2.0);
        assert_eq!(
            plane_hit(Vec3::new(1.0, 1.0, 10.0), -Vec3::Z, at, n),
            Some(8.0)
        );
        let slant = Vec3::new(0.6, 0.0, -0.8);
        let t = plane_hit(Vec3::new(0.0, 0.0, 10.0), slant, at, n).unwrap();
        assert!((Vec3::new(0.0, 0.0, 10.0) + slant * t).z - 2.0 < 1e-6);
        assert_eq!(plane_hit(Vec3::new(0.0, 0.0, 10.0), Vec3::X, at, n), None);
        assert_eq!(plane_hit(Vec3::new(0.0, 0.0, 10.0), Vec3::Z, at, n), None);
    }

    /// The point a hand meets shows at the pixel whose view ray meets the plane there too.
    #[test]
    fn the_view_ray_through_the_pixel_meets_the_same_point() {
        let mut view = crate::camera::ViewState::default();
        view.rotate_screen(30.0, 20.0);
        let rect = Rect::new(0.0, 0.0, 1600.0, 900.0);
        let (origin, n) = (Vec3::new(0.0, 0.0, 5.0), Vec3::Z);
        let at = Vec3::new(12.0, -7.0, 5.0);
        let screen = rect.center() + view.project(at);
        let (vo, vd) = view.ray(screen - rect.center());
        let t = plane_hit(vo, vd, origin, n).unwrap();
        // Exact but for f32 rounding, which grows with how far the eye is from the point.
        let rounding = f32::EPSILON * (vo - at).length() * 4.0;
        let miss = (vo + vd * t).distance(at);
        assert!(miss <= rounding, "{miss} > {rounding}");
    }
}
