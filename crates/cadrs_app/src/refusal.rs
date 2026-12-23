//! Why the last thing asked for wasn't done: a constraint that doesn't apply to what was picked,
//! a size that can't be. A desktop shows most of these where the pointer is; in VR the tool
//! shelf's line says it (`crate::xr::shelf`), until the next pull of the trigger.

use bevy::prelude::*;

#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Refusal(pub Option<String>);

/// Says why; the last one stands.
pub fn refuse(world: &mut World, why: impl Into<String>) {
    world.insert_resource(Refusal(Some(why.into())));
}

/// Nothing is refused any more.
pub fn clear(world: &mut World) {
    if world.get_resource::<Refusal>().is_some_and(|r| r.0.is_some()) {
        world.insert_resource(Refusal(None));
    }
}
