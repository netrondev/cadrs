//! The parametric title block (D1.9, X3).
//!
//! cadrs's own layout, drawn from the fields ASME Y14.1 and ISO 7200 call for: a tolerance
//! note, material, "DO NOT SCALE DRAWING" and the projection symbol on the left; drawn,
//! checked and approved names and dates in the middle; title, size, drawing number, revision,
//! scale and "sheet n of m" on the right. Fields are filled from the sheet (scale, size,
//! projection, sheet number), the drawing's own properties (drawn/checked/approved) and the
//! referenced part or assembly (name, description, part number, revision, material). An empty
//! field shows [`DASHES`].
//!
//! The layout is fixed; what it says is the drawing's (#555): each cell's text, each
//! [`Caption`] and the tolerance note can be given their own text, and a text reads properties
//! in braces ([`expand`]): `{Part number}-{Revision}`, or a custom property by its name.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::graphics::{Align, GText, Graphics, Weight};
use crate::rich::{RefProp, ReferenceProperties};
use crate::standard::{Projection, Rect, Scale, SheetSize};
use crate::template::DrawingUnits;

/// What an empty field shows.
pub const DASHES: &str = "--";

/// A title-block field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TitleField {
    Title,
    Description,
    Material,
    DrawnBy,
    DrawnDate,
    CheckedBy,
    CheckedDate,
    ApprovedBy,
    ApprovedDate,
    Company,
    Size,
    Number,
    Revision,
    Scale,
    Sheet,
    Projection,
}

/// A caption or fixed line of the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Caption {
    Title,
    Material,
    Number,
    Revision,
    Drawn,
    Checked,
    Approved,
    Company,
    Name,
    Date,
    DoNotScale,
    Projection,
    Size,
    Scale,
    Sheet,
}

impl Caption {
    pub const ALL: [Caption; 15] = [
        Caption::Title,
        Caption::Material,
        Caption::Number,
        Caption::Revision,
        Caption::Drawn,
        Caption::Checked,
        Caption::Approved,
        Caption::Company,
        Caption::Name,
        Caption::Date,
        Caption::DoNotScale,
        Caption::Projection,
        Caption::Size,
        Caption::Scale,
        Caption::Sheet,
    ];

    /// What the block says unless the drawing gives its own.
    pub fn default_text(self) -> &'static str {
        match self {
            Caption::Title => "TITLE",
            Caption::Material => "MATERIAL",
            Caption::Number => "DWG. NO.",
            Caption::Revision => "REV",
            Caption::Drawn => "DRAWN",
            Caption::Checked => "CHECKED",
            Caption::Approved => "APPROVED",
            Caption::Company => "COMPANY",
            Caption::Name => "NAME",
            Caption::Date => "DATE",
            Caption::DoNotScale => "DO NOT SCALE DRAWING",
            Caption::Projection => "PROJECTION",
            Caption::Size => "SIZE",
            Caption::Scale => "SCALE",
            Caption::Sheet => "SHEET",
        }
    }
}

/// The referenced part's or assembly's properties (the property model of P3B.6 fills the ones
/// cadrs does not have yet).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReferenceProps {
    pub name: Option<String>,
    pub description: Option<String>,
    pub part_number: Option<String>,
    pub revision: Option<String>,
    pub material: Option<String>,
    /// P3C.5: read from the property model too.
    pub vendor: Option<String>,
    /// The configuration drawn, every input ("M8, 40, A4"), for a configured part; the title
    /// shows it after the name.
    pub configuration: Option<String>,
    /// Every property by its name and value, custom ones included: what `{Finish}` reads.
    pub more: Vec<(String, String)>,
}

/// The drawing's own title-block properties: who drew, checked and approved it, and when, and
/// the texts it gives the block in place of the block's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TitleProps {
    #[serde(default)]
    pub drawn_by: Option<String>,
    #[serde(default)]
    pub drawn_date: Option<String>,
    #[serde(default)]
    pub checked_by: Option<String>,
    #[serde(default)]
    pub checked_date: Option<String>,
    #[serde(default)]
    pub approved_by: Option<String>,
    #[serde(default)]
    pub approved_date: Option<String>,
    #[serde(default)]
    pub company: Option<String>,
    /// The title cell's text; `None`: the referenced part's name and configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// `None`: the referenced part's description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// `None`: the referenced part's material.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// The drawing number cell's text; `None`: the referenced part's part number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// `None`: the referenced part's revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// The tolerance note, a line per line; `None`: the units' own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The captions given their own text.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub captions: BTreeMap<Caption, String>,
}

impl TitleProps {
    pub fn caption(&self, c: Caption) -> &str {
        self.captions
            .get(&c)
            .map(String::as_str)
            .unwrap_or(c.default_text())
    }

    /// Sets a caption; its default text or none takes the block's own back.
    pub fn set_caption(&mut self, c: Caption, text: &str) {
        let text = text.trim();
        if text.is_empty() || text == c.default_text() {
            self.captions.remove(&c);
        } else {
            self.captions.insert(c, text.to_string());
        }
    }

    /// What a template keeps: all but the names and dates typed for one drawing (one that reads
    /// a property stays).
    pub fn for_template(&self) -> TitleProps {
        let keep = |v: &Option<String>| v.clone().filter(|t| t.contains('{'));
        TitleProps {
            drawn_by: keep(&self.drawn_by),
            drawn_date: keep(&self.drawn_date),
            checked_by: keep(&self.checked_by),
            checked_date: keep(&self.checked_date),
            approved_by: keep(&self.approved_by),
            approved_date: keep(&self.approved_date),
            ..self.clone()
        }
    }
}

/// Everything a title block reads.
#[derive(Debug, Clone)]
pub struct TitleContext<'a> {
    pub reference: &'a ReferenceProps,
    pub props: &'a TitleProps,
    pub sheet_name: &'a str,
    pub size: SheetSize,
    pub scale: Scale,
    pub projection: Projection,
    /// 0-based.
    pub sheet_index: usize,
    pub sheet_count: usize,
}

fn filled(v: Option<&str>) -> Option<&str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

/// The property `name` names, any case: a property of the referenced part (a note's reference
/// properties, then any other by its name), of the sheet, or one of the block's own. The inner
/// `None`: it has no value.
fn property(name: &str, ctx: &TitleContext) -> Option<Option<String>> {
    let name = name.trim().to_lowercase();
    let is = |label: &str| label.to_lowercase() == name;
    let (r, p) = (ctx.reference, ctx.props);
    if let Some(prop) = RefProp::ALL.into_iter().find(|p| is(p.label())) {
        return Some(r.reference_property(prop));
    }
    let n = ctx.sheet_index + 1;
    let of = ctx.sheet_count.max(1);
    let own: [(&str, Option<String>); 13] = [
        ("Sheet scale", Some(ctx.scale.label())),
        ("Sheet name", Some(ctx.sheet_name.to_string())),
        ("Sheet number", Some(n.to_string())),
        ("Number of sheets", Some(of.to_string())),
        ("Sheet n of m", Some(format!("{n} of {of}"))),
        ("Sheet size", Some(ctx.size.letter().to_string())),
        ("Projection", Some(ctx.projection.label().to_string())),
        ("Drawn by", p.drawn_by.clone()),
        ("Drawn on", p.drawn_date.clone()),
        ("Checked by", p.checked_by.clone()),
        ("Checked on", p.checked_date.clone()),
        ("Approved by", p.approved_by.clone()),
        ("Approved on", p.approved_date.clone()),
    ];
    if let Some((_, v)) = own.into_iter().find(|(label, _)| is(label)) {
        return Some(v);
    }
    if is("Company") {
        return Some(p.company.clone());
    }
    r.more
        .iter()
        .find(|(label, _)| is(label))
        .map(|(_, v)| Some(v.clone()))
}

/// `text` with every `{property}` replaced by the property's value ([`DASHES`] when it has
/// none); braces that name no property stay as typed.
pub fn expand(text: &str, ctx: &TitleContext) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(close) = rest.find('}') {
        let Some(open) = rest[..close].rfind('{') else {
            out.push_str(&rest[..=close]);
            rest = &rest[close + 1..];
            continue;
        };
        out.push_str(&rest[..open]);
        match property(&rest[open + 1..close], ctx) {
            Some(v) => out.push_str(filled(v.as_deref()).unwrap_or(DASHES)),
            None => out.push_str(&rest[open..=close]),
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The tolerance note's lines: the drawing's own, else the units'.
pub fn note_lines(ctx: &TitleContext, units: DrawingUnits) -> Vec<String> {
    if let Some(note) = filled(ctx.props.note.as_deref()) {
        return note.lines().map(|l| expand(l.trim(), ctx)).collect();
    }
    let (unit_line, tol) = match units {
        DrawingUnits::Inch => (
            "DIMENSIONS ARE IN INCHES",
            ["TOLERANCES:", "X.XX ±.01  X.XXX ±.005", "ANGLES ±0.5°"],
        ),
        DrawingUnits::Millimeter => (
            "DIMENSIONS ARE IN MILLIMETERS",
            ["GENERAL TOLERANCES:", "ISO 2768-m", "ANGLES ±0.5°"],
        ),
    };
    [
        "UNLESS OTHERWISE SPECIFIED:",
        unit_line,
        tol[0],
        tol[1],
        tol[2],
    ]
    .map(str::to_string)
    .to_vec()
}

/// The value each field shows.
pub fn resolve(ctx: &TitleContext) -> BTreeMap<TitleField, String> {
    let r = ctx.reference;
    let p = ctx.props;
    // A cell's own text with its properties put in, else what the block reads for it.
    let cell = |own: &Option<String>, default: &Option<String>| {
        let v = match filled(own.as_deref()) {
            Some(t) => Some(expand(t, ctx)),
            None => default.clone(),
        };
        filled(v.as_deref()).unwrap_or(DASHES).to_string()
    };
    // A configured part's title names its configuration: "Bolt (M8, 40, A4)".
    let title = match (
        filled(r.name.as_deref()),
        filled(r.configuration.as_deref()),
    ) {
        (Some(n), Some(c)) => Some(format!("{n} ({c})")),
        (n, _) => n.map(str::to_string),
    };
    use TitleField as F;
    BTreeMap::from([
        (F::Title, cell(&p.title, &title)),
        (F::Description, cell(&p.description, &r.description)),
        (F::Material, cell(&p.material, &r.material)),
        (F::Number, cell(&p.number, &r.part_number)),
        (F::Revision, cell(&p.revision, &r.revision)),
        (F::DrawnBy, cell(&p.drawn_by, &None)),
        (F::DrawnDate, cell(&p.drawn_date, &None)),
        (F::CheckedBy, cell(&p.checked_by, &None)),
        (F::CheckedDate, cell(&p.checked_date, &None)),
        (F::ApprovedBy, cell(&p.approved_by, &None)),
        (F::ApprovedDate, cell(&p.approved_date, &None)),
        (F::Company, cell(&p.company, &None)),
        (F::Size, ctx.size.letter().to_string()),
        (F::Scale, ctx.scale.label()),
        (
            F::Sheet,
            format!("{} OF {}", ctx.sheet_index + 1, ctx.sheet_count.max(1)),
        ),
        (F::Projection, ctx.projection.label().to_uppercase()),
    ])
}

/// The title block's size in mm: 6.25 × 1.75 in on ANSI A and B (about 60 % of an A frame's
/// width and about as tall as the course's, 1.6 in, so the Ex1 flange's front and top views fit
/// above each other at 1:2 as in `ex1-drawing.png`), 7.5 × 2.5 in on C–E; 150 × 45 mm on ISO A4
/// and A3 and 180 × 55 mm (ISO 7200's full width) on A2–A0.
pub fn size(sheet: SheetSize) -> (f64, f64) {
    const IN: f64 = 25.4;
    match sheet {
        SheetSize::AnsiA | SheetSize::AnsiB => (6.25 * IN, 1.75 * IN),
        SheetSize::AnsiC | SheetSize::AnsiD | SheetSize::AnsiE => (7.5 * IN, 2.5 * IN),
        SheetSize::IsoA4 | SheetSize::IsoA3 => (150.0, 45.0),
        SheetSize::IsoA2 | SheetSize::IsoA1 | SheetSize::IsoA0 => (180.0, 55.0),
    }
}

/// Where the title block goes: the bottom-right corner of the frame.
pub fn placement(inner: Rect, sheet: SheetSize) -> Rect {
    let (w, h) = size(sheet);
    let w = w.min(inner.width());
    Rect::new(
        inner.max[0] - w,
        inner.min[1],
        inner.max[0],
        inner.min[1] + h,
    )
}

/// Draws the title block into `rect`.
pub fn draw(g: &mut Graphics, rect: Rect, ctx: &TitleContext, units: DrawingUnits) {
    let v = resolve(ctx);
    let (x0, y0) = (rect.min[0], rect.min[1]);
    let w = rect.width();
    let h = rect.height();
    let r = h / 5.0;
    let x = |f: f64| x0 + w * f;
    let y = |k: f64| y0 + r * k;
    // Column splits.
    let (c1, c2) = (0.33, 0.60);
    let cn = 0.475; // name | date
    // Outline and main columns.
    g.rect(rect, Weight::Medium);
    g.line([x(c1), y(0.0)], [x(c1), y(5.0)], Weight::Medium);
    g.line([x(c2), y(0.0)], [x(c2), y(5.0)], Weight::Medium);
    // Left column rows: note (3..5), material (2..3), do not scale (1..2), projection (0..1).
    for k in [1.0, 2.0, 3.0] {
        g.line([x(0.0), y(k)], [x(c1), y(k)], Weight::Thin);
    }
    // Middle column: header (4..5), drawn (3..4), checked (2..3), approved (1..2),
    // company (0..1).
    for k in [1.0, 2.0, 3.0, 4.0] {
        g.line([x(c1), y(k)], [x(c2), y(k)], Weight::Thin);
    }
    g.line([x(cn), y(1.0)], [x(cn), y(5.0)], Weight::Thin);
    // Right column: title (2..5), size | number | rev (1..2), scale | sheet (0..1).
    g.line([x(c2), y(2.0)], [x(1.0), y(2.0)], Weight::Medium);
    g.line([x(c2), y(1.0)], [x(1.0), y(1.0)], Weight::Thin);
    let (cs, cr) = (0.67, 0.90);
    g.line([x(cs), y(1.0)], [x(cs), y(2.0)], Weight::Thin);
    g.line([x(cr), y(1.0)], [x(cr), y(2.0)], Weight::Thin);
    let csh = 0.76;
    g.line([x(csh), y(0.0)], [x(csh), y(1.0)], Weight::Thin);

    let cap = 1.4; // caption height
    let pad = 0.8;
    let p = ctx.props;
    let caption = |g: &mut Graphics, fx: f64, k: f64, c: Caption| {
        g.text(GText::new([x(fx) + pad, y(k) - pad], cap, p.caption(c)).align(Align::TopLeft));
    };
    // The height at which `s` is no wider than `room`, `h` at most.
    let fit = |s: &str, h: f64, bold: bool, room: f64| {
        let mut style = cadrs_sketch::text::TextStyle::new(s);
        style.bold = bold;
        let w = cadrs_sketch::text::layout(&style).width;
        if w * h > room && w > 0.0 { room / w } else { h }
    };
    let value = |g: &mut Graphics, fx0: f64, fx1: f64, k0: f64, k1: f64, h: f64, s: &str| {
        let cx = (x(fx0) + x(fx1)) / 2.0;
        let cy = (y(k0) + y(k1)) / 2.0 - cap * 0.3;
        let h = fit(s, h, false, x(fx1) - x(fx0) - 2.0 * pad);
        g.text(GText::new([cx, cy], h, s).align(Align::Center));
    };
    let val = |f: TitleField| v[&f].clone();

    // Left column.
    let lines = note_lines(ctx, units);
    let lh = (2.0 * r - 2.0 * pad) / lines.len().max(1) as f64;
    for (i, s) in lines.iter().enumerate() {
        let h = fit(s, cap.min(lh * 0.8), false, x(c1) - x(0.0) - 2.0 * pad);
        g.text(
            GText::new([x(0.0) + pad, y(5.0) - pad - lh * i as f64], h, s.as_str())
                .align(Align::TopLeft),
        );
    }
    caption(g, 0.0, 3.0, Caption::Material);
    value(g, 0.0, c1, 2.0, 3.0, 2.2, &val(TitleField::Material));
    value(g, 0.0, c1, 1.0, 2.0, 2.2, p.caption(Caption::DoNotScale));
    caption(g, 0.0, 1.0, Caption::Projection);
    projection_symbol(g, [x(c1 * 0.5), y(0.42)], r * 0.55, ctx.projection);
    g.text(
        GText::new(
            [x(c1) - pad, y(0.0) + pad],
            cap,
            val(TitleField::Projection),
        )
        .align(Align::BottomRight),
    );

    // Middle column.
    let mid = |f0: f64, f1: f64| (f0 + f1) / 2.0;
    for (f0, f1, c) in [(c1, cn, Caption::Name), (cn, c2, Caption::Date)] {
        g.text(GText::new([x(mid(f0, f1)), y(4.5)], cap, p.caption(c)).align(Align::Center));
    }
    for (k, label, name, date) in [
        (
            3.0,
            Caption::Drawn,
            TitleField::DrawnBy,
            TitleField::DrawnDate,
        ),
        (
            2.0,
            Caption::Checked,
            TitleField::CheckedBy,
            TitleField::CheckedDate,
        ),
        (
            1.0,
            Caption::Approved,
            TitleField::ApprovedBy,
            TitleField::ApprovedDate,
        ),
    ] {
        caption(g, c1, k + 1.0, label);
        value(g, c1, cn, k, k + 1.0, 1.9, &val(name));
        value(g, cn, c2, k, k + 1.0, 1.9, &val(date));
    }
    caption(g, c1, 1.0, Caption::Company);
    value(g, c1, c2, 0.0, 1.0, 2.2, &val(TitleField::Company));

    // Right column.
    caption(g, c2, 5.0, Caption::Title);
    let room = x(1.0) - x(c2) - 4.0 * pad;
    let title = val(TitleField::Title);
    let description = val(TitleField::Description);
    g.text(
        GText::new(
            [x(mid(c2, 1.0)), y(3.75)],
            fit(&title, 3.6, true, room),
            title,
        )
        .align(Align::Center)
        .bold(),
    );
    g.text(
        GText::new(
            [x(mid(c2, 1.0)), y(2.7)],
            fit(&description, 2.5, false, room),
            description,
        )
        .align(Align::Center),
    );
    caption(g, c2, 2.0, Caption::Size);
    value(g, c2, cs, 1.0, 2.0, 4.0, &val(TitleField::Size));
    caption(g, cs, 2.0, Caption::Number);
    value(g, cs, cr, 1.0, 2.0, 2.5, &val(TitleField::Number));
    caption(g, cr, 2.0, Caption::Revision);
    value(g, cr, 1.0, 1.0, 2.0, 2.5, &val(TitleField::Revision));
    caption(g, c2, 1.0, Caption::Scale);
    value(g, c2, csh, 0.0, 1.0, 2.5, &val(TitleField::Scale));
    caption(g, csh, 1.0, Caption::Sheet);
    value(g, csh, 1.0, 0.0, 1.0, 2.5, &val(TitleField::Sheet));
}

/// The projection symbol (ISO 5456-2 / ASME Y14.3): a truncated cone's side view (a
/// trapezoid, large end left) and its end view (two concentric circles). Third angle puts the
/// end view right of the side view, first angle left of it. `h` is the large diameter.
pub fn projection_symbol(g: &mut Graphics, center: [f64; 2], h: f64, projection: Projection) {
    let big = h / 2.0;
    let small = h / 4.0;
    let len = h * 1.1;
    let gap = h * 0.35;
    let total = len + gap + h;
    let left = center[0] - total / 2.0;
    let (trap_x, circ_cx) = match projection {
        Projection::Third => (left, left + len + gap + big),
        Projection::First => (left + h + gap, left + big),
    };
    let cy = center[1];
    // Trapezoid: large end on the left.
    let a = [trap_x, cy - big];
    let b = [trap_x + len, cy - small];
    let c = [trap_x + len, cy + small];
    let d = [trap_x, cy + big];
    g.line(a, b, Weight::Thin);
    g.line(b, c, Weight::Thin);
    g.line(c, d, Weight::Thin);
    g.line(d, a, Weight::Thin);
    g.circle([circ_cx, cy], big, Weight::Thin);
    g.circle([circ_cx, cy], small, Weight::Thin);
    // Centre lines through both views.
    let ext = h * 0.12;
    g.line([left - ext, cy], [left + total + ext, cy], Weight::Center);
    g.line(
        [circ_cx, cy - big - ext],
        [circ_cx, cy + big + ext],
        Weight::Center,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(r: &'a ReferenceProps, p: &'a TitleProps) -> TitleContext<'a> {
        TitleContext {
            reference: r,
            props: p,
            sheet_name: "Sheet2",
            size: SheetSize::AnsiA,
            scale: Scale::new(1, 2),
            projection: Projection::Third,
            sheet_index: 1,
            sheet_count: 3,
        }
    }

    #[test]
    fn fields_resolve_from_properties() {
        let r = ReferenceProps {
            name: Some("Universal Joint Flange".into()),
            description: Some("Made by cadrs".into()),
            part_number: Some("PRT-316".into()),
            revision: Some("B".into()),
            material: Some("Steel".into()),
            vendor: None,
            configuration: None,
            more: Vec::new(),
        };
        let p = TitleProps {
            drawn_by: Some("K. Owner".into()),
            drawn_date: Some("2026-09-28".into()),
            approved_by: Some("  ".into()),
            ..Default::default()
        };
        let v = resolve(&ctx(&r, &p));
        assert_eq!(v[&TitleField::Title], "Universal Joint Flange");
        assert_eq!(v[&TitleField::Description], "Made by cadrs");
        assert_eq!(v[&TitleField::Number], "PRT-316");
        assert_eq!(v[&TitleField::Revision], "B");
        assert_eq!(v[&TitleField::Material], "Steel");
        assert_eq!(v[&TitleField::DrawnBy], "K. Owner");
        assert_eq!(v[&TitleField::DrawnDate], "2026-09-28");
        assert_eq!(v[&TitleField::Scale], "1:2");
        assert_eq!(v[&TitleField::Size], "A");
        assert_eq!(v[&TitleField::Sheet], "2 OF 3");
        assert_eq!(v[&TitleField::Projection], "THIRD ANGLE");
        // Blank and missing properties fall back to dashes.
        assert_eq!(v[&TitleField::ApprovedBy], DASHES);
        assert_eq!(v[&TitleField::CheckedBy], DASHES);
        assert_eq!(v[&TitleField::Company], DASHES);
    }

    #[test]
    fn a_configured_part_titles_its_configuration() {
        let r = ReferenceProps {
            name: Some("Bolt".into()),
            configuration: Some("M8, 40, A4".into()),
            ..Default::default()
        };
        let p = TitleProps::default();
        assert_eq!(
            resolve(&ctx(&r, &p))[&TitleField::Title],
            "Bolt (M8, 40, A4)"
        );
        assert_eq!(
            r.reference_property(crate::rich::RefProp::Configuration)
                .as_deref(),
            Some("M8, 40, A4")
        );
        // No name: dashes, not "-- (M8…)".
        let r = ReferenceProps {
            configuration: Some("M8".into()),
            ..Default::default()
        };
        assert_eq!(resolve(&ctx(&r, &p))[&TitleField::Title], DASHES);
    }

    #[test]
    fn a_cell_reads_any_property_by_name() {
        let r = ReferenceProps {
            name: Some("Flange".into()),
            part_number: Some("PRT-316".into()),
            revision: Some("B".into()),
            more: vec![("Finish".into(), "Anodised".into())],
            ..Default::default()
        };
        let p = TitleProps {
            number: Some("{part number}-{Revision}".into()),
            material: Some("{Finish}".into()),
            description: Some("{Vendor} {no such} {Sheet name} {Sheet n of m}".into()),
            company: Some("ACME".into()),
            drawn_by: Some("{Company} / {Drawn on}".into()),
            ..Default::default()
        };
        let v = resolve(&ctx(&r, &p));
        assert_eq!(v[&TitleField::Number], "PRT-316-B");
        assert_eq!(v[&TitleField::Material], "Anodised");
        // No value: dashes; no such property: as typed.
        assert_eq!(v[&TitleField::Description], "-- {no such} Sheet2 2 of 3");
        assert_eq!(v[&TitleField::DrawnBy], "ACME / --");
        // A cell without its own text still reads the part.
        assert_eq!(v[&TitleField::Title], "Flange");
        let c = ctx(&r, &p);
        assert_eq!(expand("a } {b {Name}} {", &c), "a } {b Flange} {");
    }

    #[test]
    fn captions_and_the_note_are_the_drawings() {
        let r = ReferenceProps {
            more: vec![("Finish".into(), "Anodised".into())],
            ..Default::default()
        };
        let mut p = TitleProps::default();
        let strings = |p: &TitleProps| {
            let mut g = Graphics::default();
            let rect = Rect::new(0.0, 0.0, 150.0, 45.0);
            draw(&mut g, rect, &ctx(&r, p), DrawingUnits::Millimeter);
            g.strings()
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        let before = strings(&p);
        for c in Caption::ALL {
            assert!(before.iter().any(|s| s == c.default_text()), "{c:?}");
        }
        assert!(before.iter().any(|s| s == "ISO 2768-m"));
        p.set_caption(Caption::Material, "FINISH");
        p.set_caption(Caption::Number, " DWG. NO. ");
        p.material = Some("{Finish}".into());
        p.note = Some("ISO 2768-f\nFINISH: {Finish}".into());
        assert_eq!(p.captions.len(), 1, "a default caption is not kept");
        let after = strings(&p);
        assert!(after.iter().any(|s| s == "FINISH"));
        assert!(!after.iter().any(|s| s == "MATERIAL" || s == "ISO 2768-m"));
        assert!(after.iter().any(|s| s == "ISO 2768-f"));
        assert!(after.iter().any(|s| s == "FINISH: Anodised"));
        // Text too wide for its cell shrinks into it.
        p.material = Some("A very long material name that would not fit its cell".into());
        let mut g = Graphics::default();
        let rect = Rect::new(0.0, 0.0, 150.0, 45.0);
        draw(&mut g, rect, &ctx(&r, &p), DrawingUnits::Millimeter);
        let t = g
            .texts
            .iter()
            .find(|t| t.text.starts_with("A very"))
            .unwrap();
        assert!(t.height < 2.2);
    }

    #[test]
    fn a_template_keeps_the_block_but_not_one_drawings_names() {
        let mut p = TitleProps {
            drawn_by: Some("K. Owner".into()),
            drawn_date: Some("2026-09-28".into()),
            checked_by: Some("{Checker}".into()),
            company: Some("ACME".into()),
            number: Some("{Part number}-{Revision}".into()),
            ..Default::default()
        };
        p.set_caption(Caption::Number, "DOC. NO.");
        let t = p.for_template();
        assert_eq!((t.drawn_by.clone(), t.drawn_date.clone()), (None, None));
        assert_eq!(t.checked_by.as_deref(), Some("{Checker}"));
        assert_eq!(t.company.as_deref(), Some("ACME"));
        assert_eq!(t.caption(Caption::Number), "DOC. NO.");
        let template = crate::template::Template {
            title: t.clone(),
            ..crate::template::builtin("ISO_A3_MM.dwt").unwrap()
        };
        assert_eq!(crate::Drawing::from_template(&template, None).title, t);
    }

    #[test]
    fn empty_properties_show_dashes() {
        let r = ReferenceProps::default();
        let p = TitleProps::default();
        let v = resolve(&ctx(&r, &p));
        for f in [
            TitleField::Title,
            TitleField::Description,
            TitleField::Number,
            TitleField::Revision,
            TitleField::Material,
            TitleField::DrawnBy,
            TitleField::ApprovedDate,
        ] {
            assert_eq!(v[&f], DASHES, "{f:?}");
        }
        // Sheet-derived fields are always filled.
        assert_eq!(v[&TitleField::Scale], "1:2");
        assert_eq!(v[&TitleField::Sheet], "2 OF 3");
    }

    #[test]
    fn title_block_fits_its_frame() {
        use crate::standard::{Orientation, SheetFormat, frame};
        // ANSI A: 6.25 in of the 10 in frame (the course's sheets: about 57–62 %).
        let (w, h) = size(SheetSize::AnsiA);
        assert_eq!((w / 25.4, h / 25.4), (6.25, 1.75));
        for s in SheetSize::ALL {
            for o in Orientation::ALL {
                let inner = frame(SheetFormat::new(s, o)).inner;
                let r = placement(inner, s);
                assert!(
                    r.width() <= inner.width() && r.height() < inner.height() / 2.0,
                    "{s:?} {o:?}"
                );
            }
        }
    }

    #[test]
    fn projection_symbol_sides() {
        let side = |p| {
            let mut g = Graphics::default();
            projection_symbol(&mut g, [0.0, 0.0], 10.0, p);
            g.circles[0].center[0]
        };
        assert!(
            side(Projection::Third) > 0.0,
            "third angle: circles on the right"
        );
        assert!(
            side(Projection::First) < 0.0,
            "first angle: circles on the left"
        );
    }
}
