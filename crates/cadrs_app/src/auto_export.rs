//! The automatic exports' settings in the app ([`cadrs_core::auto_export`]): read from the
//! store root at start, set in Preferences › Exports and kept at once. The Drawing area
//! (`cadrs_app_drawing::auto_export`) does the exports.

use bevy::prelude::*;
use cadrs_core::auto_export::AutoExport;

use crate::DocumentStore;

/// The settings in force.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoExports(pub AutoExport);

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<AutoExports>()
        .add_systems(Startup, load);
}

fn load(store: Option<Res<DocumentStore>>, mut exports: ResMut<AutoExports>) {
    if let Some(store) = store {
        exports.0 = AutoExport::load(store.0.root());
    }
}

/// Sets the settings (Preferences) and keeps them.
pub fn set(world: &mut World, settings: AutoExport) {
    if world.get_resource::<AutoExports>().map(|e| &e.0) == Some(&settings) {
        return;
    }
    if let Some(store) = world.get_resource::<DocumentStore>()
        && let Err(e) = settings.save(store.0.root())
    {
        warn!("cannot keep the automatic exports: {e}");
    }
    world.insert_resource(AutoExports(settings));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_are_kept_as_they_are_set() {
        let dir =
            std::env::temp_dir().join(format!("cadrs-app-auto-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut world = World::new();
        world.insert_resource(DocumentStore(cadrs_core::Store::new(dir.clone())));
        world.init_resource::<AutoExports>();
        let s = AutoExport {
            drawings: true,
            folder: "exports".into(),
            ..AutoExport::default()
        };
        set(&mut world, s.clone());
        assert_eq!(world.resource::<AutoExports>().0, s);
        assert_eq!(AutoExport::load(&dir), s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
