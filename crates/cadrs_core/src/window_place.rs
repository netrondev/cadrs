//! **Window place**: where cadrs's window was and how big, kept in `<store root>/window.ron` while
//! Preferences › Interface › *Remember window size and position* is on, and put back at the next
//! start.
//!
//! A place is in physical pixels on the desktop, as the monitors report theirs. One that no
//! monitor shows enough of (a monitor switched off or unplugged since, a minimized window that
//! Windows puts at −32000, −32000) is neither kept nor put back as it is: [`fit`] moves the
//! window onto a monitor that is there.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file the place lives in, in the document store's root.
pub const WINDOW_FILE: &str = "window.ron";

/// A window counts as on a monitor when that monitor shows at least this share of its area:
/// more than half, so its title bar or its middle can be reached to drag it.
pub const VISIBLE_SHARE: f64 = 0.5;

/// The shortest side, in physical pixels, a put-back window keeps: below it there is too little
/// to grab and resize, so the window reopens at the monitor's default size instead.
pub const MIN_SIDE: u32 = 200;

/// The share of a monitor's width and height a window gets when its kept place can't be used.
pub const DEFAULT_SHARE: f64 = 0.75;

/// A rectangle on the desktop, in physical pixels: its top-left corner and its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    fn area(self) -> i64 {
        i64::from(self.width) * i64::from(self.height)
    }

    /// The area `self` and `other` share.
    fn overlap(self, other: Rect) -> i64 {
        let span = |a: i32, al: u32, b: i32, bl: u32| {
            let lo = i64::from(a).max(i64::from(b));
            let hi = (i64::from(a) + i64::from(al)).min(i64::from(b) + i64::from(bl));
            (hi - lo).max(0)
        };
        span(self.x, self.width, other.x, other.width)
            * span(self.y, self.height, other.y, other.height)
    }
}

/// A monitor that is there now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub rect: Rect,
    pub primary: bool,
}

/// Where the window was: its place when it was last neither maximized nor minimized, and whether
/// it was maximized (it is maximized again on the monitor of that place).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WindowPlace {
    pub rect: Rect,
    #[serde(default)]
    pub maximized: bool,
}

/// The monitor that shows `rect` best, if one shows at least [`VISIBLE_SHARE`] of it.
pub fn showing(rect: Rect, monitors: &[Monitor]) -> Option<&Monitor> {
    if rect.area() == 0 {
        return None;
    }
    let best = monitors.iter().max_by_key(|m| m.rect.overlap(rect))?;
    let shown = best.rect.overlap(rect) as f64 / rect.area() as f64;
    (shown >= VISIBLE_SHARE).then_some(best)
}

/// Whether a window at `rect` is worth keeping: one of `monitors` shows enough of it. A
/// minimized window (Windows puts it at −32000, −32000) and one on a monitor not listed aren't.
pub fn worth_keeping(rect: Rect, monitors: &[Monitor]) -> bool {
    rect.width >= MIN_SIDE && rect.height >= MIN_SIDE && showing(rect, monitors).is_some()
}

/// Where to put a window kept at `kept`, given the monitors there are now; `None` when no monitor
/// is known (the window stays where the system puts it).
///
/// A place that a monitor shows enough of keeps its monitor; it is made no bigger than that
/// monitor and moved just enough to lie wholly on it. Any other (its monitor gone or off) goes to
/// the primary monitor, centred, at its kept size if that fits, else at [`DEFAULT_SHARE`] of it.
pub fn fit(kept: WindowPlace, monitors: &[Monitor]) -> Option<WindowPlace> {
    let fallback = monitors
        .iter()
        .find(|m| m.primary)
        .or_else(|| monitors.first())?;
    let usable = kept.rect.width >= MIN_SIDE && kept.rect.height >= MIN_SIDE;
    let rect = match showing(kept.rect, monitors).filter(|_| usable) {
        Some(m) => inside(kept.rect, m.rect),
        None => {
            let m = fallback.rect;
            let size = if usable && kept.rect.width <= m.width && kept.rect.height <= m.height {
                (kept.rect.width, kept.rect.height)
            } else {
                (
                    (f64::from(m.width) * DEFAULT_SHARE) as u32,
                    (f64::from(m.height) * DEFAULT_SHARE) as u32,
                )
            };
            centred(size, m)
        }
    };
    Some(WindowPlace {
        rect,
        maximized: kept.maximized,
    })
}

/// `r` no bigger than `m`, moved the least to lie wholly on it.
fn inside(r: Rect, m: Rect) -> Rect {
    let width = r.width.min(m.width);
    let height = r.height.min(m.height);
    let clamp = |v: i32, len: u32, lo: i32, mlen: u32| {
        let hi = i64::from(lo) + i64::from(mlen) - i64::from(len);
        i64::from(v).clamp(i64::from(lo), hi) as i32
    };
    Rect {
        x: clamp(r.x, width, m.x, m.width),
        y: clamp(r.y, height, m.y, m.height),
        width,
        height,
    }
}

/// A window of `size` in the middle of `m`.
fn centred((width, height): (u32, u32), m: Rect) -> Rect {
    Rect {
        x: m.x + ((m.width - width) / 2) as i32,
        y: m.y + ((m.height - height) / 2) as i32,
        width,
        height,
    }
}

impl WindowPlace {
    fn path(root: &Path) -> PathBuf {
        root.join(WINDOW_FILE)
    }

    /// The place kept in a store root; `None` when none is.
    pub fn load(root: &Path) -> Option<Self> {
        cadrs_fs::read_to_string(Self::path(root))
            .ok()
            .and_then(|s| ron::from_str::<Self>(&s).ok())
    }

    /// Writes the place into a store root.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(io::Error::other)?;
        cadrs_fs::create_dir_all(root)?;
        let path = Self::path(root);
        let tmp = path.with_extension("tmp");
        cadrs_fs::write(&tmp, text)?;
        cadrs_fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn place(r: Rect) -> WindowPlace {
        WindowPlace {
            rect: r,
            maximized: false,
        }
    }

    /// A 1920×1080 primary monitor and a 2560×1440 one to its left.
    fn two() -> Vec<Monitor> {
        vec![
            Monitor {
                rect: rect(0, 0, 1920, 1080),
                primary: true,
            },
            Monitor {
                rect: rect(-2560, 0, 2560, 1440),
                primary: false,
            },
        ]
    }

    #[test]
    fn a_place_wholly_on_a_monitor_is_put_back_as_it_was() {
        for r in [rect(100, 50, 1200, 800), rect(-2000, 100, 1600, 1000)] {
            let p = WindowPlace {
                rect: r,
                maximized: true,
            };
            assert_eq!(fit(p, &two()), Some(p));
        }
    }

    #[test]
    fn a_place_on_a_monitor_that_is_gone_goes_to_the_middle_of_the_primary() {
        let primary = vec![two()[0]];
        let got = fit(place(rect(-2000, 100, 1600, 1000)), &primary).unwrap();
        assert_eq!(got.rect, rect(160, 40, 1600, 1000));
        assert!(worth_keeping(got.rect, &primary));
    }

    #[test]
    fn a_window_bigger_than_the_primary_gets_the_default_share_of_it() {
        let primary = vec![two()[0]];
        let got = fit(place(rect(-2500, 0, 2500, 1400)), &primary).unwrap();
        assert_eq!(got.rect.width, (1920.0 * DEFAULT_SHARE) as u32);
        assert_eq!(got.rect.height, (1080.0 * DEFAULT_SHARE) as u32);
        // Centred: as much room left as right, above as below.
        assert_eq!(got.rect.x * 2 + got.rect.width as i32, 1920);
        assert_eq!(got.rect.y * 2 + got.rect.height as i32, 1080);
    }

    #[test]
    fn a_place_mostly_on_a_monitor_is_pulled_wholly_onto_it_and_no_bigger() {
        // Two thirds on the primary, hanging off its right edge where there is no monitor.
        let got = fit(place(rect(1320, 100, 900, 600)), &two()).unwrap();
        assert_eq!(got.rect, rect(1020, 100, 900, 600));
        // Taller than the monitor: its height is cut to the monitor's.
        let got = fit(place(rect(0, 0, 1000, 1300)), &two()).unwrap();
        assert_eq!(got.rect, rect(0, 0, 1000, 1080));
    }

    #[test]
    fn the_result_always_lies_wholly_on_a_monitor() {
        let monitors = two();
        for x in (-6000..6000).step_by(731) {
            for y in (-3000..3000).step_by(577) {
                for (w, h) in [(50, 50), (800, 600), (3000, 2000)] {
                    let got = fit(place(rect(x, y, w, h)), &monitors).unwrap().rect;
                    assert!(
                        monitors.iter().any(|m| m.rect.overlap(got) == got.area()),
                        "{got:?} from {x},{y} {w}×{h}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_minimized_or_tiny_window_is_not_kept() {
        assert!(!worth_keeping(rect(-32000, -32000, 160, 28), &two()));
        assert!(!worth_keeping(rect(-32000, -32000, 1200, 800), &two()));
        assert!(!worth_keeping(rect(10, 10, MIN_SIDE - 1, 600), &two()));
        assert!(worth_keeping(rect(10, 10, 1200, 800), &two()));
    }

    #[test]
    fn no_monitor_known_leaves_the_window_alone() {
        assert_eq!(fit(place(rect(0, 0, 800, 600)), &[]), None);
    }

    #[test]
    fn the_place_is_kept_in_the_store_root() {
        let dir = std::env::temp_dir().join(format!("cadrs-window-place-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(WindowPlace::load(&dir), None);
        let p = WindowPlace {
            rect: rect(-1900, 20, 1280, 720),
            maximized: true,
        };
        p.save(&dir).unwrap();
        assert_eq!(WindowPlace::load(&dir), Some(p));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
