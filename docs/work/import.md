# Import (other CAD programs' files: `cadrs_cadmpeg`, `cadrs_cadir`, `cadrs_fusion`, `cadrs_sldprt`)

## CATIA

### ◐ A CATIA part imports with its pads, pockets and holes only, and no solid
`cargo test -r -p cadrs_cadir --test nist -- --ignored --nocapture` (NIST's CTC-02,
`target/corpus/nist/x/nist_ctc_02_asme1_rc_ct5290_ra.CATPart`, not in git): the history builds
116196198.499 mm³ and 2022196.551 mm² against its STEP twin's 47106816.176 mm³ and 2480623.935
mm² (+146.7 %, −18.5 %); the saved body reads as 2 faces of 273.5 mm².

- **Wanted:** the part as a cadrs document of sketches, extrudes, holes, drafts, fillets and the
  shell, in the file's order.
- **Done when:** the document's body is within 4e-6 of the file's own STEP twin
  (brep-bench's `integration/nist-ctc-02`).
- **Known:** the reader is cadmpeg's CATIA codec, worked on in our fork
  (https://github.com/netrondev/cadmpeg, branch `catia`, checkout `~/work/cadmpeg`; its
  `LEGAL.md` allows only the bytes of files we may hold and public information; its spec of
  what it states is `docs/formats/catia.md` §7.3.3). CATIA models +Z up, the twin's axes.
  With cadmpeg at `5df93db8` (2026-12-09) the 80 features come out as:

  | Kind | Count | Outcome |
  |---|---|---|
  | sketch (tree members) | 7 | built (the 11 a pad or pocket owns are drawn with it) |
  | extrude (pad, pocket) | 17 | 14 built; 1 built and cuts nothing (pocket 10160 trims what the drafts and fillets make); 2 not imported |
  | hole | 10 | placed from the two sketches each owns (reported as partly), its wall on the twin |
  | draft | 9 | not imported |
  | fillet | 5 | not imported |
  | shell | 1 | not imported |
  | pattern (untyped) | 5 | not imported |
  | datum, patch, split, native | 26 | not imported |

  78.3 % of the history's mesh points lie on the twin and its extent is the twin's but for +X
  (the lugs there are pattern 7608's). `Builder::extrude` reads `direction.reversed` and a
  `between` span's two signed amounts (a start offset, or a second end), against the cadrs
  plane's own normal where a default plane faces the other way; `Builder::hole` reads a hole's
  owned sketches: the one without entities is its start face (normal against the axis), the
  other its half section (`u` the depth, `v` the radius: counterbore, flat or coned bottom).
  Feature names are not stated (rows show the record's number).
- **Needed from the decoder**, by feature:
  - *Pockets 960 and 2189:* `span` (their `Limit` records' types are not 1, a length: the
    limit's kind, the face or plane it goes up to as a pick, and its offset; 2189 has
    `OffsetFromSurface` 57).
  - *Holes (10):* `positions.points.picks` (unread; cadrs takes the section sketch's origin),
    `start` (the face drilled into), `direction`, `extent` (blind, up to next, through),
    `shape.head` for the three counterbores (their `Diameter.2`, `Depth.2` are parameters with
    no role), whether it is threaded (`ThreadingDepth`, `DiameterThread`, `Pas` are parameters
    on every hole) and the bottom angle's role (`Angle`).
  - *Patterns (5: 7608 after the lug pad, 1655, 2852, 3064, 4757 each after a hole):* typed as
    `unresolved` of family `pattern` with no parameters: the kind (mirror, rectangular,
    circular, user), `seeds` (the feature patterned), the mirror plane or the directions, counts
    and spacings, or the positions sketch (tree sketches 1449, 2680 and 4357 each stand before
    a patterned hole).
  - *Shell 151:* `removed.picks` (the faces opened); `thickness` is stated (inside 40,
    outside 0).
  - *Drafts (9):* `sets[].faces.picks`, `neutral` (the neutral plane or face) and `pull` (the
    direction); `sets[].angle` is stated. `Angle2` and `DraftFittedParameter` are parameters
    with no role.
  - *Fillets (5):* `sets[].edges.picks` (edges, or faces whose edges are rounded) and the
    propagation mode; the radius is stated (25, 8, 10, 6, 10).
  - *Datum planes 2904 and 2908, the points and frames:* `inputs[].reference.picks` and the
    `resolved` frame (a plane's alone would let sketches and limits name it).
  - *Split 13030, patch 13021:* their picks.
  - *All features:* `name`. *Sketches:* `construction` flags (`design.sketch-flags-unread`).
  - A pick cadrs can use resolves to geometry at the feature's place in the history: the
    sketch entity and extrude a face or edge came from, or a point on it (`EdgeRef` and
    `FaceRef` are a part, a name and a seed point). The edges and faces a fillet or shell took
    away can be found on the saved body (`Builder::edges_off_saved`, `faces_off_saved`), which
    needs the saved solid read.
- **Open:** why the saved solid is not read (the part has 635 faces; CADIR's `geometry` holds
  666 surfaces, 784 curves, 870 vertices, no faces or edges).

## Fusion

### ☐ 45 of the corpus's Fusion files do not build: thin extrudes, starts off the plane, joints
`cargo test -r -p cadrs_fusion --test corpus`: 91 of 137 files build at cadmpeg `5df93db8`
(2026-12-09); the test's `NOT_YET` names the rest by cause.

- **Wanted:** each file's history builds its saved body, and its name leaves `NOT_YET`.
- **Known:** all 45 are new to the corpus since cadmpeg `947b64ff`, whose 78 building files
  still build. 29 are thin extrudes (16 open profiles: "The selected sketch regions no longer
  exist"; 10 build another body from "the parameters it owns"), 9 start off the sketch's plane
  or from a face and build another body, 2 are joins (one a mirror whose plane is not read),
  and 5 need primitives, joints, holes, threads or a stored shape among other features.

### ☐ `cadrs-cadir` alone reads no `sketch_region` profile
"a profile pick of kind sketch_region is not imported yet": 236 features of cadmpeg's corpus
at `5df93db8` (2026-12-09), in the formats with no reader of their own.

- **Wanted:** `Builder::profile_sketches` (`crates/cadrs_cadir/src/lib.rs`) turns the pick into
  the extrude's `RegionRef`s.
- **Known:** the pick is the sketch and the region's `outer` and `holes` loops as sketch
  entities, with a `fragment` (`index` of `count`) where an entity is cut by others. Fusion
  files do not need it: `cadrs_fusion` builds a typed feature from its Fusion record.

### ☐ The launcher entry has no file type for `.3mf`
`cargo test -r -p cadrs -F app-tests --test startup the_launcher` fails on main (53928d6) with
`no type for .3mf`: the app imports 3MF, and `tools/linux/cadrs-mime.xml` and `cadrs.desktop`
don't name it, so a file manager doesn't offer cadrs for such a file.

## STEP

### ☐ A 44.5 MiB STEP assembly crashes the import (issue #859)
Importing GrabCAD's "Free Milli" CNC router (cadrs 0.2.11, Linux) ended the app with no import.

- **Wanted:** the file imports, or the import says why not; the app stays up either way.
- **Done when:** a run of that file (not in git: GrabCAD wants a login) ends with parts or a
  message, and its peak memory is written here.
- **Known:** the reporter's log is attached to the issue and "does not tell much". Not tried
  here: neither the file nor the log could be downloaded from a cloud session (2026-12-15).
- **Open:** whether it is memory (the kernel's process, or the app's meshes) or a panic.
