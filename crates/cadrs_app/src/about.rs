//! *About cadrs* (the app menu's item) and the licence notice shown as cadrs starts: one dialog,
//! saying which version this is, how cadrs is licensed, and that the kernel has parts derived
//! from Open CASCADE Technology, whose copyright notice, licence (LGPL-2.1) and rights it gives
//! (issue #960; `crates/cadrs_kernel/NOTICE` lists the parts).
//!
//! It opens at every start of a person's own run, the app's and the browser's
//! ([`LicenceNoticeAtStart`], which their `main`s insert: a scenario has nobody to tell), until
//! *Don't show this at startup* is ticked. The notice itself is in English in every language, so
//! its wording stays exact.

use bevy::prelude::*;
use bevy::text::{FontWeight, Justify, LineBreak};
use bevy::ui_widgets::{Activate, ScrollArea};
use cadrs_ui::i18n::tr;
use cadrs_ui::prelude::*;
use cadrs_ui::{Button, Checkbox, CheckboxChange, Dialog, DialogClose};

use crate::preferences_ui::LocalPreferences;

/// The notice's edition: a later one, whose text says something new, is shown again to those
/// who turned this one off.
pub const NOTICE_EDITION: u32 = 1;

/// The texts the dialog's buttons open.
const LGPL: &str = "https://github.com/netrondev/cadrs/blob/main/LICENSE-LGPL-2.1";
const EXCEPTION: &str = "https://github.com/netrondev/cadrs/blob/main/LICENSE-OCCT-EXCEPTION";
const NOTICE: &str = "https://github.com/netrondev/cadrs/blob/main/crates/cadrs_kernel/NOTICE";

/// How cadrs is licensed, a paragraph each.
const LICENCE: &[&str] = &[
    "cadrs is free software, licensed under MIT or Apache-2.0, at your option, except for the \
     parts described here.",
    "cadrs_kernel, the modeling kernel in this app, contains code derived from Open CASCADE \
     Technology (OCCT). Copyright (c) 1993-1999 Matra Datavision, copyright (c) 1999-2014 OPEN \
     CASCADE SAS, and other contributors. Those parts are licensed under the GNU Lesser General \
     Public License, version 2.1 (LGPL-2.1), with the Open CASCADE exception, not under MIT or \
     Apache-2.0.",
    "The main parts identified so far are in the offsetting of wires, the repair of faces, the \
     dividing of faces, the matching of loft sections and the choice of default axes. The review \
     isn't finished, so there may be more. The notice lists each part and the OCCT file it comes \
     from.",
    "You may change those parts and use cadrs with your changed version, and reverse engineer \
     cadrs to debug such changes. The complete source, with the scripts that build it, is on \
     GitHub.",
    "Releases v0.1.6 to v0.2.12 contain the same code and were published without this notice. \
     The same terms apply to those parts of them.",
    "cadrs and the parts derived from OCCT come without any warranty; see the licences.",
];

/// Shows the licence notice as the app starts (a person's runs only).
#[derive(Resource)]
pub struct LicenceNoticeAtStart;

pub struct AboutPlugin;

impl Plugin for AboutPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            notice_at_start.run_if(resource_exists::<LicenceNoticeAtStart>),
        );
    }
}

#[derive(Component)]
struct AboutDialog;

/// Opens the notice once the app can show it, unless the person turned it off.
fn notice_at_start(
    theme: Option<Res<Theme>>,
    prefs: Res<LocalPreferences>,
    mut commands: Commands,
) {
    if theme.is_none() {
        return;
    }
    commands.remove_resource::<LicenceNoticeAtStart>();
    if prefs.0.licence_notice_off < NOTICE_EDITION {
        commands.queue(|world: &mut World| open(world, tr("about-notice-title")));
    }
}

/// Opens *About cadrs* (the app menu's item).
pub fn open_about(world: &mut World) {
    open(world, tr("about-title"));
}

fn open(world: &mut World, title: String) {
    if world
        .query_filtered::<(), With<AboutDialog>>()
        .iter(world)
        .next()
        .is_some()
    {
        return;
    }
    let theme = world.resource::<Theme>().clone();
    let off = world.resource::<LocalPreferences>().0.licence_notice_off >= NOTICE_EDITION;
    let (tb, tf) = (theme.clone(), theme.clone());
    world.commands().spawn((
        Dialog::new("about-dialog")
            .title(title)
            .width(640.0)
            .body(move |b| {
                b.spawn(tb.text(
                    format!("cadrs v{}", crate::build_info::version()),
                    tb.font_lg,
                    FontWeight::SEMIBOLD,
                    tb.foreground,
                ));
                b.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|pane| {
                    let list = pane
                        .spawn((
                            Name::new("about-licence"),
                            ScrollArea,
                            cadrs_ui::scrollbar::ScrollGutter(16.0),
                            Node {
                                flex_direction: FlexDirection::Column,
                                max_height: Val::Px(380.0),
                                row_gap: Val::Px(10.0),
                                overflow: Overflow::scroll_y(),
                                ..default()
                            },
                        ))
                        .with_children(|n| {
                            for text in LICENCE {
                                n.spawn(tb.text(
                                    *text,
                                    tb.font_base,
                                    FontWeight::NORMAL,
                                    tb.foreground,
                                ))
                                .insert(TextLayout::new(Justify::Left, LineBreak::WordBoundary));
                            }
                        })
                        .id();
                    pane.spawn(cadrs_ui::vertical_scrollbar(
                        &tb,
                        "about-licence-scrollbar",
                        list,
                    ));
                });
                b.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(8.0),
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    for (name, label, url) in [
                        ("about-lgpl", "LGPL-2.1".to_string(), LGPL),
                        ("about-exception", "OCCT exception".to_string(), EXCEPTION),
                        ("about-notice", "NOTICE".to_string(), NOTICE),
                        (
                            "about-occt",
                            "Open CASCADE Technology".to_string(),
                            "https://github.com/Open-Cascade-SAS/OCCT",
                        ),
                        ("about-source", tr("about-source"), crate::GITHUB),
                    ] {
                        row.spawn((
                            Button::new(name).label(label).build(&tb),
                            observe(move |_: On<Activate>| crate::open_url(url)),
                        ));
                    }
                });
            })
            .footer(move |f| {
                f.spawn((
                    Checkbox::new("about-notice-off")
                        .label(tr("about-notice-off"))
                        .checked(off)
                        .build(&tf),
                    observe(|ev: On<CheckboxChange>, mut commands: Commands| {
                        let edition = if ev.checked { NOTICE_EDITION } else { 0 };
                        commands.queue(move |world: &mut World| {
                            crate::preferences_ui::set_licence_notice_off(world, edition)
                        });
                    }),
                ));
                f.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                });
                f.spawn((
                    Button::new("about-ok")
                        .label(tr("common-ok"))
                        .primary()
                        .build(&tf),
                    observe(
                        |_: On<Activate>,
                         q: Query<Entity, With<AboutDialog>>,
                         mut commands: Commands| {
                            for e in &q {
                                commands.trigger(DialogClose { entity: e });
                            }
                        },
                    ),
                ));
            })
            .build(&theme),
        AboutDialog,
    ));
    world.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The notice names OCCT, its copyright holders and its licence (issue #960).
    #[test]
    fn the_notice_says_whose_code_it_is_and_its_licence() {
        let text = LICENCE.join("\n");
        for part in [
            "cadrs_kernel",
            "derived from Open CASCADE Technology (OCCT)",
            "Matra Datavision",
            "OPEN CASCADE SAS",
            "other contributors",
            "LGPL-2.1",
            "Open CASCADE exception",
            "not under MIT or Apache-2.0",
        ] {
            assert!(text.contains(part), "the notice doesn't say {part:?}");
        }
    }
}
