# Issue 558: option to move dimensions above the dimension line

The issue is a picture: a drawing's horizontal 25.00, its text in a break of the dimension
line, and an arrow asking for it to go above the line.

1. **What problem did they have?** cadrs draws every drawing dimension the ASME way, the value
   in a break of the line. Drawings made to ISO 129-1 (most of Europe) put the value above an
   unbroken line, and there was no way to get that.
2. **Does it serve cadrs?** Yes: drawings are for manufacture, and a shop that works to ISO
   expects ISO dimensions. It already offers ISO sheets and first-angle projection.
3. **Best way in cadrs?** What was asked: a drawing property, next to the other dimension
   settings (Drawing properties › Dimensions › Text › Text position: In line, Above line). A
   property of the drawing, not of each dimension, since a drawing follows one standard.
   The default stays In line, so no existing drawing changes.

## What it does

- `DrawingStyle::dim_text_position` (`#[serde(default)]`, so drawings saved before it load).
- Linear dimensions (and baseline sets, which are made of them): the text stays where it was
  put, the line runs 0.8 mm under its box, unbroken and under all of it when the text is
  dragged past an extension line. The arrows go inside whenever the span holds them, as the
  text no longer takes room on the line.
- Angular dimensions: the arc runs inside the text's box, unbroken. A text close to the
  corner keeps the arc no smaller than the text is wide, as before, and is then still cut.

## Left as it was

- Text stays horizontal: ISO's aligned method also turns the text along an oblique or vertical
  line, which needs rotated text in the sheet, picking and every export. A vertical
  dimension's text was already beside its line.
- Diameters and radii keep their leader with a landing beside the text.

## Tests

`cargo test -r -p cadrs_drawing`: `text_above_the_line_leaves_it_unbroken`,
`a_style_saved_before_text_position_still_loads`, and `every_field_round_trips` covers the new
panel field. No screenshots of the app: the session that made this had no GPU.
`in-line-and-above.png` is the same six dimensions' graphics (`annotation_graphics`) drawn by a
throwaway test as an SVG, In line on top and Above line below; it is not the app's rendering.
