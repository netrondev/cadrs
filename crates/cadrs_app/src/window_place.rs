//! The window's place ([`cadrs_core::window_place`]): with Preferences › Interface › *Remember
//! size and position* on, it is put back at start and kept as it changes.
//!
//! Whether that preference is on or not, a window that no monitor shows any of (its monitor
//! unplugged, or reported gone while cadrs runs) is moved to the main monitor.
//!
//! Wayland lets no app read or set its window's position: there only the size and maximized are
//! put back, and the move to the main monitor doesn't happen.

use std::time::Duration;

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;
use cadrs_core::window_place::{Monitor, Rect, WindowPlace, fit, worth_keeping};
use winit::dpi::{PhysicalPosition, PhysicalSize};

use crate::DocumentStore;
use crate::preferences_ui::LocalPreferences;

/// How often the window's place is read and the monitors listed. A new place is written once two
/// reads in a row find it, so a drag writes once, at its end.
const CHECK_EVERY: Duration = Duration::from_secs(1);

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Placing>()
        .add_systems(Update, follow)
        .add_systems(Last, keep_on_exit);
}

#[derive(Resource, Default)]
struct Placing {
    /// The kept place was put back (or there was none to put back).
    restored: bool,
    /// The place last written, or read at start.
    kept: Option<WindowPlace>,
    /// A place read once, written if the next read finds it again.
    pending: Option<WindowPlace>,
    /// When the monitors were last checked.
    checked: Option<Duration>,
}

/// What winit says of the window now.
struct Seen {
    rect: Option<Rect>,
    maximized: bool,
    minimized: bool,
    monitors: Vec<Monitor>,
}

fn monitors(w: &winit::window::Window) -> Vec<Monitor> {
    let primary = w.primary_monitor();
    w.available_monitors()
        .map(|m| {
            let p = m.position();
            let s = m.size();
            Monitor {
                rect: Rect {
                    x: p.x,
                    y: p.y,
                    width: s.width,
                    height: s.height,
                },
                primary: primary.as_ref() == Some(&m),
            }
        })
        .collect()
}

fn seen(w: &winit::window::Window) -> Seen {
    let size = w.inner_size();
    Seen {
        // Err on Wayland, which never tells an app where its window is.
        rect: w.outer_position().ok().map(|p| Rect {
            x: p.x,
            y: p.y,
            width: size.width,
            height: size.height,
        }),
        maximized: w.is_maximized(),
        minimized: w.is_minimized().unwrap_or(false),
        monitors: monitors(w),
    }
}

fn put(w: &winit::window::Window, place: WindowPlace) {
    let r = place.rect;
    w.set_outer_position(PhysicalPosition::new(r.x, r.y));
    let _ = w.request_inner_size(PhysicalSize::new(r.width, r.height));
    if place.maximized {
        w.set_maximized(true);
    }
}

/// `WINIT_WINDOWS` is thread-local and only filled on the main thread: the marker keeps this
/// system there.
fn follow(
    windows: Query<Entity, With<PrimaryWindow>>,
    prefs: Res<LocalPreferences>,
    store: Option<Res<DocumentStore>>,
    time: Res<Time<Real>>,
    mut placing: ResMut<Placing>,
    _main_thread: NonSendMarker,
) {
    let Ok(entity) = windows.single() else { return };
    let remember = prefs.0.remember_window;
    let now = time.elapsed();
    let root = store.as_ref().map(|s| s.0.root().to_path_buf());
    WINIT_WINDOWS.with_borrow(|ww| {
        // Not made yet, or headless.
        let Some(w) = ww.get_window(entity) else {
            return;
        };
        let w: &winit::window::Window = w;
        if !placing.restored {
            placing.restored = true;
            let kept = root.as_deref().and_then(WindowPlace::load);
            placing.kept = kept;
            if remember
                && let Some(kept) = kept
                && let Some(place) = fit(kept, &monitors(w))
            {
                put(w, place);
            }
            placing.checked = Some(now);
            return;
        }
        if placing.checked.is_some_and(|t| now < t + CHECK_EVERY) {
            return;
        }
        placing.checked = Some(now);
        let s = seen(w);
        if s.minimized {
            return;
        }
        // Wholly off every monitor (one unplugged under it): onto the main one.
        if !s.maximized
            && let Some(rect) = s.rect
            && !s.monitors.is_empty()
            && !s.monitors.iter().any(|m| overlaps(rect, m.rect))
        {
            if let Some(place) = fit(
                WindowPlace {
                    rect,
                    maximized: false,
                },
                &s.monitors,
            ) {
                put(w, place);
            }
            return;
        }
        if !remember {
            return;
        }
        let place = match (s.maximized, s.rect) {
            // Maximized: the place it returns to keeps, and it is maximized again there.
            (true, _) => Some(WindowPlace {
                maximized: true,
                ..placing.kept.unwrap_or_default()
            }),
            (false, Some(rect)) if worth_keeping(rect, &s.monitors) => Some(WindowPlace {
                rect,
                maximized: false,
            }),
            // Wayland: only the size is known; the kept position stays.
            (false, None) => Some(WindowPlace {
                rect: Rect {
                    width: w.inner_size().width,
                    height: w.inner_size().height,
                    ..placing.kept.map(|k| k.rect).unwrap_or_default()
                },
                maximized: false,
            }),
            _ => None,
        };
        let Some(place) = place.filter(|p| Some(*p) != placing.kept) else {
            placing.pending = None;
            return;
        };
        if placing.pending == Some(place) {
            write(root.as_deref(), place);
            placing.kept = Some(place);
            placing.pending = None;
        } else {
            placing.pending = Some(place);
        }
    });
}

/// Whether `a` and `b` share any area.
fn overlaps(a: Rect, b: Rect) -> bool {
    let (ax, ay, bx, by) = (
        i64::from(a.x),
        i64::from(a.y),
        i64::from(b.x),
        i64::from(b.y),
    );
    ax < bx + i64::from(b.width)
        && bx < ax + i64::from(a.width)
        && ay < by + i64::from(b.height)
        && by < ay + i64::from(a.height)
}

fn write(root: Option<&std::path::Path>, place: WindowPlace) {
    if let Some(root) = root
        && let Err(e) = place.save(root)
    {
        warn!("cannot keep the window's place: {e}");
    }
}

/// A place still settling when cadrs closes is written then.
fn keep_on_exit(
    mut exit: MessageReader<AppExit>,
    store: Option<Res<DocumentStore>>,
    mut placing: ResMut<Placing>,
) {
    if exit.read().next().is_none() {
        return;
    }
    if let Some(place) = placing.pending.take() {
        write(store.as_ref().map(|s| s.0.root()), place);
    }
}
