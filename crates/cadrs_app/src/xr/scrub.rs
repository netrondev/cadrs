//! A run played on the wrist: the operator, away from the monitor, plays a toolpath's preview
//! from the panel on the other hand. Whoever previews a run (the CAM Studio's preview, in its
//! own crate) shows it here every frame ([`WristRun::shown`]) and takes back what the wrist asks
//! ([`WristRun::asked`]). The wrist draws the progress with the run's collisions as red ticks,
//! Run/Pause and Next collision; pointing at the wrist and pushing a thumbstick sideways scrubs.

use bevy::prelude::*;
use cadrs_ui::{Theme, i18n::tr};

use super::input::{Aim, Aiming, STICK_OFF, VrHand};
use super::wrist::{WRIST_PAD, WristPanel};

/// How much of a run a thumbstick pushed all the way scrubs a second: the whole run in four.
pub const SCRUB_PER_SEC: f64 = 0.25;
/// The progress bar's height in the wrist's image (px).
pub const BAR_HEIGHT: f32 = 14.0;
/// A collision's tick on it (px wide).
pub const TICK_WIDTH: f32 = 3.0;

/// The run the wrist shows, and what it asks of it.
#[derive(Resource, Default)]
pub struct WristRun {
    /// Set every frame while a run is previewed; `None` when there is none.
    pub shown: Option<RunShown>,
    /// What the wrist asked since the previewer last took it.
    pub asked: Vec<RunAsk>,
}

/// A previewed run as the wrist shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunShown {
    /// "Rough 1", "Setup 1".
    pub label: String,
    /// How far it has played (0 to 1).
    pub fraction: f64,
    pub playing: bool,
    /// Where its collisions are (0 to 1).
    pub collisions: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RunAsk {
    /// Go to this fraction of the run (paused).
    Seek(f64),
    /// Run, or pause.
    Play,
    /// Go to the next collision and pause there.
    NextCollision,
}

#[derive(Component)]
struct RunRow;
#[derive(Component)]
struct RunFill;
#[derive(Component)]
struct RunTrack;
#[derive(Component)]
struct RunTick;
#[derive(Component)]
struct RunLabel;

pub(super) fn build(app: &mut App) {
    app.init_resource::<WristRun>()
        .add_observer(on_button)
        .add_systems(
            Update,
            (scrub.after(super::input::Systems), show).run_if(super::vr_on),
        );
}

/// The wrist's run row (hidden until a run is previewed).
pub(super) fn row(theme: &Theme) -> impl Bundle {
    let button = |key: &'static str| {
        cadrs_ui::Button::new(key)
            .label(tr(key))
            .small()
            .build(theme)
    };
    (
        Name::new("vr-run"),
        RunRow,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(WRIST_PAD / 2.0),
            flex_shrink: 0.0,
            display: Display::None,
            ..default()
        },
        children![
            (
                RunLabel,
                Text::new(""),
                TextFont::from_font_size(super::wrist::WRIST_FONT),
                TextColor(theme.foreground),
            ),
            (
                Name::new("vr-run-track"),
                RunTrack,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(BAR_HEIGHT),
                    ..default()
                },
                BackgroundColor(theme.border),
                children![(
                    RunFill,
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(theme.primary),
                )],
            ),
            (
                Node {
                    column_gap: Val::Px(WRIST_PAD / 2.0),
                    ..default()
                },
                children![button("vr-run-play"), button("vr-run-collision")],
            ),
        ],
    )
}

fn on_button(a: On<bevy::ui_widgets::Activate>, names: Query<&Name>, mut run: ResMut<WristRun>) {
    let ask = match names.get(a.entity).map(Name::as_str) {
        Ok("vr-run-play") => RunAsk::Play,
        Ok("vr-run-collision") => RunAsk::NextCollision,
        _ => return,
    };
    if run.shown.is_some() {
        run.asked.push(ask);
    }
}

/// A hand pointing at the wrist with its stick pushed sideways scrubs the run.
fn scrub(
    hands: Query<(&VrHand, &Aiming)>,
    wrists: Query<Entity, With<WristPanel>>,
    time: Res<Time>,
    mut run: ResMut<WristRun>,
) {
    let Some(from) = run.shown.as_ref().map(|s| s.fraction) else {
        return;
    };
    let Some(wrist) = wrists.iter().next() else {
        return;
    };
    for (hand, aiming) in &hands {
        if let Aim::Panel { panel, .. } = aiming.0
            && panel == wrist
            && hand.stick.x.abs() > STICK_OFF
        {
            let to = scrubbed(from, hand.stick.x, time.delta_secs_f64());
            if let Some(s) = run.shown.as_mut() {
                s.fraction = to;
            }
            run.asked.push(RunAsk::Seek(to));
            return;
        }
    }
}

/// Where a run at `from` gets to with a stick pushed `x` (−1 to 1) for `dt` seconds.
pub fn scrubbed(from: f64, x: f32, dt: f64) -> f64 {
    (from + f64::from(x) * SCRUB_PER_SEC * dt).clamp(0.0, 1.0)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    run: Res<WristRun>,
    theme: Res<Theme>,
    mut rows: Query<&mut Node, (With<RunRow>, Without<RunFill>)>,
    mut fills: Query<&mut Node, (With<RunFill>, Without<RunRow>)>,
    mut labels: Query<&mut Text, With<RunLabel>>,
    tracks: Query<(Entity, Option<&Children>), With<RunTrack>>,
    ticks: Query<&Node, (With<RunTick>, Without<RunRow>, Without<RunFill>)>,
    mut buttons: Query<(&Name, &Children)>,
    mut texts: Query<&mut Text, Without<RunLabel>>,
    mut last: Local<Option<RunShown>>,
) {
    if run.shown == *last {
        return;
    }
    last.clone_from(&run.shown);
    let display = if run.shown.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for mut n in &mut rows {
        n.display = display;
    }
    let Some(s) = &run.shown else { return };
    for mut n in &mut fills {
        n.width = Val::Percent((s.fraction * 100.0) as f32);
    }
    for mut t in &mut labels {
        t.0 = format!("{} · {:.0}%", s.label, s.fraction * 100.0);
    }
    // The ticks again when the collisions changed.
    for (track, children) in &tracks {
        let had: Vec<f32> = children
            .into_iter()
            .flatten()
            .filter_map(|c| ticks.get(*c).ok())
            .filter_map(|n| match n.left {
                Val::Percent(p) => Some(p),
                _ => None,
            })
            .collect();
        let want: Vec<f32> = s.collisions.iter().map(|f| (f * 100.0) as f32).collect();
        if had == want {
            continue;
        }
        for c in children.into_iter().flatten() {
            if ticks.contains(*c) {
                commands.entity(*c).despawn();
            }
        }
        for p in want {
            commands.spawn((
                RunTick,
                ChildOf(track),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(p),
                    width: Val::Px(TICK_WIDTH),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(theme.danger),
            ));
        }
    }
    // Run or Pause, as it is.
    let label = tr(if s.playing {
        "vr-run-pause"
    } else {
        "vr-run-play"
    });
    for (name, children) in &mut buttons {
        if name.as_str() != "vr-run-play" {
            continue;
        }
        for c in children {
            if let Ok(mut t) = texts.get_mut(*c)
                && t.0 != label
            {
                t.0.clone_from(&label);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All the way right for a second plays a quarter on; it stops at the ends.
    #[test]
    fn a_stick_scrubs_a_quarter_a_second() {
        assert!((scrubbed(0.5, 1.0, 1.0) - 0.75).abs() < 1e-12);
        assert!((scrubbed(0.5, -0.5, 1.0) - 0.375).abs() < 1e-12);
        assert_eq!(scrubbed(0.9, 1.0, 1.0), 1.0);
        assert_eq!(scrubbed(0.1, -1.0, 1.0), 0.0);
    }
}
