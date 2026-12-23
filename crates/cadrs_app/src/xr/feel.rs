//! What the controllers let a hand feel: a light tick when the ray comes onto something a click
//! would take (a button, an edge, the arrow), a firm one when the trigger takes it. A ray has no
//! end to touch things with, so the tick says "you are on it" without looking for the light.

use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::ui_widgets::Button;

use super::input::{Aim, Aiming, Side, VrHand, VrPointer, SIDE_POINTER};
use super::vr_on;
use crate::viewport::Pick;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tick {
    /// The ray is on something.
    On,
    /// The trigger took it.
    Taken,
}

/// What a ray is on that a click takes.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Target {
    Pick(Pick),
    Button(Entity),
    Arrow,
}

/// The ticks not given to the controllers yet.
#[derive(Resource, Default, Debug)]
pub struct Ticks(pub Vec<(Side, Tick)>);

pub(super) fn build(app: &mut App) {
    app.init_resource::<Ticks>().add_systems(
        Update,
        feel.after(super::input::Systems).run_if(vr_on),
    );
}

/// What a hand feels when its ray, on `was` before, is on `now`, and the trigger is pulled or not.
fn felt(was: Option<Target>, now: Option<Target>, clicked: bool) -> Option<Tick> {
    match now {
        Some(_) if clicked => Some(Tick::Taken),
        Some(_) if was != now => Some(Tick::On),
        _ => None,
    }
}

fn feel(
    hands: Query<(Entity, &VrHand, &Aiming)>,
    pointer: Res<VrPointer>,
    hover: Res<HoverMap>,
    buttons: Query<(), (With<Button>, Without<bevy::ui::InteractionDisabled>)>,
    parents: Query<&ChildOf>,
    mut ticks: ResMut<Ticks>,
    mut was: Local<[Option<Target>; 2]>,
) {
    // (Only the last are of use, should nothing take them: the simulator has no controllers.)
    ticks.0.clear();
    let button = |id: PointerId| {
        hover.get(&id)?.keys().find_map(|e| {
            std::iter::once(*e)
                .chain(parents.iter_ancestors(*e))
                .find(|e| buttons.contains(*e))
        })
    };
    for (e, hand, aiming) in &hands {
        let now = match aiming.0 {
            Aim::Arrow { .. } => Some(Target::Arrow),
            // The hand that has the pointers: the others only point.
            Aim::Panel { .. } if pointer.hand == Some(e) => button(SIDE_POINTER)
                .or_else(|| button(PointerId::Mouse))
                .map(Target::Button),
            aim => aim.picks().map(|(p, _)| Target::Pick(p)),
        };
        let last = &mut was[match hand.side {
            Side::Left => 0,
            Side::Right => 1,
        }];
        if let Some(t) = felt(*last, now, hand.rose(|b| b.select)) {
            ticks.0.push((hand.side, t));
        }
        *last = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_feels_what_it_comes_onto_once_and_what_it_takes() {
        let (a, b) = (Some(Target::Arrow), Some(Target::Pick(Pick::Origin)));
        assert_eq!(felt(None, a, false), Some(Tick::On));
        assert_eq!(felt(a, a, false), None, "resting on it");
        assert_eq!(felt(a, b, false), Some(Tick::On), "from one to the next");
        assert_eq!(felt(a, None, false), None, "leaving it");
        assert_eq!(felt(a, a, true), Some(Tick::Taken));
        assert_eq!(felt(None, None, true), None, "a click on nothing");
    }
}
