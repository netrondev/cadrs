//! Why the last thing asked for wasn't done: a constraint that doesn't apply to what was picked,
//! a size that can't be. A desktop shows most of these where the pointer is; in VR the tool
//! shelf's line says it (`crate::xr::shelf`), until the next pull of the trigger.

use bevy::prelude::*;

#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub why: Option<String>,
    /// It was done, only not as may be expected: a note, nothing wrong.
    pub note: bool,
    /// What the tool that is on asks for next is said after it.
    pub goes_on: bool,
}

/// Says why; the last one stands.
pub fn refuse(world: &mut World, why: impl Into<String>) {
    world.insert_resource(Refusal {
        why: Some(why.into()),
        ..default()
    });
}

/// Says what came of it.
pub fn note(world: &mut World, what: impl Into<String>) {
    world.insert_resource(Refusal {
        why: Some(what.into()),
        note: true,
        goes_on: false,
    });
}

/// Says what came of it, and then what the tool that is on asks for next.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn note_and_go_on(world: &mut World, what: impl Into<String>) {
    world.insert_resource(Refusal {
        why: Some(what.into()),
        note: true,
        goes_on: true,
    });
}

/// Nothing is refused any more.
pub fn clear(world: &mut World) {
    if world
        .get_resource::<Refusal>()
        .is_some_and(|r| r.why.is_some())
    {
        world.insert_resource(Refusal::default());
    }
}
