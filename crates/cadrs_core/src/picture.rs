//! The **Image** feature: a picture file (PNG, JPEG or GIF) dropped into a Part Studio, made into
//! a flat surface part showing it, which moves like any other part.
//!
//! - The file's bytes are a blob ([`crate::blobs`]) named by their content hash, as an Import's
//!   are; the feature keeps the hash, the file name, the plane it lies on, where its centre is on
//!   that plane and its size. [`ImageFeature::from_file`] (or the [`AddImage`] command) stores
//!   the bytes and sizes the picture: its longer side [`DEFAULT_SIZE`] mm, keeping its aspect.
//! - **Rebuild** (`rebuild/kernel_ops/picture.rs`): the rectangle is filled with its plane into a
//!   surface part named after the file, which carries the picture as a
//!   [`crate::solid::SolidImage`]: the rectangle's corner and its width and height vectors.
//!   Moving or copying the part (Transform) maps those with it, so the picture stays on it.
//! - The picture's top is the plane's +v side and its left the −u side, as seen from the side the
//!   plane's normal points to; [`ImageFeature::flip`] mirrors it left to right (its outline
//!   stays where it is).
//! - [`ImageFeature::opacity`] lets what is behind the picture show through (a scan traced over
//!   at half opacity keeps the curves drawn on it readable).

use std::sync::Arc;

use cadrs_sketch::PlaneRef;
use serde::{Deserialize, Serialize};

use crate::command::{Command, CommandError, Scope};
use crate::document::{Document, FeatureKind};
use crate::ids::{ElementId, FeatureId};

/// The longer side of a newly inserted picture (mm).
pub const DEFAULT_SIZE: f64 = 100.0;

/// The picture formats an Image reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
}

impl ImageFormat {
    /// The format of a file with this name (by its extension, in any case), if Image reads it.
    pub fn of_file_name(name: &str) -> Option<Self> {
        let ext = std::path::Path::new(name)
            .extension()?
            .to_str()?
            .to_ascii_lowercase();
        match ext.as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "gif" => Some(Self::Gif),
            _ => None,
        }
    }

    /// [`Self::of_file_name`] of a path's file name.
    pub fn of_path(path: &std::path::Path) -> Option<Self> {
        Self::of_file_name(path.file_name()?.to_str()?)
    }

    fn image(self) -> image::ImageFormat {
        match self {
            Self::Png => image::ImageFormat::Png,
            Self::Jpeg => image::ImageFormat::Jpeg,
            Self::Gif => image::ImageFormat::Gif,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
        }
    }
}

/// An Image feature: a picture stored with the document, shown on a flat surface part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageFeature {
    /// The file's content hash ([`crate::blobs::hash_of`]).
    pub blob: String,
    /// The file's name as inserted ("logo.png"); the part is named after its stem.
    pub file_name: String,
    pub format: ImageFormat,
    /// The plane it lies on (its frame as of when it was placed).
    pub plane: PlaneRef,
    /// Where its centre is, in the plane's coordinates (mm).
    pub center: [f64; 2],
    /// Its size along the plane's u (width) and v (height) axes (mm).
    pub width: f64,
    pub height: f64,
    /// Its turn about its centre, counter-clockwise from the plane's u axis (degrees).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: f64,
    /// How opaque it is, from 0 (clear) to 1 (as the file is; a document from before opacity
    /// reads as 1). The picture's own transparent pixels stay transparent.
    #[serde(default = "crate::solid::opaque", skip_serializing_if = "is_opaque")]
    pub opacity: f64,
    /// Mirrored left to right within its outline (a photo of a part taken from behind).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_opaque(v: &f64) -> bool {
    *v == 1.0
}

impl ImageFeature {
    /// An image of the file `file_name` (its bytes stored as a blob), centred at `center` on
    /// `plane`, its longer side [`DEFAULT_SIZE`] mm.
    pub fn from_file(
        file_name: &str,
        bytes: Vec<u8>,
        plane: PlaneRef,
        center: [f64; 2],
    ) -> Result<Self, String> {
        let format = ImageFormat::of_file_name(file_name)
            .or_else(|| sniff(&bytes))
            .ok_or_else(|| format!("{file_name}: not a PNG, JPEG or GIF file"))?;
        let (w, h) = pixel_size(&bytes, format).map_err(|e| format!("{file_name}: {e}"))?;
        let k = DEFAULT_SIZE / w.max(h) as f64;
        let blob = crate::blobs::insert(bytes);
        Ok(Self {
            blob,
            file_name: file_name.to_string(),
            format,
            plane,
            center,
            width: w as f64 * k,
            height: h as f64 * k,
            rotation: 0.0,
            opacity: 1.0,
            flip: false,
        })
    }

    /// Why it can't be built, if it can't.
    pub fn problem(&self) -> Option<&'static str> {
        if self.blob.is_empty() {
            Some("Select a picture")
        } else if !(self.width > 0.0 && self.height > 0.0) {
            Some("The picture has no size")
        } else if !(0.0..=1.0).contains(&self.opacity) {
            Some("Opacity must be 0 to 100%")
        } else {
            None
        }
    }

    /// The features it depends on: the plane's.
    pub fn parents(&self) -> Vec<FeatureId> {
        match self.plane {
            PlaneRef::Feature(fp) => vec![FeatureId(fp.feature)],
            PlaneRef::Face(fp) => vec![FeatureId(fp.feature)],
            _ => Vec::new(),
        }
    }

    /// The file name without its extension ("logo"), for the part's name.
    pub fn stem(&self) -> String {
        crate::import::stem(&self.file_name)
    }

    /// The extension its blob file gets.
    pub fn extension(&self) -> String {
        std::path::Path::new(&self.file_name)
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| self.format.extension().to_string())
    }

    /// Where the picture lies in space: the corner its file's lower left goes to and its width
    /// and height vectors. Flipped, that is the outline's lower right, and the width runs back
    /// along the outline's bottom edge.
    pub fn placement(&self) -> crate::solid::SolidImage {
        let f = self.plane.frame();
        let [c0, c1, c2, _] = self.corners();
        let at = |[x, y]: [f64; 2]| f.to_world(cadrs_sketch::Vec2::new(x, y));
        let (left, right, top) = (at(c0), at(c1), at(c2));
        let d = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let (corner, u) = if self.flip {
            (right, d(left, right))
        } else {
            (left, d(right, left))
        };
        crate::solid::SolidImage {
            blob: self.blob.clone(),
            corner,
            u,
            v: d(top, right),
            facing: None,
            opacity: self.opacity.clamp(0.0, 1.0),
        }
    }

    /// Its corners in the plane's coordinates, counter-clockwise from the lower left (turned by
    /// [`Self::rotation`] about the centre).
    pub fn corners(&self) -> [[f64; 2]; 4] {
        let (s, c) = self.rotation.to_radians().sin_cos();
        let (hw, hh) = (self.width / 2.0, self.height / 2.0);
        [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)].map(|(x, y)| {
            [
                self.center[0] + x * c - y * s,
                self.center[1] + x * s + y * c,
            ]
        })
    }
}

/// An opacity as the Image dialog shows it, in percent as appearances show theirs: "50%"
/// (a tenth of a percent at most: "37.5%").
pub fn opacity_text(opacity: f64) -> String {
    let p = format!("{:.1}", opacity * 100.0);
    format!("{}%", p.trim_end_matches('0').trim_end_matches('.'))
}

/// A typed opacity in percent ("50", "50%", "100 / 4") as a fraction, if it is 0 to 100%.
pub fn read_opacity(text: &str) -> Option<f64> {
    let t = text.trim();
    let t = t.strip_suffix('%').unwrap_or(t);
    let p = cadrs_sketch::units::eval(t, cadrs_sketch::units::Quantity::Count).ok()?;
    (0.0..=100.0).contains(&p).then_some(p / 100.0)
}

/// The format of a picture by its first bytes.
fn sniff(bytes: &[u8]) -> Option<ImageFormat> {
    match image::guess_format(bytes).ok()? {
        image::ImageFormat::Png => Some(ImageFormat::Png),
        image::ImageFormat::Jpeg => Some(ImageFormat::Jpeg),
        image::ImageFormat::Gif => Some(ImageFormat::Gif),
        _ => None,
    }
}

/// A picture's width and height in pixels.
pub fn pixel_size(bytes: &[u8], format: ImageFormat) -> Result<(u32, u32), String> {
    // The bytes say what they are when the extension is wrong (a PNG saved as .jpg).
    let format = sniff(bytes).unwrap_or(format);
    let (w, h) = image::ImageReader::with_format(std::io::Cursor::new(bytes), format.image())
        .into_dimensions()
        .map_err(|e| format!("cannot read the picture: {e}"))?;
    if w == 0 || h == 0 {
        return Err("the picture is empty".into());
    }
    Ok((w, h))
}

/// Inserts a picture as an Image feature at the end of a Part Studio: "Image N". The bytes are
/// kept in the blob cache ([`crate::blobs`]); the Store writes them next to the document when it
/// is saved.
#[derive(Debug, Clone)]
pub struct AddImage {
    pub element: ElementId,
    pub feature: FeatureId,
    pub file_name: String,
    pub bytes: Arc<Vec<u8>>,
    pub plane: PlaneRef,
    pub center: [f64; 2],
}

impl Command for AddImage {
    fn label(&self) -> String {
        "Insert image".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let x = ImageFeature::from_file(
            &self.file_name,
            self.bytes.to_vec(),
            self.plane,
            self.center,
        )
        .map_err(CommandError::Invalid)?;
        crate::commands::AddFeature {
            element: self.element,
            feature: self.feature,
            base_name: "Image".into(),
            kind: FeatureKind::Image(x),
        }
        .apply(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny PNG, `w` × `h` pixels.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn formats_by_extension_in_any_case() {
        assert_eq!(ImageFormat::of_file_name("a.JPG"), Some(ImageFormat::Jpeg));
        assert_eq!(ImageFormat::of_file_name("a.jpeg"), Some(ImageFormat::Jpeg));
        assert_eq!(ImageFormat::of_file_name("a.png"), Some(ImageFormat::Png));
        assert_eq!(ImageFormat::of_file_name("a.GIF"), Some(ImageFormat::Gif));
        assert_eq!(ImageFormat::of_file_name("a.step"), None);
    }

    #[test]
    fn a_picture_keeps_its_aspect_with_its_longer_side_the_default_size() {
        let x =
            ImageFeature::from_file("logo.png", png(40, 20), PlaneRef::Front, [5.0, 0.0]).unwrap();
        assert_eq!((x.width, x.height), (DEFAULT_SIZE, DEFAULT_SIZE / 2.0));
        assert_eq!(x.stem(), "logo");
        assert!(crate::blobs::contains(&x.blob));
        // On the Front plane (u = +X, v = +Z), centred at (5, 0).
        let p = x.placement();
        assert_eq!(p.corner, [5.0 - 50.0, 0.0, -25.0]);
        assert_eq!(p.u, [100.0, 0.0, 0.0]);
        assert_eq!(p.v, [0.0, 0.0, 50.0]);
        // The bytes say what a misnamed file is.
        assert!(ImageFeature::from_file("logo.jpg", png(4, 4), PlaneRef::Top, [0.0, 0.0]).is_ok());
        assert!(
            ImageFeature::from_file(
                "notes.png",
                b"not a picture".to_vec(),
                PlaneRef::Top,
                [0.0, 0.0]
            )
            .is_err()
        );
    }

    #[test]
    fn a_turned_picture_turns_about_its_centre() {
        let mut x =
            ImageFeature::from_file("logo.png", png(40, 20), PlaneRef::Top, [10.0, 0.0]).unwrap();
        x.rotation = 90.0;
        // On Top (u = +X, v = +Y): its width now runs along +Y, its height along -X.
        let p = x.placement();
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
        assert!(near(p.u, [0.0, 100.0, 0.0]), "{:?}", p.u);
        assert!(near(p.v, [-50.0, 0.0, 0.0]), "{:?}", p.v);
        assert!(near(p.corner, [10.0 + 25.0, -50.0, 0.0]), "{:?}", p.corner);
    }

    #[test]
    fn a_flipped_picture_is_mirrored_within_its_outline() {
        let mut x =
            ImageFeature::from_file("logo.png", png(40, 20), PlaneRef::Front, [5.0, 0.0]).unwrap();
        let (before, outline) = (x.placement(), x.corners());
        x.flip = true;
        let p = x.placement();
        // The file's lower left is now at the outline's lower right, its width running back
        // along -X: the same rectangle, the picture's columns in reverse.
        assert_eq!(p.corner, [5.0 + 50.0, 0.0, -25.0]);
        assert_eq!(p.u, [-100.0, 0.0, 0.0]);
        assert_eq!(p.v, before.v);
        assert_eq!(x.corners(), outline);
        // Turned, it is mirrored about its own upright axis, not the plane's.
        x.rotation = 90.0;
        let p = x.placement();
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
        assert!(near(p.u, [0.0, 0.0, -100.0]), "{:?}", p.u);
        assert!(near(p.v, [-50.0, 0.0, 0.0]), "{:?}", p.v);
        assert!(near(p.corner, [5.0 + 25.0, 0.0, 50.0]), "{:?}", p.corner);
    }

    #[test]
    fn opacity_reaches_the_part_and_must_be_a_fraction() {
        let mut x =
            ImageFeature::from_file("logo.png", png(4, 4), PlaneRef::Top, [0.0, 0.0]).unwrap();
        assert_eq!((x.opacity, x.placement().opacity), (1.0, 1.0));
        x.opacity = 0.5;
        assert_eq!(x.placement().opacity, 0.5);
        // Not opaque, it hides its surface; opaque, it keeps it; a board's skin (one-sided)
        // never hides its board.
        let mut solid = crate::solid::Solid {
            images: vec![x.placement()],
            ..Default::default()
        };
        assert!(solid.hides_backing());
        solid.images[0].opacity = 1.0;
        assert!(!solid.hides_backing());
        solid.images[0].opacity = 0.5;
        solid.images[0].facing = Some([0.0, 0.0, 1.0]);
        assert!(!solid.hides_backing());
        assert!(x.problem().is_none());
        for bad in [-0.1, 1.5, f64::NAN] {
            x.opacity = bad;
            assert!(x.problem().is_some(), "{bad}");
        }
    }

    #[test]
    fn opacity_is_typed_and_shown_in_percent() {
        assert_eq!(opacity_text(1.0), "100%");
        assert_eq!(opacity_text(0.5), "50%");
        assert_eq!(opacity_text(0.375), "37.5%");
        assert_eq!(opacity_text(0.0), "0%");
        assert_eq!(read_opacity("50"), Some(0.5));
        assert_eq!(read_opacity(" 25 % "), Some(0.25));
        assert_eq!(read_opacity("100 / 4"), Some(0.25));
        assert_eq!(read_opacity("0"), Some(0.0));
        for bad in ["", "%", "half", "101", "-5", "5 mm"] {
            assert_eq!(read_opacity(bad), None, "{bad:?}");
        }
    }

    /// A document saved before opacity and flip reads as opaque and unflipped, and an Image
    /// left at those writes neither (its saved text is as it was).
    #[test]
    fn an_image_from_before_opacity_and_flip_reads_unchanged() {
        let old = r#"(blob: "abc", file_name: "logo.png", format: Png, plane: Top,
            center: (1.0, 2.0), width: 100.0, height: 50.0)"#;
        let x: ImageFeature = ron::from_str(old).unwrap();
        assert_eq!((x.opacity, x.flip), (1.0, false));
        let text = ron::to_string(&x).unwrap();
        assert!(
            !text.contains("opacity") && !text.contains("flip"),
            "{text}"
        );
        let y = ImageFeature {
            opacity: 0.25,
            flip: true,
            ..x
        };
        let back: ImageFeature = ron::from_str(&ron::to_string(&y).unwrap()).unwrap();
        assert_eq!(back, y);
    }
}
