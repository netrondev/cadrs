# Plasma CAM elsewhere: what to learn from it (issue 539)

A survey of how other CAM tools cut sheet with a plasma torch, to see what cadrs has and what
it lacks. Sources: the projects' repositories and QtPlasmaC's documentation source were read;
SheetCam, Fusion and LightBurn are closed and their sites were out of reach from where this was
written, so what is said of them comes from search results and forum posts and is marked
*unverified*. Licences matter: of everything here only SVGnest (MIT) is code cadrs could port;
the rest (GPL, AGPL, closed) is for ideas only.

## The tools

| Tool | Licence | What it does well |
| --- | --- | --- |
| LinuxCNC QtPlasmaC | GPL | The controller owns Z: it probes, pierces and holds the cut height, and strips Z from programs. Materials by number (`M190 Pn`, `M66 P3 L3 Q1`) or carried in the file as a comment. THC off and on from the program (`M62 P2`/`M63 P2`), a percentage of the cut feed (`M67 E3 Qnn`), the torch off before the end of a hole with motion going on (`M62 P3`, an overcut), holes under 32 mm at 60 % feed, pierce counts for consumable wear, a lead-in made up when a cut is resumed. |
| FreeCAD CAM | LGPL | Profile from faces or edges with holes, perimeter and circles ticked apart, a side, a start point; leads are a separate "dress-up" with a style (arc, line, perpendicular, tangent), radius, angle, an offset along the path and an extension (overcut) for each end. Posts are Python scripts; none for plasma is bundled. |
| OpenBuilds CAM | AGPL | A plasma operation is outside, inside or on the path, with kerf, pierce height, pierce delay, cut height, lead-in distance and "touch off": a G-code snippet the user can edit, run before every pierce (`G38.2 Z-30 F100`, then set Z). Says so when a lead-in doesn't fit. |
| dxf2gcode | GPL | The post is a text file of templates with variables for each event (program start and end, before and after a shape, a rapid, a feed). Shapes by layer in a tree, enabled and reordered by hand. |
| Inkscape Gcodetools | GPL | Leads placed near a point the user puts down; a step out past sharp corners to keep them sharp. |
| Deepnest / SVGnest | SVGnest MIT | Nesting of parts on a sheet, with common-line cutting. |
| SheetCam (*unverified*) | closed | Operations on layers; one "outside offset" works out inside and outside for each loop; open paths are cut on the line unless told otherwise; start points moved by hand; "path rules": a trigger (a corner sharper than an angle, the last 3 mm of a cut, a small arc) and an action (a percentage of the feed, THC off), in named sets. |
| Fusion 2D Profile (*unverified*) | closed | Kerf on the tool; compensation left, right or centre, in the computer or in the control; a pierce clearance added to the lead-in. |
| LightBurn (*unverified*) | closed | Settings by layer; kerf offset on closed shapes only; the cut planner is an ordered list of rules (inner shapes first, reduce travel, best starting point). |

## What cadrs has

- Inside and outside worked out for each loop, holes first, then the nearest (Cut).
- The kerf taken off in the computer; **Kerf compensation** *On the line* for none.
- Leads in the scrap, tried shorter until they fit, a small hole pierced in its middle.
- A slower feed for small holes, a cut past the start (overlap), microjoints.
- A warning when a contour's lead-in doesn't fit and it is pierced on the cut (with this issue).
- QtPlasmaC's conventions: no Z, the material by number, THC off and on.
- With this issue: the controller chosen apart from the machine's kind, a machine's own lines at
  the start and end of every program, no Z for any beam machine, loops picked in one click,
  entry points picked by hand.

## What it lacks, most useful first

1. **A touch-off before each pierce**, for controllers that don't own Z (GRBL, Mach3, TinyG):
   lines of the machine's own run before every pierce (a probe, then set Z), as OpenBuilds has.
   The same mechanism gives lines after each cut.
2. **QtPlasmaC's hole handling in the program**: `M67 E3` for the slower feed (cadrs writes a
   lower F), and the torch off before a hole's end.
3. **Path rules**: slow down or lock THC at sharp corners and over the last few millimetres of a
   cut, as data on the operation.
4. **A material table**: kerf, feed, pierce height and delay, cut height, amps and volts by
   material and thickness, in place of typing a torch's values for each job; written to
   QtPlasmaC as its material comment.
5. **Pierce count** beside the machining time (consumable wear), and a warning for a hole
   smaller than 1.5 × the sheet's thickness.
6. **Lead-outs and per-contour leads** (FreeCAD's dress-up), a step out past sharp corners.
7. **Template posts**: every event's lines editable, not only the program's start and end.
8. **Nesting** parts on a sheet (SVGnest's method can be ported), common-line cutting.
9. **Marking** with a scribe or a low-power spot as a second tool, a pierce-only pass for thick
    plate.

Not looked at: Estlcam, PyCAM, the probe sequences each controller's own documentation gives.
