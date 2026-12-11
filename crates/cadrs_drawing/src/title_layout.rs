//! A title block of the drawing's own: lines, circles, texts and the projection symbol that
//! "Edit sheet" places, drawn in place of the built-in block on every sheet. Construction lines
//! are drawn as thin dash-dot lines.
//!
//! Points are millimetres from the frame's inner bottom-right corner, so the block stays in the
//! corner when a sheet changes size. A text reads properties in braces like a title block cell
//! ([`crate::title_block::expand`]). The built-in block as such a layout is
//! [`crate::title_block::builtin_layout`]: editing starts from it.

use serde::{Deserialize, Serialize};

use crate::graphics::{Align, Weight};
use crate::sheet_sketch::{ItemId, P2};

/// One line, circle, text or symbol of the block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockItem {
    pub id: ItemId,
    pub kind: BlockKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BlockKind {
    Line {
        a: P2,
        b: P2,
        #[serde(default)]
        weight: LineWeight,
        /// Drawn as a thin dash-dot line.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        construction: bool,
    },
    Circle {
        center: P2,
        radius: f64,
        #[serde(default)]
        weight: LineWeight,
    },
    Text(BlockText),
    /// The projection symbol of the drawing's projection, `size` its large diameter.
    Projection {
        at: P2,
        size: f64,
    },
}

/// A title block line's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LineWeight {
    #[default]
    Thin,
    Medium,
}

impl LineWeight {
    pub fn weight(self) -> Weight {
        match self {
            LineWeight::Thin => Weight::Thin,
            LineWeight::Medium => Weight::Medium,
        }
    }
}

/// A text of the block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockText {
    pub at: P2,
    /// Cap height (mm).
    pub height: f64,
    /// What it says; `{Property}` reads a property.
    pub text: String,
    #[serde(default)]
    pub align: Align,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    /// The width it shrinks into when its value is wider (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<f64>,
}

impl BlockItem {
    pub fn new(kind: BlockKind) -> Self {
        Self {
            id: ItemId::new(),
            kind,
        }
    }

    pub fn line(a: P2, b: P2, weight: LineWeight) -> Self {
        Self::new(BlockKind::Line {
            a,
            b,
            weight,
            construction: false,
        })
    }

    pub fn construction_line(a: P2, b: P2) -> Self {
        Self::new(BlockKind::Line {
            a,
            b,
            weight: LineWeight::Thin,
            construction: true,
        })
    }

    pub fn circle(center: P2, radius: f64, weight: LineWeight) -> Self {
        Self::new(BlockKind::Circle {
            center,
            radius,
            weight,
        })
    }

    /// A construction line.
    pub fn is_construction(&self) -> bool {
        matches!(
            self.kind,
            BlockKind::Line {
                construction: true,
                ..
            }
        )
    }

    pub fn text(t: BlockText) -> Self {
        Self::new(BlockKind::Text(t))
    }

    /// What the undo label calls it.
    pub fn noun(&self) -> &'static str {
        match self.kind {
            BlockKind::Line {
                construction: true, ..
            } => "construction line",
            BlockKind::Line { .. } => "line",
            BlockKind::Circle { .. } => "circle",
            BlockKind::Text(_) => "text",
            BlockKind::Projection { .. } => "projection symbol",
        }
    }
}

impl BlockText {
    pub fn new(at: P2, height: f64, text: impl Into<String>) -> Self {
        Self {
            at,
            height,
            text: text.into(),
            align: Align::Center,
            bold: false,
            fit: None,
        }
    }
}

/// Width of `s` at cap height 1.
pub fn text_width(s: &str, bold: bool) -> f64 {
    let mut style = cadrs_sketch::text::TextStyle::new(s);
    style.bold = bold;
    cadrs_sketch::text::layout(&style).width
}

/// The cap height at which `s` is no wider than `room`, `h` at most.
pub fn fitted_height(s: &str, h: f64, bold: bool, room: Option<f64>) -> f64 {
    let Some(room) = room else {
        return h;
    };
    let w = text_width(s, bold);
    if w * h > room && w > 0.0 { room / w } else { h }
}

/// The box of `s` at cap height `h` placed at `at` with `align`: (min, max).
pub fn text_box(at: P2, h: f64, s: &str, bold: bool, align: Align) -> (P2, P2) {
    let w = text_width(s, bold) * h;
    let [x, y] = at;
    let (x0, y0) = match align {
        Align::TopLeft => (x, y - h),
        Align::Center => (x - w / 2.0, y - h / 2.0),
        Align::BottomRight => (x - w, y),
        Align::CenterLeft => (x, y - h / 2.0),
    };
    // A little room for descenders and accents.
    let pad = 0.25 * h;
    ([x0 - pad, y0 - pad], [x0 + w + pad, y0 + h + pad])
}

/// The symbol's box: its outline with centre lines (see
/// [`crate::title_block::projection_symbol`]).
fn symbol_box(at: P2, size: f64) -> (P2, P2) {
    let half_w = (size * 1.1 + size * 0.35 + size) / 2.0 + size * 0.12;
    let half_h = size / 2.0 + size * 0.12;
    (
        [at[0] - half_w, at[1] - half_h],
        [at[0] + half_w, at[1] + half_h],
    )
}

/// The item's box in layout coordinates (a text's as written, braces and all).
pub fn item_bounds(item: &BlockItem) -> (P2, P2) {
    match &item.kind {
        BlockKind::Line { a, b, .. } => (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        ),
        BlockKind::Circle { center, radius, .. } => (
            [center[0] - radius, center[1] - radius],
            [center[0] + radius, center[1] + radius],
        ),
        BlockKind::Text(t) => text_box(t.at, t.height, &t.text, t.bold, t.align),
        BlockKind::Projection { at, size } => symbol_box(*at, *size),
    }
}

/// The box of the whole layout, `None` when it is empty.
pub fn layout_bounds(items: &[BlockItem]) -> Option<(P2, P2)> {
    items.iter().map(item_bounds).reduce(|(lo, hi), (a, b)| {
        (
            [lo[0].min(a[0]), lo[1].min(a[1])],
            [hi[0].max(b[0]), hi[1].max(b[1])],
        )
    })
}

/// The polyline an item is highlighted by: a line or circle itself, else its box.
pub fn item_outline(item: &BlockItem) -> Vec<P2> {
    match &item.kind {
        BlockKind::Line { a, b, .. } => vec![*a, *b],
        BlockKind::Circle { center, radius, .. } => (0..=64)
            .map(|k| {
                let t = k as f64 / 64.0 * std::f64::consts::TAU;
                [center[0] + radius * t.cos(), center[1] + radius * t.sin()]
            })
            .collect(),
        _ => {
            let (lo, hi) = item_bounds(item);
            vec![lo, [hi[0], lo[1]], hi, [lo[0], hi[1]], lo]
        }
    }
}

fn seg_distance(p: P2, a: P2, b: P2) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = if l2 < 1e-300 {
        0.0
    } else {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0)
    };
    (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
}

/// Distance from `p` to the item: 0 inside a text's or symbol's box.
pub fn item_distance(item: &BlockItem, p: P2) -> f64 {
    match &item.kind {
        BlockKind::Line { a, b, .. } => seg_distance(p, *a, *b),
        BlockKind::Circle { center, radius, .. } => {
            ((p[0] - center[0]).hypot(p[1] - center[1]) - radius).abs()
        }
        _ => {
            let (lo, hi) = item_bounds(item);
            let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
            let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
            dx.hypot(dy)
        }
    }
}

/// A line's ends (0, 1), a circle's centre (0) and the point on its right that sets its
/// radius (1); a text or symbol has none.
pub fn item_grips(item: &BlockItem) -> Vec<(P2, usize)> {
    match &item.kind {
        BlockKind::Line { a, b, .. } => vec![(*a, 0), (*b, 1)],
        BlockKind::Circle { center, radius, .. } => {
            vec![(*center, 0), ([center[0] + radius, center[1]], 1)]
        }
        _ => Vec::new(),
    }
}

/// The item moved by `d`.
pub fn moved(item: &BlockItem, d: P2) -> BlockItem {
    let m = |p: &mut P2| *p = [p[0] + d[0], p[1] + d[1]];
    let mut out = item.clone();
    match &mut out.kind {
        BlockKind::Line { a, b, .. } => {
            m(a);
            m(b);
        }
        BlockKind::Circle { center, .. } => m(center),
        BlockKind::Text(t) => m(&mut t.at),
        BlockKind::Projection { at, .. } => m(at),
    }
    out
}

/// The item after its grip `grip` was dragged to `to`.
pub fn drag_grip(item: &BlockItem, grip: usize, to: P2) -> BlockItem {
    let mut out = item.clone();
    match &mut out.kind {
        BlockKind::Line { a, b, .. } => {
            if grip == 0 {
                *a = to;
            } else {
                *b = to;
            }
        }
        BlockKind::Circle { center, radius, .. } => {
            if grip == 0 {
                *center = to;
            } else {
                *radius = (to[0] - center[0]).hypot(to[1] - center[1]);
            }
        }
        _ => {}
    }
    out
}

/// Every point a line end or circle snaps to: the lines' ends, the circles' centres and
/// quadrant points.
pub fn snap_points(items: &[BlockItem]) -> Vec<P2> {
    items
        .iter()
        .flat_map(|i| match &i.kind {
            BlockKind::Circle { center, radius, .. } => {
                let [x, y] = *center;
                let r = *radius;
                vec![[x, y], [x + r, y], [x, y + r], [x - r, y], [x, y - r]]
            }
            _ => item_grips(i).into_iter().map(|(p, _)| p).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_move_pick_and_round_trip() {
        let line = BlockItem::line([-100.0, 0.0], [-100.0, 40.0], LineWeight::Medium);
        let mut t = BlockText::new([-50.0, 20.0], 2.5, "{Part number}");
        t.align = Align::CenterLeft;
        let text = BlockItem::text(t);
        assert!(item_distance(&line, [-101.0, 20.0]) - 1.0 < 1e-9);
        assert_eq!(item_distance(&text, [-45.0, 20.0]), 0.0);
        assert!(item_distance(&text, [-55.0, 20.0]) > 1.0);
        let m = moved(&text, [5.0, -2.0]);
        let BlockKind::Text(mt) = &m.kind else {
            panic!()
        };
        assert_eq!(mt.at, [-45.0, 18.0]);
        let d = drag_grip(&line, 1, [-90.0, 40.0]);
        assert_eq!(item_grips(&d)[1].0, [-90.0, 40.0]);
        let (lo, hi) = layout_bounds(&[line.clone(), text.clone()]).unwrap();
        assert_eq!(lo[0], -100.0);
        assert!(hi[0] > -50.0 && hi[1] == 40.0);
        let circle = BlockItem::circle([-80.0, 20.0], 5.0, LineWeight::Thin);
        assert!((item_distance(&circle, [-80.0, 26.0]) - 1.0).abs() < 1e-9);
        let big = drag_grip(&circle, 1, [-80.0, 28.0]);
        assert!(matches!(big.kind, BlockKind::Circle { radius, .. } if radius == 8.0));
        assert!(snap_points(std::slice::from_ref(&circle)).contains(&[-80.0, 15.0]));
        let guide = BlockItem::construction_line([-200.0, 0.0], [-200.0, 90.0]);
        assert!(guide.is_construction() && !line.is_construction());
        let (lo, _) = layout_bounds(&[line.clone(), guide.clone()]).unwrap();
        assert_eq!(lo[0], -200.0);
        let items = vec![line, text, circle, guide];
        let s = ron::to_string(&items).unwrap();
        let back: Vec<BlockItem> = ron::from_str(&s).unwrap();
        assert_eq!(back, items);
    }
}
