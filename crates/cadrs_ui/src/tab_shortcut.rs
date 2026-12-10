//! Tab as an app shortcut: with [`TabShortcut`] on, Tab pressed outside text fields and dialogs
//! triggers [`TabShortcutPressed`] instead of moving the keyboard focus. Elsewhere (and with
//! Shift) it moves the focus as Bevy's tab navigation does; this replaces
//! `bevy::input_focus::tab_navigation::TabNavigationPlugin`.

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::tab_navigation::{NavAction, TabNavigation, TabNavigationError};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::input::KeyboardField;
use crate::{DialogRoot, ShortcutKey};

pub struct TabShortcutPlugin;

impl Plugin for TabShortcutPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TabShortcut>()
            .add_systems(PreUpdate, observe_windows);
    }
}

/// A primary window whose Tab presses [`on_tab`] handles.
#[derive(Component)]
struct TabObserved;

/// Picks up primary windows by a system: the app's can exist before this plugin's observers do.
fn observe_windows(
    windows: Query<Entity, (With<PrimaryWindow>, Without<TabObserved>)>,
    mut commands: Commands,
) {
    for w in &windows {
        commands.entity(w).insert(TabObserved).observe(on_tab);
    }
}

/// Whether Tab is the app's shortcut ([`TabShortcutPressed`]) where no text field or dialog
/// has the focus.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TabShortcut(pub bool);

/// Tab was pressed as the app's shortcut.
#[derive(Event, Debug, Clone, Copy)]
pub struct TabShortcutPressed;

/// Whether `e` is a text field or inside a dialog.
fn in_field_or_dialog(
    e: Entity,
    fields: &Query<(), With<KeyboardField>>,
    dialogs: &Query<(), With<DialogRoot>>,
    parents: &Query<&ChildOf>,
) -> bool {
    fields.contains(e)
        || std::iter::once(e)
            .chain(parents.iter_ancestors(e))
            .any(|a| dialogs.contains(a))
}

#[allow(clippy::too_many_arguments)]
fn on_tab(
    mut event: On<FocusedInput<KeyboardInput>>,
    nav: TabNavigation,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
    keys: Res<ButtonInput<KeyCode>>,
    shortcut: Res<TabShortcut>,
    (fields, dialogs, parents): (
        Query<(), With<KeyboardField>>,
        Query<(), With<DialogRoot>>,
        Query<&ChildOf>,
    ),
    mut commands: Commands,
) {
    let key = &event.input;
    if key.shortcut_code() != KeyCode::Tab || key.state != ButtonState::Pressed || key.repeat {
        return;
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let busy = focus
        .get()
        .is_some_and(|e| in_field_or_dialog(e, &fields, &dialogs, &parents));
    if shortcut.0 && !shift && !busy {
        event.propagate(false);
        focus.clear();
        visible.0 = false;
        commands.trigger(TabShortcutPressed);
        return;
    }
    let action = if shift {
        NavAction::Previous
    } else {
        NavAction::Next
    };
    match nav.navigate(&focus, action) {
        Ok(next) => {
            event.propagate(false);
            focus.set(next, FocusCause::Navigated);
            visible.0 = true;
        }
        Err(TabNavigationError::NoTabGroupForCurrentFocus { new_focus, .. }) => {
            event.propagate(false);
            focus.set(new_focus, FocusCause::Navigated);
            visible.0 = true;
        }
        Err(e) => warn!("Tab navigation error: {e}"),
    }
}
