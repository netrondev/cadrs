//! This user's head and hands, told to the room of a shared document ([`HeadAndHands`]), so the
//! others see where they stand in the model ([`crate::collab::bodies`]).

use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use cadrs_net::HeadAndHands;
use cadrs_net::bevy_iroh::Iroh;
use cadrs_net::bevy_iroh::prelude::NetSender;

use super::input::{Side, VrHand};
use super::{VrStage, vr_on};
use crate::collab::live::Live;
use crate::collab::pointers::{RESEND_EVERY, SEND_EVERY};

pub(super) fn build(app: &mut App) {
    app.add_systems(
        PostUpdate,
        tell.run_if(vr_on)
            .run_if(resource_exists::<Iroh>)
            .run_if(resource_exists::<Live>),
    );
}

/// Where the head and hands are in the model now.
pub fn here(world: &mut World) -> Option<HeadAndHands> {
    let live = world.get_resource::<Live>()?;
    let document = live.document;
    let tab = world.get_resource::<crate::ActiveDocument>()?.active?;
    let stage = world.get_resource::<VrStage>()?.stage;
    let head = super::head(world);
    let mut hands = [None, None];
    let mut q = world.query::<(&VrHand, &Transform)>();
    for (h, t) in q.iter(world) {
        if !h.tracked {
            continue;
        }
        let k = match h.side {
            Side::Left => 0,
            Side::Right => 1,
        };
        hands[k] = Some((
            stage.to_world(t.translation).to_array(),
            stage.dir_to_world(t.rotation * Vec3::NEG_Z).to_array(),
        ));
    }
    Some(HeadAndHands {
        document,
        tab,
        head: stage.to_world(head.translation).to_array(),
        look: stage.dir_to_world(head.rotation * Vec3::NEG_Z).to_array(),
        hands,
        scale: stage.scale,
    })
}

fn tell(world: &mut World, mut last: Local<Option<(HeadAndHands, f64)>>) {
    let Some((room, now)) = world.get_resource::<Live>().map(|l| {
        (l.room(), world.resource::<Time<Real>>().elapsed_secs_f64())
    }) else {
        return;
    };
    let Some(body) = here(world) else { return };
    let due = match &*last {
        None => true,
        Some((prev, at)) => {
            (*prev != body && now - at >= SEND_EVERY) || now - at >= RESEND_EVERY
        }
    };
    if !due {
        return;
    }
    let mut state = SystemState::<NetSender>::new(world);
    if let Ok(net) = state.get(world) {
        net.broadcast(room, &body);
    }
    *last = Some((body, now));
}
