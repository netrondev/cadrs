//! The tolerances of the kernel's API, in one place. Each is named for what it means; code reads
//! it from here. The kernel behind the API (cadrt) keeps its own, derived from each body's size.

/// Two points closer than this (mm) are one point: the precision cadrs asks of a kernel's exact
/// geometry, a micron, below what any machining or printing process holds.
pub const POINT: f64 = 1e-6;

/// Every coordinate of a model lies within ±`SIZE` mm (100 km): at this size a double still
/// resolves [`POINT`] with seven digits to spare.
pub const SIZE: f64 = 1e8;

/// The relative round-off margin: values that differ by less than this fraction of their size are
/// equal. A thousand times [`POINT`] / [`SIZE`]'s worth of digits is left for the error of a few
/// hundred operations, each of half an ulp (1.1e-16).
pub const REL: f64 = 1e-9;

/// The absolute round-off margin for numbers of order one (unit vectors, parameters, mm on
/// parts of a few mm): [`REL`] of one.
pub const ROUNDOFF: f64 = REL;

/// The angular round-off margin (radians, or `1 − cos` and `|sin|` for unit vectors): [`REL`] of
/// a turn's radian measure of order one.
pub const ANGULAR: f64 = REL;
