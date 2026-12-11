//! The Drawing tab's scenario steps and queries (`cadrs_app::areas`): the flat pattern
//! drawings' `flat-drawing …` steps ([`crate::flat_views::script`]), the section views'
//! `section-…` and detail views' `detail-…` queries, `cut-list-rows`, `drawing-dimension`,
//! `title-block-shows` and Edit sheet's `title-block-…`.

use bevy::prelude::*;
use cadrs_app::ActiveDocument;

/// A `flat-drawing …` step.
pub fn mine(text: &str) -> bool {
    text.starts_with("flat-drawing ")
}

/// Runs one.
pub fn run(world: &mut World, text: &str) {
    if let Some(rest) = text.strip_prefix("flat-drawing ") {
        crate::flat_views::script(world, rest.trim());
    }
}

/// The `ExpectValue` queries that are the Drawing tab's; `None` for any other.
pub fn probe(world: &mut World, what: &str, part: Option<&str>) -> Option<Result<f64, String>> {
    // The sheet's view (what navigation changes): `sheet-zoom` (logical pixels to the sheet's
    // millimetre), `sheet-center-x`, `-y` (the sheet point at the view's middle, mm).
    if let Some(field) = what.strip_prefix("sheet-") {
        let view = world
            .get_resource::<ActiveDocument>()
            .zip(world.get_resource::<crate::DrawingUi>())
            .and_then(|(doc, ui)| crate::current_view(doc, ui));
        let Some((_, view)) = view else {
            return Some(Err("no Drawing is shown".into()));
        };
        return match field {
            "zoom" => Some(Ok(view.ppm as f64)),
            "center-x" => Some(Ok(view.center.x as f64)),
            "center-y" => Some(Ok(view.center.y as f64)),
            _ => None,
        };
    }
    if let Some(field) = what.strip_prefix("detail-") {
        return Some(detail(world, field, part));
    }
    // `cut-list-rows`: the rows of the drawing's cut list tables (#318), all sheets.
    if what == "cut-list-rows" {
        return Some(drawing(world).map(|d| {
            d.sheets
                .iter()
                .flat_map(|s| &s.tables)
                .filter_map(|t| t.cut_list.as_ref())
                .map(|c| c.rows.len() as f64)
                .sum()
        }));
    }
    // `title-block-shows DWG. NO.`: 1 when the shown sheet's title block says exactly that
    // somewhere (a caption, a cell, a line of its note), else 0 (#555).
    if what == "title-block-shows" {
        return Some(title_block_shows(world, part.unwrap_or_default()));
    }
    // Edit sheet: `title-block-own` (1 when the drawing has a block of its own),
    // `title-block-lines`, `title-block-texts`, and `title-block-text-y Project: {Project}`,
    // where that text is on the sheet (mm).
    if let Some(field) = what.strip_prefix("title-block-") {
        return title_block_layout(world, field, part);
    }
    // `drawing-dimension 2`: what the drawing's second dimension measures (mm or degrees),
    // counting through its sheets' views in order.
    if what == "drawing-dimension" {
        return Some(dimension(world, part));
    }
    let field = what.strip_prefix("section-")?;
    let query = match part {
        Some(p) => format!("{what} {p}"),
        None => what.to_string(),
    };
    Some(section(world, field, part, &query))
}

/// The shown Drawing.
fn drawing(world: &World) -> Result<&cadrs_drawing::Drawing, String> {
    world
        .get_resource::<ActiveDocument>()
        .ok_or("no document is open")?
        .active_element()
        .and_then(|e| e.drawing_data())
        .ok_or_else(|| "no Drawing is shown".into())
}

fn title_block_shows(world: &World, text: &str) -> Result<f64, String> {
    let doc = world
        .get_resource::<ActiveDocument>()
        .ok_or("no document is open")?;
    let (id, d) = crate::active_drawing(doc).ok_or("no Drawing is shown")?;
    let index = world
        .get_resource::<crate::DrawingUi>()
        .map_or(0, |ui| ui.sheet_index(id, d));
    let sheet = d.sheets.get(index).ok_or("the drawing has no sheet")?;
    let reference = crate::reference_props(&doc.doc, sheet.reference);
    let editing = world
        .get_resource::<crate::DrawingUi>()
        .is_some_and(|ui| ui.editing_sheet);
    let g = cadrs_drawing::graphics::sheet_graphics_with(d, index, &reference, editing);
    Ok(f64::from(g.strings().contains(&text)))
}

fn title_block_layout(
    world: &World,
    field: &str,
    part: Option<&str>,
) -> Option<Result<f64, String>> {
    use cadrs_drawing::title_layout::BlockKind;
    let doc = world.get_resource::<ActiveDocument>()?;
    let Some((id, d)) = crate::active_drawing(doc) else {
        return Some(Err("no Drawing is shown".into()));
    };
    let index = world
        .get_resource::<crate::DrawingUi>()
        .map_or(0, |ui| ui.sheet_index(id, d));
    let sheet = d.sheets.get(index)?;
    let inner = cadrs_drawing::standard::frame(sheet.format).inner;
    let items = cadrs_drawing::title_block::layout(&d.title, inner, sheet.format.size, d.units);
    let count = |f: fn(&BlockKind) -> bool| items.iter().filter(|i| f(&i.kind)).count() as f64;
    Some(match field {
        "own" => Ok(f64::from(d.title.layout.is_some())),
        "lines" => Ok(count(|k| {
            matches!(
                k,
                BlockKind::Line {
                    construction: false,
                    ..
                }
            )
        })),
        "construction-lines" => Ok(count(|k| {
            matches!(
                k,
                BlockKind::Line {
                    construction: true,
                    ..
                }
            )
        })),
        "circles" => Ok(count(|k| matches!(k, BlockKind::Circle { .. }))),
        "texts" => Ok(count(|k| matches!(k, BlockKind::Text(_)))),
        "text-y" => items
            .iter()
            .find_map(|i| match &i.kind {
                BlockKind::Text(t) if Some(t.text.as_str()) == part => Some(inner.min[1] + t.at[1]),
                _ => None,
            })
            .ok_or_else(|| format!("the title block has no text {part:?}")),
        _ => return None,
    })
}

fn dimension(world: &World, part: Option<&str>) -> Result<f64, String> {
    use cadrs_drawing::annotation::{AnnotationKind, measure};
    let n: usize = part
        .and_then(|p| p.parse().ok())
        .filter(|n| *n > 0)
        .ok_or("which dimension? `drawing-dimension 1`")?;
    let (view, dim) = drawing(world)?
        .sheets
        .iter()
        .flat_map(|s| &s.views)
        .flat_map(|v| v.annotations.iter().map(move |a| (v, a)))
        .filter_map(|(v, a)| match &a.kind {
            AnnotationKind::Dimension(d) => Some((v, d)),
            _ => None,
        })
        .nth(n - 1)
        .ok_or_else(|| format!("the drawing has no dimension {n}"))?;
    let g = world
        .get_resource::<crate::views::ViewCache>()
        .and_then(|c| c.geometry(view))
        .ok_or("the dimension's view isn't drawn yet")?;
    measure(view, &*g, dim)
        .map(|m| m.value)
        .ok_or_else(|| "the dimension measures nothing".into())
}

/// A detail view's circle, by its letter (#489): `detail-cx B`, `detail-cy B` (its centre in
/// the parent view's millimetres), `detail-radius B`, and `detail-x B`, `detail-y B` (the
/// detail view's anchor on the sheet).
fn detail(world: &World, field: &str, part: Option<&str>) -> Result<f64, String> {
    let letter = part.ok_or("which detail? `detail-radius B`")?;
    let d = drawing(world)?;
    let (view, c) = d
        .sheets
        .iter()
        .flat_map(|s| &s.views)
        .find_map(|v| Some((v, v.detail.as_ref().filter(|c| c.letter == letter)?)))
        .ok_or_else(|| format!("no detail {letter:?} in the drawing"))?;
    match field {
        "cx" => Ok(c.center[0]),
        "cy" => Ok(c.center[1]),
        "radius" => Ok(c.radius),
        "x" => Ok(view.anchor[0]),
        "y" => Ok(view.anchor[1]),
        _ => Err(format!(
            "unknown query \"detail-{field}\" (detail-cx, -cy, -radius, -x, -y)"
        )),
    }
}

/// A section view's cutting line, by its letter (#424): `section-ax A`, `-ay`, `-bx`, `-by`
/// (its ends in the parent view's millimetres), `section-depth A` (where it cuts, along
/// the section's direction of sight), `section-held A` (how many of its ends are held on
/// the parent's geometry), `section-trimmed A` (1 once an end was dragged), and
/// `section-end-ax A`, `-ay`, `-bx`, `-by` (its ends as drawn, in sheet millimetres).
/// `section-aligned A` (1 while it is kept in line with its parent), `section-x A`, `-y`
/// (its anchor on the sheet) and `section-live-depth A` (where the sheet shows it cut
/// while its line is being dragged).
fn section(world: &World, field: &str, part: Option<&str>, query: &str) -> Result<f64, String> {
    let letter = part.ok_or("which section? `section-ax A`")?;
    let doc = world
        .get_resource::<ActiveDocument>()
        .ok_or("no document is open")?;
    let d = doc
        .active_element()
        .and_then(|e| e.drawing_data())
        .ok_or("no Drawing is shown")?;
    let (view, line) = d
        .sheets
        .iter()
        .flat_map(|s| &s.views)
        .find_map(|v| Some((v, v.section.as_ref().filter(|l| l.letter == letter)?)))
        .ok_or_else(|| format!("no section {letter:?} in the drawing"))?;
    // (`section-end-ax A` and so on: the line's ends as drawn, in sheet millimetres.)
    if let Some(end) = field.strip_prefix("end-") {
        let ends = world
            .get_resource::<crate::views::ViewScene>()
            .and_then(|s| s.section_marks.iter().find(|(id, _)| *id == view.id))
            .and_then(|(_, m)| m.ends)
            .ok_or("the section's cutting line is not drawn")?;
        return match end {
            "ax" => Ok(ends[0][0]),
            "ay" => Ok(ends[0][1]),
            "bx" => Ok(ends[1][0]),
            "by" => Ok(ends[1][1]),
            _ => Err(format!(
                "unknown query {query:?} (section-end-ax, -ay, -bx, -by)"
            )),
        };
    }
    match field {
        "ax" => Ok(line.a[0]),
        "ay" => Ok(line.a[1]),
        "bx" => Ok(line.b[0]),
        "by" => Ok(line.b[1]),
        "depth" => view
            .cut
            .as_ref()
            .map(|c| c.depth)
            .ok_or_else(|| "the section has no cut".into()),
        // (Whether it is kept in line with its parent, and its anchor on the sheet.)
        "aligned" => Ok(f64::from(!view.align_suppressed)),
        "x" => Ok(view.anchor[0]),
        "y" => Ok(view.anchor[1]),
        // (Where the sheet shows it cut while its line is being dragged.)
        "live-depth" => world
            .get_resource::<crate::DrawingUi>()
            .and_then(|ui| ui.section_live.as_ref())
            .filter(|l| l.id == view.id)
            .and_then(|l| l.cut.as_ref())
            .map(|c| c.depth)
            .ok_or_else(|| "the section's line is not being dragged".into()),
        // (How many outlines of cut material the section, as drawn now, hatches.)
        "hatch" => world
            .get_resource::<crate::views::ViewCache>()
            .and_then(|c| c.geometry(view))
            .map(|g| g.hatch.len() as f64)
            .ok_or_else(|| "the section isn't drawn yet".into()),
        "held" => Ok(line.ends.iter().flatten().count() as f64),
        // (1 while the line is held through a point of the parent's geometry.)
        "through" => Ok(f64::from(line.through.is_some())),
        "trimmed" => Ok(f64::from(line.trimmed)),
        _ => Err(format!(
            "unknown query {query:?} (section-ax, -ay, -bx, -by, -depth, -held, -trimmed, \
             -aligned, -x, -y, -live-depth)"
        )),
    }
}
