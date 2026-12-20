# Sketches

A sketch is a flat drawing on a plane: lines, arcs, circles and other curves, held in shape by
constraints and dimensions. The closed regions of a sketch are the profiles that features such
as Extrude and Revolve turn into solids. A sketch is a feature like any other: it sits in the
Part Studio's feature list, and editing it later rebuilds everything after it.

## Starting a sketch

Click **Sketch** in the Part Studio toolbar, press <kbd>Shift</kbd>+<kbd>S</kbd>, or right-click
in the view and choose **New sketch**. A new "Sketch 1" appears in the feature list and the sketch
dialog opens with its **Sketch plane** field waiting.

Pick the plane to draw on, in the view or in the feature list:

- one of the default planes (**Top**, **Front**, **Right**);
- a Plane feature;
- a flat face of a part;
- a Mate connector in the feature list: the sketch lies in the connector's XY plane.

The connector button beside the field takes the next click as a mate connector: one in the list,
or the implicit one of the origin, face, edge or vertex you click, which becomes a new "Mate
connector 1" above the sketch. The sketch follows its connector, so to move or turn a whole
sketch, edit that connector: its **Move** offsets and its rotation about Z. A connector has to be
above the sketch in the feature list. Click the button again without picking to keep the plane
the sketch had; a connector the button made goes away once the sketch is on another plane or is
cancelled.

If a plane was already selected when you started, it becomes the sketch plane straight away.
Until the sketch has a plane, its row is red and the sketch toolbar is greyed out.

Once the sketch has its plane, and when you open a sketch again, the view turns to look straight
at the plane with the sketch's axes level and upright on the screen, by the shortest turn from
where you were looking. <kbd>N</kbd> turns it back there at any time. To keep the view where it
is, turn off **View normal to the sketch plane** in
[Preferences](../reference/preferences.md) › Navigation.

## The sketch dialog

Besides the plane, the dialog has these options:

- **Disable imprinting:** on a part face, the face's edges normally become part of the sketch, so
  what you draw splits the face into regions. Tick this to keep the face's edges out.
- **Show constraints:** shows the constraint glyphs beside the geometry.
- **Show expressions:** shows a dimension's expression (such as `#width / 2`) instead of its
  value.
- **Show dimension names:** puts each dimension's name before its value (`D2: 40`).
- **Show errors:** highlights constraints that are in conflict.
- **Show points:** shows the point markers. Turn it off to read a sketch with many points, such
  as an inserted drawing. A point still shows while the pointer is over it or it is selected, so
  you can still pick and drag it. Selecting a line or curve shows its points (its ends, a
  circle's centre, a spline's through points), selecting a text shows its box's corners, and
  selecting a dimension or constraint shows the points it measures or holds. A Bézier curve's
  control points stay, with their handles.
- **Show regions:** shades the closed regions grey. Turn it off to see the model clearly
  through the sketch. The regions are still there: you can still extrude them.
- **Show curvature combs:** draws a curvature comb on the curves (see
  [Curvature combs](#curvature-combs)).

The display options only change what the sketch shows: nothing is solved again. They are
remembered from one sketch to the next, except **Show expressions**, which starts off each time.

Under the options, a status line says how well the sketch is
[defined](#fully-and-under-defined-geometry): **Fully defined**, or **Under defined** with the
degrees of freedom that are left.

At the bottom of the dialog, the diagnostics button opens the
[Profile inspector and Constraint manager](#checking-a-sketch). When you edit a sketch that isn't
the last feature, **Final** shows the Part Studio's final result while you work.

## Drawing

While you edit a sketch the toolbar has one tab, **Draw**, with every sketch tool. From left to
right:

- **Draw**: **Line**, with the arcs in its menu, **Rectangle** and **Circle**;
- **Modify**: **Fillet**, **Trim**, **Offset** and **Mirror**;
- **Project**: **Use** and **Intersection**;
- **Dimension** and **Constraints**.

Point at a button with a mark in its corner for its menu of related tools; the button then shows
the one you used last (after an arc, **Line** reads **Arc**). Point at a group's name for a menu
of everything in it, also what has no button of its own: polygons, the Bézier curve, **Point**,
**Text** and **Construction** under **Draw**, patterns and **DXF** under **Modify**.

| Tool | How it draws |
| --- | --- |
| **Line** (<kbd>L</kbd>) | Click, click, click: each segment starts where the last ended. Drag to draw a single segment. <kbd>Esc</kbd> ends the chain. While chaining, <kbd>Shift</kbd>+<kbd>A</kbd> makes the next segment a tangent arc. |
| **Midpoint line** | The first click is the line's middle, the second its end. |
| **Corner rectangle** (<kbd>G</kbd>) | Two opposite corners. Hold <kbd>Alt</kbd> for a square. |
| **Center point rectangle** (<kbd>R</kbd>) | The centre, then a corner. |
| **Aligned rectangle** | The first side, then the width. Snapped to a point, the far side stays on it. |
| **Center point circle** (<kbd>C</kbd>) | The centre, then a point on the circle. |
| **3 point circle** | Three points on the circle. |
| **Ellipse** | Under the Circle button. The centre, the end of the major axis, then the minor radius. |
| **Ellipse with axes** | Under the Circle button. Drawn as the Ellipse, and adds its major and minor axes as construction lines, held to the ellipse by ordinary constraints (the centre is the midpoint of each, the axes are perpendicular, an axis end is on the ellipse): they move with it, and you can dimension or constrain them (an axis parallel to an edge, the length of an axis) or use one as a mirror line. Trim removes the ellipse whole, as it does an ellipse nothing crosses. Deleting the ellipse keeps its axes, still perpendicular. |
| **3 point arc** (<kbd>A</kbd>) | Start, end, then a point on the arc. Like the other arcs, under the Line button. |
| **Tangent arc** | Click the end of a line or arc, then the arc's end. |
| **Center point arc** | The centre, then the arc's ends. |
| **Inscribed polygon**, **Circumscribed polygon** | The centre, then the size. Move up or right for more sides, down or left for fewer. |
| **Bézier curve** | Click the start, then a control point per click; double-click (or press <kbd>Enter</kbd>) to place the end. Each control point raises the curve a degree, up to 15 (sixteen points). <kbd>Esc</kbd> drops the curve. |
| **Point** (<kbd>Shift</kbd>+<kbd>S</kbd>) | A single point. |
| **Text** | Draw a box: its lower edge is the baseline and its height the height of the capitals. Type the text in the dialog that opens. Right-click a text and choose **Edit text** to change it. |

While a shape is being drawn, you can type its size instead of clicking it. After the first
click, its next value (a rectangle's width, a circle's diameter, a line's length) shows in a box
by the shape: type a number and press <kbd>Enter</kbd> or <kbd>Tab</kbd>, and the shape keeps
that size while you move the mouse to pick its side. The box moves on to the next value (the
rectangle's height); <kbd>Enter</kbd> or <kbd>Tab</kbd> on the last value places the shape. A
click places it at once, with the values typed so far and the mouse for the rest, and
<kbd>Esc</kbd> in the box forgets the values typed. Each value you type becomes a dimension;
a shape placed with clicks alone gets none.

| Tool | Values |
| --- | --- |
| **Line** | Length (a tangent arc in the chain: its radius) |
| **Corner rectangle**, **Center point rectangle** | Width, then height (with <kbd>Alt</kbd>, a square: its side) |
| **Aligned rectangle** | The first side's length, then the width |
| **Midpoint line** | Length |
| **Center point circle** | Diameter |
| **3 point circle** | Diameter, once two points are placed |
| **3 point arc** | Radius, once its ends are placed |
| **Tangent arc**, **Center point arc** | Radius |
| **Ellipse** | The major axis, then the minor axis |
| **Inscribed polygon**, **Circumscribed polygon** | Diameter, then the number of sides |

**Insert DXF, DWG, SVG, EPS or PDF** (**DXF** in the **Modify** menu) brings a 2D drawing into the
sketch. Pick a file from the **Current folder** or **Other folders** tabs, or **Import…**.
**Units** applies to DXF and DWG files; **Use file origin position** keeps the drawing where it is
relative to its own origin (untick it to centre it on the sketch origin). Lines, arcs, circles,
polylines and splines come in joined at their ends, so they close regions.

**Spline** and **Insert image** (**Image**) are in the **Draw** menu but not available yet.

| Tool | Status |
| --- | --- |
| **Spline** | Not available yet. Use **Bézier curve**, in the same menu. |
| **Insert image** | Not available in a sketch yet. To trace a picture, drop a PNG, JPEG or GIF file on the Part Studio while no sketch is open: it becomes an Image feature on the default plane that faces the view. |

### Inference

As you draw, the pointer snaps to points, midpoints, intersections, curves, and horizontal and
vertical guides lined up with points you passed over. Each snap adds the matching constraint
(coincident, horizontal, and so on) along with the new geometry; the small grey glyph beside the
pointer shows what will be added. Hold <kbd>Shift</kbd> to draw without inference.

**Snap sketches to grid** (the view menu at the bottom right, off unless you turn it on) puts a
point on the nearest crossing of the grid wherever nothing else snaps. The step is the grid's as
drawn, so it gets finer as you zoom in. Along a horizontal or vertical guide or an axis the
point keeps to the guide and takes the grid's spacing along it. It does nothing while the grid is
hidden, and <kbd>Shift</kbd> turns it off for one point.

## Editing geometry

With no tool active, click geometry to add it to the selection; clicking empty space clears it.
Drag from empty space to box-select: left to right selects what is fully inside the box, right to
left also what it touches. <kbd>Ctrl</kbd>+<kbd>A</kbd> selects everything, and
<kbd>Delete</kbd> removes the selection.

<kbd>Ctrl</kbd>+<kbd>C</kbd> copies the selected curves and points, with the constraints and
dimensions among them, and <kbd>Ctrl</kbd>+<kbd>X</kbd> cuts them (copies, then deletes, as one
undo step); the sketch's right-click menu offers **Copy** and **Cut** too.
<kbd>Ctrl</kbd>+<kbd>V</kbd> pastes them into this sketch or another, centred on the pointer
when it is over the sketch plane and otherwise where they were (in the sketch they came from,
on top of the originals). Constraints and dimensions that tie the copied geometry to anything
else, the origin and the axes included, are left behind, so the pasted copy is free to place
and constrain again; formulas typed into the copied dimensions are left too (their values
stay). An **Equal** is the exception: pasted into the sketch they came from, the copies stay
equal to the curves the originals are equal to, so a copy of a hole made equal to the first
hole still takes its size from that first hole. (A copied dimension that would only repeat that
size comes in as a driven one.) In another sketch there is nothing to be equal to, and the copy
keeps the size it had. Selected dimensions and constraints come only with their geometry. Unlike
<kbd>Delete</kbd>, Cut leaves a line whose end alone was selected (a box that the line leaves):
that point is neither copied nor cut. Texts and sketch patterns in the selection aren't copied
yet. A whole sketch is copied with **Copy sketch** in the feature list's context menu.

Drag a point or a line to move it, or a circle or arc to change its radius; constraints and
dimensions hold while you drag.

| Tool | What it does |
| --- | --- |
| **Fillet** (<kbd>Shift</kbd>+<kbd>F</kbd>) | Click a corner where two lines meet (or the two lines) and type the radius, or drag from the corner to size it. Further corners in the same use get fillets equal to the first. Two lines that don't touch can be picked too: a line that stops short of where they would meet is extended there, and a line that runs past it is cut there, losing its shorter piece (whichever side you clicked), in the same undo step. Parallel lines are refused, and so is a line that would have to grow from an end joined to another curve or held by a constraint or dimension, and a crossing where another curve already ends. |
| **Chamfer** | The same picks, two lines that don't touch included; two equal distances by default. |
| **Trim** (<kbd>M</kbd>) | Click a curve to remove the piece between its nearest crossings, or the whole curve if nothing crosses it. Drag a trail across curves to trim every piece it crosses. |
| **Extend** (<kbd>X</kbd>) | Click a line or arc near the end to grow, then click where it should end; it stops at the first curve in the way. |
| **Split** | Click a curve to cut it in two there. A circle takes two clicks. |
| **Offset** (<kbd>O</kbd>) | Click curves (or drag along one to take its chain), then click empty space or press <kbd>Enter</kbd>, choose the side with the pointer and type the distance. In a sketch on a face, clicking inside the face offsets its outline. <kbd>S</kbd> and <kbd>Q</kbd> set its options (see below). |
| **Slot** | Click a line or arc (usually construction) to make it the centre line of a slot, then type the width. Further picks make slots of the same width. |
| **Mirror** | Pick the mirror line first, then each curve to mirror (or drag a box around several). Each copy is held to its original by a Symmetric constraint. <kbd>Enter</kbd> or <kbd>Esc</kbd> ends the tool. |
| **Linear pattern** (Pattern ▾) | Select what to pattern (click, or drag a box), then choose the tool. Set the instance count and the distance along the direction (the sketch X axis; click the field, then a line or axis, for another, or a part's straight edge: it is used as a construction line, linked to the edge, which ✓ keeps and undoes with the pattern), and a second direction's count above 1 for a grid. **Centered** puts the original in the middle of its row instead of at the start (with an even count, one more on the far side); each direction has its own. The copies are previewed; ✓ makes them as one undo step. |
| **Circular pattern** (Pattern ▾) | The same, round a centre point (the origin; click the field, then a point, a circle or arc for its centre, or a part's corner, which is used as a point held where the corner is) with the instance count and the angle they span (360° spaces them evenly). Clear **Equal spacing** to give the angle from one instance to the next instead; the angle shown changes to match, so the pattern stays as it is. Each copy is the original turned round the centre; clear **Rotate instances** for copies that keep the original's orientation (slots that must all stay upright, say): each only moves, as far as the original's first point (a circle's or arc's centre) goes round (with this cleared, the original can't touch the centre point). **Centered** keeps the original where it is and puts the copies on both sides of it instead of on from it: 6 over 90° stand 18° apart, two before the original and three after (a negative angle puts the odd one on the other side); the angle's arc then spans them all, from the first copy to the last. |

The Offset tool has two options, each switched on and off with a key while the tool is on, and
kept until the sketch closes; a prompt at the top shows which are on:

- **Symmetric** (<kbd>S</kbd>): the curves are offset to both sides at the one distance, so
  there is no side to choose. One dimension drives both sides. If either side can't be made
  (a circle smaller than the distance, inside), neither is.
- **Construction** (<kbd>Q</kbd> or the Construction button): the copies are construction
  geometry, whatever the curves they copy are. In the Offset tool these change only this
  option, never the picked curves or the construction mode the drawing tools use.

A face's outline is always offset to one side, as regular geometry.

The copies of a pattern follow their original: change its dimensions or drag it and every copy
changes with it.

A pattern shows on the sketch, beside its original, so it can be changed later. Its **marker**
is a small box with the pattern's icon (shown with the pattern's numbers, whatever *Show
constraints* says, until the pattern is only a few pixels on screen): point at it and
the original and its copies light up; right-click it and choose **Edit pattern**, or double-click
it, for the pattern's dialog; select it and press Delete to delete the pattern (the copies go,
the original stays). Its numbers are drawn in green: the count of each direction as `4×` with an
arrow onto the original, the distance between instances as a dimension from the original to its
first neighbour, and a circular pattern's angle as an arc round its centre (the whole span with
Equal spacing, otherwise one step). **Double-click a number to change it in place**, as a
dimension's value; a count of 1 in every direction deletes the pattern's copies. These numbers
are the pattern's own, not dimensions: they do not constrain the sketch. Selecting one of a
pattern's entities and choosing the Pattern tool again opens its dialog too.

While the pattern's dialog is open, for a new pattern or one being changed, the same numbers
show for the pattern as the dialog has it and can be changed in the same way, and each direction
has a **drag arrow** just beyond the original's first copy: drag it along its direction to set
the distance (rounded to a step that suits the zoom; type the value for an exact one). Dragged
back through the original, the direction flips. The second direction shows `1×` and an arrow
at the original until it has a count: drag that arrow (a copy follows the pointer) or set the
`1×` to 2 or more to make a grid. A circular
pattern's arrow is dragged round the centre to set the angle.

<kbd>Esc</kbd> leaves the active tool; pressed again, it clears the selection. It never leaves
the sketch itself. With a tool active, a right-click in the view does what <kbd>Esc</kbd> does,
so a tool can be left with the mouse alone; with no tool it opens a menu.

## Construction geometry

Construction geometry is drawn dashed. It helps lay out a sketch (a centre line, a reference
circle) but makes no regions, so features don't use it.

**Construction** (<kbd>Q</kbd>) works two ways: with curves selected, it turns them into
construction geometry, or back if they all are already; with nothing selected, it switches
construction mode on or off for the geometry you draw next.

## Constraints

A constraint fixes a relation between pieces of geometry. Choose one from the **Constraints**
menu (the toolbar button with ▾) or with its key. With geometry selected, the constraint applies
to it at once. With nothing selected, the tool stays active: pick the geometry, and each set that
fits gets the constraint, until <kbd>Esc</kbd> or another tool.

| Constraint | Key | Takes |
| --- | --- | --- |
| **Coincident** | <kbd>I</kbd> | Two points (they become one), a point and a curve (the point lies on it), or two lines (they become collinear). |
| **Concentric** | <kbd>Shift</kbd>+<kbd>O</kbd> | Two circles or arcs, or a point and a circle (the point goes to the centre). |
| **Parallel** | <kbd>B</kbd> | Two or more lines. |
| **Tangent** | <kbd>T</kbd> | A line and a circle or arc, two circles or arcs, a line and an ellipse, or a Bézier curve and the curve it meets. |
| **Horizontal** | <kbd>H</kbd> | A line, or two points. Or a point and then a line: the point is held level with the line's middle, where a point is added (with a Midpoint) if there is none. |
| **Vertical** | <kbd>V</kbd> | A line, or two points. Or a point and then a line: the point is held straight above or below the line's middle, as for Horizontal. |
| **Perpendicular** | <kbd>Shift</kbd>+<kbd>L</kbd> | Two lines. |
| **Equal** | <kbd>E</kbd> | Two or more lines (equal lengths), circles and arcs (equal radii), or ellipses (equal major and minor sizes). All must be of one kind; each is made equal to the first. |
| **Midpoint** | <kbd>Shift</kbd>+<kbd>M</kbd> | A point and a line (the point goes to its middle), or a point and an arc (the point goes halfway along the arc, not to the middle of its chord). Or two lines: the second moves so that they cross at their middles. |
| **Normal** | <kbd>Shift</kbd>+<kbd>K</kbd> | A line and a circle, arc or ellipse. Or a line, then a default plane or Plane feature: the line is held normal to that plane. |
| **Pierce** | <kbd>Shift</kbd>+<kbd>G</kbd> | A point and a part edge (or another sketch's curve, or a curve) that crosses the sketch plane: the point stays where it crosses. |
| **Symmetric** | <kbd>Shift</kbd>+<kbd>Q</kbd> | An axis line and two points or two curves of the same kind, picked in any order. Among three lines the first is the axis, unless it is an ordinary line and exactly one of the other two is a construction line: then that one is. The axis stays picked for the next pair. |
| **Fix** | <kbd>Shift</kbd>+<kbd>J</kbd> | Anything: it stays where it is. |
| **Curvature** | | Two curves meeting end to end, at least one a Bézier curve: they join smoothly, with the same curvature. |

Constraints show as small glyphs beside the geometry. A point that is coincident with something
is drawn as a square instead of a round dot. Click a glyph to select it, then press
<kbd>Delete</kbd>, or right-click it for its menu. Hovering a glyph highlights the geometry it
holds.

Constraints can also refer to geometry outside the sketch, without **Use**. With a constraint
tool active, pick another sketch's point (a line's end, a centre, a sketch point) or a part's
corner as if it were a sketch point, and another sketch's curve or a part's edge as if it were
a curve of the sketch: make a point coincident with another sketch's point, a line parallel to
a part's edge, a circle concentric with another sketch's circle. What you pick is taken where
it projects onto the sketch plane, and the sketch follows it when its source changes. What is
picked is kept in the sketch only as a hidden reference: nothing is drawn for it but the
constraint's glyph (it shows while the pointer is over it), the Constraint manager lists it under
**External**, and it goes when the last constraint or dimension that refers to it is deleted.
The **Dimension** tool measures to the same points and curves. While you draw, the cursor snaps
to another sketch's points and curves and to the parts' edges and corners, and constrains to
them, so a line can start on a part's corner or run along its edge in one click (Preferences ›
Navigation › **Snap and constrain to part edges while drawing**, on unless turned off, leaves the
parts out).

The shown planes work the same way with a constraint tool or **Dimension**: each shows in the
sketch as the line where it cuts the sketch plane, and that line is picked like a line of the
sketch, to put a point on a plane or dimension from it.

Only sketches and parts made before the sketch can be picked, and a sketch that a feature has
used up (hidden in the view) is left out: show it first. If the source of a reference is
deleted, its link shows an error and the geometry stays where it was.

## Dimensions

**Dimension** (<kbd>D</kbd>) picks one or two pieces of geometry, and the dimension follows the
pointer; click to place it. What it measures depends on the picks:

- a line: its length;
- two points, or a slanted line: the horizontal distance if you move the label up or down, the
  vertical distance if you move it left or right, the straight distance in between;
- a point and a line: the perpendicular distance;
- two lines: the angle between them, the quadrant you place the label in choosing which angle;
- a circle: its diameter; an arc: its radius;
- an arc and one of its end points: its length, measured along the arc and shown as `⌒47.124`;
- an arc and its centre point: the angle it sweeps about the centre, less than 360°, without
  drawing radius lines to its ends. Trimming, extending or splitting the arc, or filleting at
  its end, deletes its length and angle dimensions, since its ends move;
- a circle or arc with another piece of geometry: the distance to its near or far side, by which
  side of the circle you clicked;
- a point and a construction line, placed across the line: a diameter (twice the distance), as a
  revolve about that line will have.

A **Fillet** or **Chamfer** keeps the corner it took away as a small hollow point,
the virtual sharp, where the two lines would still meet: pick it as a point to dimension to the
corner. For two lines that never met, place a **Point** and make it **Coincident** with each
line. Two lines filleted or chamfered by picking both, without touching, get one too, where they
now meet.

Once placed, the value box opens: type the value and press <kbd>Enter</kbd>, and the geometry
moves to match. <kbd>Esc</kbd> keeps the measured value. Double-click a dimension's value to edit
it later, drag the value to move its label, or select it and press <kbd>Delete</kbd>.

Values are in mm unless you say otherwise. They can carry units (`25`, `2.5 cm`, `1 in` or
`1"`, `2 ft` or `2'`, `25 um`, `10 mil`, `0.5 km`, `30 deg`, `0.5 rad`) and arithmetic
(`2*10+5`, `(50)/2`, `7 % 3`, comparisons and `cond ? a : b`), and `pi`. The functions are
`sqrt`, `cbrt`, `abs`, `sign`, `min`, `max`, `hypot`; `sin`, `cos`, `tan` (exact at multiples of
90°), `asin`, `acos`, `atan`, `atan2`; `floor`, `ceil`, `round`, `trunc` (of a number, or of a
value to a step: `round(1.26 in, 0.1 in)`); `mod` (a remainder that is never negative); `log`
and `ln` (natural), `log10`, `exp`; and `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`.
Feet and inches are written as a sum (`5' + 3"`). Type `#` and a variable's name to use a
variable, as in `#width / 2`; the variable must be defined above the sketch in the feature list,
or come from one of the document's Variable Studios. A value that can't be used turns red with
a message, and isn't applied.

The first length you type into a sketch scales the whole sketch to match, so its shape is kept.

A dimension is **driving** (it sets the geometry) or **driven** (it only measures). Right-click a
dimension and choose **Change to driven dimension** or **Change to driving dimension**.

## Fully and under-defined geometry

Geometry is coloured by how well its constraints and dimensions pin it down:

- **blue:** under-defined: it can still move;
- **black:** fully defined;
- **red:** part of a conflict.

The sketch dialog says the same of the whole sketch: **Fully defined** once nothing can move,
**Under defined: 3 degrees of freedom** while three independent movements are left (a free point
has two, a free circle three: its centre and its radius), and **Over defined** when constraints
conflict. A sketch need not be fully defined to be used.

When constraints conflict, the sketch shows "Some constraints are not applicable to the current
geometry and have not been solved." and its row in the feature list turns red. Undo the last
change, or delete one of the red constraints or dimensions.

Closed regions are shaded grey: those are the profiles other features can use.

## Using edges

**Use** (<kbd>U</kbd>) brings outside geometry into the sketch. Hover a part edge, another
sketch's curve, a curve (a helix, a projected curve, a published edge), or a face to preview its
projection onto the sketch plane, and click to take it. The sketches and curves a Derived
feature brought in can be used like the Part Studio's own.
A flat face gives all its edges; a curved face gives its outline as seen along the sketch
normal. Used curves are fixed in place and drawn black, with a link glyph you can delete to
remove the link.

Used curves follow their source: when the part or sketch they came from changes, they update.

## Intersection

**Intersection** (beside **Use**) takes a plane: one of the default planes or a Plane feature
made before the sketch, clicked in the feature list, or in the view where it is seen at an
angle. It adds the line where that plane cuts the sketch plane. The line stays on the plane and
follows it when it moves; its two ends are free to slide along it, so it can be dimensioned or
trimmed to length. A plane parallel to the sketch has no such line.

## Insert DXF, DWG, SVG, EPS or PDF

Insert DXF, DWG, SVG, EPS or PDF brings a 2D drawing from a file into the sketch as curves. Its
lines, arcs, circles, polylines and splines are joined at their ends, so closed shapes make
regions.

- **Current folder** lists the drawings in the folder named under it; the search field narrows
  the list.
- **Units** is the unit a DXF or DWG file's numbers are read in; other files come in at their
  own size.
- **Use file origin position** keeps the drawing at its own origin; unticked, it is centred on
  the sketch origin.
- Click a file to insert it, or use **Other folders** or **Import…** to pick one elsewhere.

**Units** starts at **Millimeter**, or at **Inch** in a document that works in inches. Set it
and **Use file origin position** before you choose the file: inserting closes the panel. The
insert is one undo step. It also turns **Show constraints** and **Show points** off, so the
drawing isn't covered in constraint glyphs and point markers.

SVG files are read directly. Curves that are circular arcs become arcs and circles, other curves
become Bézier curves, and text is left out. EPS, PDF and Illustrator files need Ghostscript and
Poppler installed, and only a PDF's first page is read. DWG files need LibreDWG or the ODA File
Converter installed.

## Checking a sketch

The diagnostics button at the bottom of the sketch dialog opens two panels:

- **Profile inspector** lists the **Loose ends**: ends of regular geometry that join nothing,
  the usual reason a region doesn't close. Each is marked with a red dot; click a row, or
  **Previous** and **Next**, to zoom to it.
- **Constraint manager** lists the sketch's constraints and dimensions. Under **Filters** you
  can narrow the list by type, by **Mode** (**Internal**, **External**, **In context**) and by
  **Status** (**Driven**, **Solved**, **Errors**), and **Sort by** **Constraint** or **Entity**.
  With **Automatically select constraints** off, it lists only what the selected geometry uses.
  Hover a row to highlight its geometry; each row's trash deletes it, and **Delete all** deletes
  every row the filters show.

The dialog's **Show curvature combs** shows how smoothly the curves bend.

### Curvature combs

Tick **Show curvature combs** in the sketch dialog to see how the curvature of the sketch's
curves changes along them (only the sketch you are editing is combed). Each curve gets a comb of
40 teeth, each standing square to the curve on the side away from its centre of curvature, as
long as the curve is curved there, and a line through their tips, drawn from the curve sampled
more finely than the teeth so that it is smooth wherever the curvature is. A smooth line through
the tips means the curvature changes smoothly; a jump or a kink shows where it doesn't. Where a
curve bends the other way, the teeth cross to its other side. An arc or a circle has teeth all
the same length; a line, or a Bézier curve with its control points in line, has no comb.

The teeth are spread evenly along the curve's parameter rather than by length, so they stand
closer together where the curve is drawn more slowly: toward the ends of an ellipse's long axis,
or along a Bézier curve near a short handle. Where the curve has no direction, such as at the
end of a Bézier curve whose control point sits on that end, there is no tooth; the curvature
grows without limit toward that point, so the teeth just beside it are long and set the scale
for every comb shown.

With curved curves selected, only they get combs (a construction curve too). With none selected,
or only points and lines, every arc, circle, ellipse (an offset one too), elliptical arc, Bézier
curve and spline that isn't construction geometry does. All the combs shown share one scale, so
their tooth lengths compare: the longest tooth is a fifth of the size of the combed curves. The
scale is in the sketch's own units, so the teeth zoom with the curves (unlike the Part Studio's
combs, which keep a fixed length on screen), and it follows the most curved curve shown: a small
arc elsewhere in the sketch can make a gentle curve's teeth too short to read. Select the curve
you are shaping to fit the scale to it.

The combs follow the sketch as you edit it: drag a Bézier curve's control point, or a point a
spline runs through (splines come in from imported drawings and **Use**), and watch its comb to
shape it. The scale is fitted again as you drag.

The curvature is taken from the curve itself, not from the line drawn on screen. The setting is
remembered from one sketch to the next. To comb a part's edges, use
[Analysis tools](../concepts/window.md#analysis-tools) › **Curvature combs**.

## Finishing a sketch

Click ✓ or press <kbd>Enter</kbd> to accept: everything you did in the sketch becomes one undo
step. ✕ cancels: a new sketch is removed, and an edited one goes back to how it was. A toast
offers **Restore** in case you didn't mean it. <kbd>Esc</kbd> never leaves a sketch, so an extra
press can't throw your work away.

To edit a sketch again, double-click it in the feature list, or right-click it and choose
**Edit**.

## Shortcuts

The sketch tools and constraints have single-key shortcuts, listed in the tables above and on
the [Keyboard shortcuts](../reference/keyboard-shortcuts.md#sketch) page.
