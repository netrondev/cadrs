//! The others in VR, in a shared document ([`HeadAndHands`]): each one's head and hands where
//! they stand in the model, in their colour, for everyone in the same tab (on the desktop and
//! in VR alike). The head is a ball with a line the way it looks; each hand a smaller ball with
//! its ray. Sizes are a head's and a hand's in their room, so someone looking at a model on a
//! table is drawn as small as the table makes them.

use std::collections::BTreeMap;

use bevy::prelude::*;
use cadrs_core::DocumentId;
use cadrs_net::HeadAndHands;
use cadrs_net::bevy_iroh::Iroh;
use cadrs_net::bevy_iroh::prelude::{PeerLeft, Received};

use super::live::Live;
use super::pointers::{CollabGizmos, FORGET_AFTER};
use super::presence::People;
use crate::ActiveDocument;

/// A head's radius (m): drawn about life size.
const HEAD_RADIUS: f32 = 0.1;
/// A hand's radius (m), and how far its ray is drawn (m): an arm's reach.
const HAND_RADIUS: f32 = 0.035;
const RAY_LENGTH: f32 = 0.6;
/// How far the head's line goes the way it looks (m).
const LOOK_LENGTH: f32 = 0.3;

pub(super) fn plugin(app: &mut App) {
    app.add_message::<Received<HeadAndHands>>()
        .init_resource::<Bodies>()
        .add_systems(
            Update,
            (hear.run_if(resource_exists::<Iroh>), draw).chain(),
        );
}

/// The others in VR in the shared document open now, by cadrs ID: what each last sent and
/// when (seconds on the real clock).
#[derive(Resource, Default)]
pub struct Bodies {
    document: Option<DocumentId>,
    pub by_id: BTreeMap<String, (HeadAndHands, f64)>,
}

fn hear(
    mut rx: MessageReader<Received<HeadAndHands>>,
    mut left: MessageReader<PeerLeft>,
    live: Option<Res<Live>>,
    mut bodies: ResMut<Bodies>,
    time: Res<Time<Real>>,
) {
    let t = time.elapsed_secs_f64();
    let Some(live) = live else {
        if bodies.document.is_some() {
            *bodies = Bodies::default();
        }
        rx.clear();
        return;
    };
    if bodies.document != Some(live.document) {
        *bodies = Bodies {
            document: Some(live.document),
            by_id: BTreeMap::new(),
        };
    }
    for m in rx.read() {
        if m.msg.document == live.document {
            bodies.by_id.insert(m.from.to_string(), (m.msg, t));
        }
    }
    for l in left.read() {
        if l.room == live.room() {
            bodies.by_id.remove(&l.id.to_string());
        }
    }
    bodies.by_id.retain(|_, (_, heard)| t - *heard <= FORGET_AFTER);
}

/// The marks of one body, in the model (mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marks {
    /// The head's centre and radius, and the end of the line the way it looks.
    pub head: (Vec3, f32, Vec3),
    /// Each tracked hand's centre and radius, and the end of its ray.
    pub hands: [Option<(Vec3, f32, Vec3)>; 2],
}

/// Where a body's head and hands are drawn, and how big: the sizes of their room scaled to the
/// model by how big their room is in it.
pub fn marks(b: &HeadAndHands) -> Marks {
    let s = b.scale;
    let head = Vec3::from_array(b.head);
    let look = Vec3::from_array(b.look).normalize_or_zero();
    Marks {
        head: (head, HEAD_RADIUS * s, head + look * LOOK_LENGTH * s),
        hands: b.hands.map(|h| {
            h.map(|(at, points)| {
                let at = Vec3::from_array(at);
                let points = Vec3::from_array(points).normalize_or_zero();
                (at, HAND_RADIUS * s, at + points * RAY_LENGTH * s)
            })
        }),
    }
}

fn draw(
    bodies: Res<Bodies>,
    people: Res<People>,
    doc: Option<Res<ActiveDocument>>,
    mut gizmos: Gizmos<CollabGizmos>,
) {
    let Some(tab) = doc.as_deref().and_then(|d| d.active) else {
        return;
    };
    for (id, (b, _)) in &bodies.by_id {
        if b.tab != tab {
            continue;
        }
        let color = people.shown_color(id);
        let m = marks(b);
        let (head, r, look) = m.head;
        gizmos.sphere(Isometry3d::from_translation(head), r, color);
        gizmos.line(head, look, color);
        for (at, r, end) in m.hands.into_iter().flatten() {
            gizmos.sphere(Isometry3d::from_translation(at), r, color);
            gizmos.line(at, end, color.with_alpha(0.6));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadrs_core::ElementId;

    /// A life-size body is drawn at its own size; the same body looking at a model on a table
    /// four times smaller is drawn four times larger in the model's millimetres.
    #[test]
    fn a_body_is_drawn_at_the_size_of_its_room() {
        let b = HeadAndHands {
            document: DocumentId::new(),
            tab: ElementId::new(),
            head: [0.0, 0.0, 1600.0],
            look: [0.0, 2.0, 0.0],
            hands: [None, Some(([100.0, 300.0, 1200.0], [0.0, 0.0, -1.0]))],
            scale: 1000.0,
        };
        let life = marks(&b);
        assert_eq!(life.head.1, HEAD_RADIUS * 1000.0);
        assert_eq!(life.head.2, Vec3::new(0.0, LOOK_LENGTH * 1000.0, 1600.0));
        assert!(life.hands[0].is_none());
        let (at, _, end) = life.hands[1].unwrap();
        assert_eq!(end - at, Vec3::new(0.0, 0.0, -RAY_LENGTH * 1000.0));
        let table = marks(&HeadAndHands { scale: 4000.0, ..b });
        assert_eq!(table.head.1, life.head.1 * 4.0);
    }
}
