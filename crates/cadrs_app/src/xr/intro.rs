//! The controls, shown on the monitor from the app menu's **VR controls**, and the first time in
//! VR the few of them that a first part takes, with the choice of the hand that points. They are
//! told by "pointing hand" and "other hand", "lower" and "upper" button, which holds for either hand and every
//! controller (Touch's A and X are both the lower).

use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy::ui_widgets::Activate;
use cadrs_ui::i18n::tr;
use cadrs_ui::prelude::*;
use cadrs_ui::{Button, Checkbox, CheckboxChange, Dialog, DialogClose, DialogRoot};

use super::input::Side;
use super::vr_on;
use crate::preferences_ui::LocalPreferences;

/// The dialog's width (px).
const WIDTH: f32 = 1040.0;
/// Its text's size (px): it is the first thing read in the headset, on a monitor over a metre
/// off, by someone who has not found out yet how to come nearer.
const TEXT: f32 = 22.0;
/// Its button's size (px): the first thing aimed at.
const DONE: Vec2 = Vec2::new(200.0, 48.0);

/// The first time's rows: what to do first, and the least it takes. Each a catalog key.
const FIRST: [&str; 4] = [
    "vr-intro-begin",
    "vr-intro-size",
    "vr-intro-turn",
    "vr-intro-more",
];
/// The dialog's rows from the menu.
const ROWS: [&str; 7] = [
    "vr-intro-point",
    "vr-intro-shelf",
    "vr-intro-model",
    "vr-intro-grip",
    "vr-intro-stick",
    "vr-intro-other",
    "vr-intro-pointing",
];

pub(super) fn build(app: &mut App) {
    app.add_observer(on_activate)
        .add_observer(on_left_handed)
        .add_systems(Update, first_time.run_if(vr_on));
}

/// The hand that does not point: it talks, carries the wrist panel and places the model.
pub fn other_hand(world: &World) -> Side {
    other_of(world.get_resource::<LocalPreferences>())
}

/// [`other_hand`] from the preferences.
pub fn other_of(prefs: Option<&LocalPreferences>) -> Side {
    if prefs.is_some_and(|p| p.0.vr.left_handed) {
        Side::Right
    } else {
        Side::Left
    }
}

/// The hand that points, from the preferences.
pub fn pointing_of(prefs: Option<&LocalPreferences>) -> Side {
    match other_of(prefs) {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

/// Once, the first time in VR (when the preferences are in): the controls.
fn first_time(
    prefs: Option<Res<LocalPreferences>>,
    mut done: Local<bool>,
    mut commands: Commands,
) {
    let Some(prefs) = prefs else { return };
    if *done {
        return;
    }
    *done = true;
    if !prefs.0.vr.intro_seen {
        commands.queue(|w: &mut World| {
            show(w, "vr-intro-first-title", &FIRST);
            w.resource_mut::<LocalPreferences>().0.vr.intro_seen = true;
            crate::preferences_ui::save(w);
        });
    }
}

/// Opens the controls.
pub fn open(world: &mut World) {
    show(world, "vr-intro-title", &ROWS);
}

fn show(world: &mut World, title: &str, rows: &'static [&'static str]) {
    let mut q = world.query_filtered::<&Name, With<DialogRoot>>();
    if q.iter(world).any(|n| n.as_str() == "vr-intro") {
        return;
    }
    let left = world
        .get_resource::<LocalPreferences>()
        .is_some_and(|p| p.0.vr.left_handed);
    let theme = world.resource::<Theme>().clone();
    let t = theme.clone();
    let dialog = Dialog::new("vr-intro")
        .title(tr(title))
        .width(WIDTH)
        .body(move |b| {
            // The rows wrap inside the body's padding (the dialog's `space[4]` either side).
            let row = WIDTH - 2.0 * t.space[4];
            b.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|c| {
                for key in rows.iter().copied() {
                    c.spawn((
                        t.text(tr(key), TEXT, FontWeight::NORMAL, t.foreground),
                        Node {
                            max_width: Val::Px(row),
                            ..default()
                        },
                        Name::new(key),
                    ))
                    // (The theme's text keeps to one line.)
                    .insert(TextLayout::default());
                }
                c.spawn(
                    Checkbox::new("vr-intro-left-handed")
                        .label(tr("vr-intro-left-handed"))
                        .checked(left)
                        .build(&t),
                );
            });
        })
        .footer(move |f| {
            f.spawn(
                Button::new("vr-intro-done")
                    .label(tr("vr-intro-done"))
                    .primary()
                    .build(&theme),
            );
        });
    let theme = world.resource::<Theme>().clone();
    world.spawn(dialog.build(&theme));
    world.flush();
    let mut named = world.query::<(Entity, &Name)>();
    let (mut left, mut done) = (None, None);
    for (e, n) in named.iter(world) {
        match n.as_str() {
            "vr-intro-left-handed" => left = Some(e),
            "vr-intro-done" => done = Some(e),
            _ => {}
        }
    }
    for e in [left, done].into_iter().flatten() {
        super::label_size(world, e, TEXT);
    }
    if let Some(mut n) = done.and_then(|e| world.get_mut::<Node>(e)) {
        n.width = Val::Px(DONE.x);
        n.height = Val::Px(DONE.y);
        n.justify_content = JustifyContent::Center;
    }
    // (The footer is made for a button of a dialog's usual size.)
    let footer = done
        .and_then(|e| world.get::<ChildOf>(e))
        .map(ChildOf::parent);
    if let Some(mut n) = footer.and_then(|e| world.get_mut::<Node>(e)) {
        n.height = Val::Auto;
    }
}

/// Puts the controls away: with their button, or when the hand does as they say and chooses
/// something on the shelf (they would lie over the board it draws on next).
pub(super) fn close(world: &mut World) {
    let mut roots = world.query_filtered::<(Entity, &Name), With<DialogRoot>>();
    let open: Vec<Entity> = roots
        .iter(world)
        .filter(|(_, n)| n.as_str() == "vr-intro")
        .map(|(e, _)| e)
        .collect();
    for entity in open {
        world.trigger(DialogClose { entity });
    }
}

fn on_activate(a: On<Activate>, names: Query<&Name>, mut commands: Commands) {
    if names.get(a.entity).map(Name::as_str) == Ok("vr-intro-done") {
        commands.queue(close);
    }
}

fn on_left_handed(ev: On<CheckboxChange>, names: Query<&Name>, mut commands: Commands) {
    if names.get(ev.entity).map(Name::as_str) != Ok("vr-intro-left-handed") {
        return;
    }
    let on = ev.checked;
    commands.queue(move |w: &mut World| {
        w.resource_mut::<LocalPreferences>().0.vr.left_handed = on;
        crate::preferences_ui::save(w);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Right-handed (the default, and with no preferences yet) the left hand talks and carries
    /// the wrist panel; left-handed, the right one.
    #[test]
    fn the_other_hand_follows_the_pointing_hand() {
        assert_eq!(other_of(None), Side::Left);
        let mut p = LocalPreferences(Default::default());
        assert_eq!(other_of(Some(&p)), Side::Left);
        p.0.vr.left_handed = true;
        assert_eq!(other_of(Some(&p)), Side::Right);
    }
}
