//! A size that fits, when the one typed for a fillet, a chamfer or a shell is too large: found by
//! building the part with smaller ones, and offered on the shelf.

use bevy::prelude::*;
use cadrs_core::applied::{ChamferType, FilletType};
use cadrs_core::rebuild::Pending;
use cadrs_core::{Feature, FeatureId, FeatureKind};
use cadrs_sketch::units::{Quantity, Units};

use super::vr_on;
use crate::parts::PartCache;

/// The round numbers of a decade that are tried.
const ROUND: [f64; 10] = [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0];
/// How many decades below the size typed.
const DECADES: i32 = 2;

/// The search for the size that fits the feature being edited.
#[derive(Resource, Default)]
struct Fits {
    /// The feature, and the rebuild it failed in.
    of: Option<(FeatureId, u64)>,
    /// The features up to it, itself last.
    features: Vec<Feature>,
    /// The sizes left to try (mm), smallest first.
    sizes: Vec<f64>,
    /// The one being tried, by its place in `sizes`.
    job: Option<(usize, Pending)>,
    /// The largest that was built so far.
    found: Option<f64>,
}

pub(super) fn build(app: &mut App) {
    app.init_resource::<Fits>()
        .init_resource::<Given>()
        .add_systems(Update, (look, give_way).chain().run_if(vr_on));
}

/// The new feature whose size nobody has typed yet, and that size (mm): the one it began with.
#[derive(Resource, Default)]
struct Given(Option<(FeatureId, f64)>);

/// The size the edited feature has, while it is the one the program gave it.
fn given(world: &World) -> Option<(FeatureId, f64)> {
    let s = world
        .get_resource::<crate::applied::AppliedSession>()
        .filter(|s| s.is_new)?;
    let doc = world.get_resource::<crate::ActiveDocument>()?;
    let mm = size(&doc.active_element()?.feature(s.feature)?.kind)?;
    match world.resource::<Given>().0 {
        Some((f, was)) if f == s.feature && was != mm => None,
        _ => Some((s.feature, mm)),
    }
}

/// A size nobody chose gives way to one that fits: a thin face taken for a fillet was told that
/// 5 mm is too large before anything was typed.
fn give_way(world: &mut World) {
    let now = given(world);
    if world.contains_resource::<crate::applied::AppliedSession>() {
        if now.is_some() && world.resource::<Given>().0 != now {
            world.insert_resource(Given(now));
        }
    } else if world.resource::<Given>().0.is_some() {
        world.insert_resource(Given(None));
    }
    let Some((feature, _)) = now else { return };
    let fits = world.resource::<Fits>();
    let done = fits.sizes.is_empty() && fits.job.is_none();
    if let Some(mm) = fits
        .found
        .filter(|_| done && fits.of.is_some_and(|(f, _)| f == feature))
    {
        // (Found once: the rebuild it starts begins the search again if it must.)
        world.resource_mut::<Fits>().found = None;
        world.insert_resource(Given(Some((feature, mm))));
        crate::extrude::with_the_last_step(world, |world| set(world, mm));
    }
}

/// A size that fits is still looked for in place of one nobody chose: nothing is wrong yet.
pub(super) fn settling(world: &World) -> bool {
    let fits = world.resource::<Fits>();
    given(world).is_some() && (fits.job.is_some() || !fits.sizes.is_empty())
}

/// The largest round number under `mm`, in the workspace's unit (mm).
pub(super) fn round_under(mm: f64, units: Units) -> Option<f64> {
    round_below(units.to_unit(mm))
        .last()
        .map(|r| units.to_mm(*r))
}

/// The one size (mm) `kind` is made by.
fn size(kind: &FeatureKind) -> Option<f64> {
    match kind {
        FeatureKind::Fillet(f) if f.kind != FilletType::FullRound => Some(f.size),
        FeatureKind::Chamfer(c) if c.kind == ChamferType::EqualDistance => Some(c.distance),
        FeatureKind::Shell(s) => Some(s.thickness),
        _ => None,
    }
}

fn set_size(kind: &mut FeatureKind, mm: f64, units: Units) {
    let text = units.with_unit(mm, Quantity::Length);
    match kind {
        FeatureKind::Fillet(f) => (f.size, f.size_expr) = (mm, text),
        FeatureKind::Chamfer(c) => (c.distance, c.distance_expr) = (mm, text),
        FeatureKind::Shell(s) => (s.thickness, s.thickness_expr) = (mm, text),
        _ => {}
    }
}

/// The round numbers under `size`, smallest first (all in the workspace's unit).
fn round_below(size: f64) -> Vec<f64> {
    if !(size.is_finite() && size > 0.0) {
        return Vec::new();
    }
    let decade = size.log10().floor() as i32;
    let least = size / 10f64.powi(DECADES);
    (decade - DECADES..=decade)
        .flat_map(|d| {
            // (Divided for the small ones: 3 / 10 is 0.3, and 3 × 0.1 isn't.)
            ROUND.map(|r| {
                if d < 0 {
                    r / 10f64.powi(-d)
                } else {
                    r * 10f64.powi(d)
                }
            })
        })
        .filter(|r| (least..size).contains(r))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn look(
    session: Option<Res<crate::applied::AppliedSession>>,
    doc: Option<Res<crate::ActiveDocument>>,
    cache: Res<PartCache>,
    over: Res<crate::parts::PartOverride>,
    units: Res<crate::WorkspaceUnits>,
    mut fits: ResMut<Fits>,
    mut pending: ResMut<cadrs_ui::PendingWork>,
    mut why: ResMut<cadrs_ui::PendingWhy>,
) {
    let failed = session
        .map(|s| s.feature)
        .filter(|f| cache.errors.contains_key(f));
    let Some(feature) = failed else {
        if fits.of.is_some() {
            *fits = Fits::default();
        }
        return;
    };
    // (The error shown is of the rebuild before.)
    if cache.rebuilding {
        return;
    }
    let of = Some((feature, cache.builds));
    if fits.of != of {
        *fits = Fits { of, ..default() };
        let Some(el) = doc.as_ref().and_then(|d| d.active_element()) else {
            return;
        };
        let mut features = crate::parts::effective_features(&el.active_features(), &over);
        let Some(at) = features.iter().position(|f| f.id == feature) else {
            return;
        };
        features.truncate(at + 1);
        // (Still waiting for a pick: no size makes it.)
        if let Some(mm) = size(&features[at].kind).filter(|_| features[at].is_valid()) {
            fits.sizes = round_below(units.0.to_unit(mm))
                .into_iter()
                .map(|r| units.0.to_mm(r))
                .collect();
        }
        fits.features = features;
    }
    let built = match &mut fits.job {
        Some((at, job)) => match job.poll() {
            Some(build) => Some((*at, build.error(feature).is_none() && !build.stopped)),
            None => {
                pending.0 = true;
                why.add("a size that fits");
                return;
            }
        },
        None => None,
    };
    if let Some((at, fine)) = built {
        fits.job = None;
        if fine {
            fits.found = Some(fits.sizes[at]);
            fits.sizes.drain(..=at);
        } else {
            fits.sizes.truncate(at);
        }
    }
    // (Halving what is left: a size under one that fits need not be tried.)
    let at = fits.sizes.len() / 2;
    let Some(&mm) = fits.sizes.get(at) else {
        return;
    };
    let mut features = fits.features.clone();
    if let Some(f) = features.last_mut() {
        set_size(&mut f.kind, mm, units.0);
    }
    fits.job = Some((at, cadrs_core::rebuild::request(features)));
    pending.0 = true;
}

/// The size that is too large and the one that fits in its place, as they are written, once
/// that is known.
pub(super) fn instead(world: &World) -> Option<(String, String)> {
    let fits = world.get_resource::<Fits>()?;
    let mm = fits
        .found
        .filter(|_| fits.sizes.is_empty() && fits.job.is_none())?;
    let units = world.get_resource::<crate::WorkspaceUnits>()?.0;
    let large = size(&fits.features.last()?.kind)?;
    Some((
        units.with_unit(large, Quantity::Length),
        units.with_unit(mm, Quantity::Length),
    ))
}

/// Gives the feature being edited the size that fits.
pub(super) fn take(world: &mut World) {
    if let Some(mm) = world.resource::<Fits>().found {
        set(world, mm);
    }
}

fn set(world: &mut World, mm: f64) {
    let units = world.resource::<crate::WorkspaceUnits>().0;
    crate::applied::change_kind(world, "Size", |k| set_size(k, mm, units));
    super::keypad::follow(world, &units.with_unit(mm, Quantity::Length));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is tried is round, smaller than what failed, and in order.
    #[test]
    fn smaller_round_sizes_are_tried() {
        for size in [5.0, 1.0, 0.7, 120.0, 0.25] {
            let tried = round_below(size);
            assert!(tried.is_sorted_by(|a, b| a < b), "{tried:?}");
            assert!(tried.iter().all(|t| *t < size && *t >= size / 100.0));
            assert_eq!(
                tried.len(),
                ROUND.len() * DECADES as usize,
                "{size}: {tried:?}"
            );
        }
        assert!(round_below(5.0).ends_with(&[2.5, 3.0, 4.0]));
        assert!(round_below(5.0).contains(&0.3));
        assert!(round_below(0.0).is_empty() && round_below(f64::NAN).is_empty());
    }
}
