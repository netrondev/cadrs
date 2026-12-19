# Can a springcraft adapter be a cadrs kernel backend?

The question: can `cadrs_kernel::Kernel` be implemented by a client of the
[brep-conformance](https://github.com/springcraft-ai/brep-conformance) line protocol (version
1.1.0), so that cadrs models with any kernel that has an adapter (kentron, leancad, springrep,
OpenCASCADE, …)? It is the reverse of `brep-conformance-cadrs`, which puts `cadrs_kernel` behind
that protocol.

## Verdict: partially feasible

**Solid modelling works. Surface, wire and Onshape-dialog features do not.**

- **Works**: extrude, revolve, screw, sweep, loft and primitives of solids; booleans; transforms;
  the usual fillets and chamfers; shell, draft, offset, thicken, delete and move face; split by a
  plane; STEP import; and every query, with faces, edges, display meshes and persistent names.
- **Doesn't**: anything that makes or uses a sheet or a wire body, thin features, "up to" ends,
  swept solids, face splits, simplify and heal, and open splines in a profile. These return
  `KernelError::Unsupported`. There is no silent fallback to the native kernel.
- **The condition**: the adapter must offer `write_step`. Every adapter tried here does.

The protocol alone is not enough. It has no face or edge ids, no history and no exact geometry in
any reply but `write_step`'s. What makes it work is keeping a **mirror** of each solid: the STEP
file the adapter writes, read by cadrs's own reader into an ordinary native body.

## How it would work

Each body is a pair: the adapter's handle and its mirror in a private `NativeKernel`.

| Need | Where it comes from |
| --- | --- |
| Modelling | One request to the adapter |
| `faces()`, `edges()`, `vertices()`, ids | The mirror |
| Display, hidden lines, distances, picking | The mirror (the protocol's `mesh` and `display` carry no exact curves) |
| Volume, area, centroid, inertia, curvature, … | The adapter where it offers them, else the mirror |
| Naming an edge or a face in a request | A point on it, taken from the mirror (its edge's middle, a point inside its face) |
| `OpResult::history` | Worked out from geometry: the input mirrors, the profile and the result's mirror |
| `write_body` / `read_body` | The mirror; the adapter gets it back by `read_step` |

A mirror is accepted only if its volume and area agree with what the adapter measures of its own
solid, within the adapter's declared tolerance. A STEP file that cadrs misreads is then an error,
not a wrong part.

The mirror also covers what the protocol's session lacks. A body without a handle (an imported
part, one read from the cache, or any body after the worker crashed) is sent by `read_step` when an
operation first needs it.

### Measured

Round trips of ten solids (box, cylinder, sphere, drilled box, one edge filleted, three fillets
meeting at a corner, shell, cross-drilled block, crossing bores, and a reread file) through
`write_step` into cadrs's reader:

| Adapter | Solids read back valid | Volume and area | `write_step` | cadrs's read |
| --- | --- | --- | --- | --- |
| cadrs 0.2.13-beta | 10 of 10 | to 1e-11 relative | 0.02–3 ms | 0.1–7 ms |
| kentron 0.24.1 | 10 of 10 | to 1e-10 relative | 0.03–3 ms | 0.1–29 ms |
| leancad 0.1.0 | 9 of 9 (no `read_step`) | to 1e-11 relative | 1–490 ms | 0.1–2.5 ms |

The slow ones are the crossing bores, whose edge is a fitted spline. All three gave the same number
of faces. The crossing bores came back with 21, 23 and 24 edges, because each kernel cuts the
fitted curve its own way. So an edge's id means nothing across kernels; its name, made from its
faces, does.

## The concerns

**No topology enumeration: resolved** by the mirror.

**Picks by points: resolved, with one gap.** The adapter takes the edge or face within `10·ε`
(1e-6 mm) of the point. The mirror's points are exact to the digits in the file, so they land. The
gap is a solid that touches itself along an edge: two edges run through one point, and the protocol
refuses blends there.

**No history: resolved by geometry for most operations.**

| Operation | Rule |
| --- | --- |
| Boolean, split, fillet's kept faces | The result's boundary is made of pieces of the inputs'. A result face continues the input faces it shares points with |
| Extrude, revolve, screw | Map a point of the face back to the sketch plane: it lies on one profile curve, or inside a region (a cap) |
| Sweep, loft | The face that holds points of a profile curve is that curve's side |
| Fillet, chamfer | A new face between the two faces of a picked edge is `FromEdge`; one that touches only blends, or the faces of several picked edges, is `FromVertex` |
| Transform | The adapter moves its solid and the mirror is moved by the same matrix, so ids are kept |
| Shell, draft, offset, move and delete face | The moved face lies on the input face's surface, moved as asked |

A face no rule explains is left out of the history, and cadrs names it by position (`Unnamed`). Such
a name may not survive an edit upstream; that is the one quality cadrs loses on a foreign kernel.
Two inputs with coincident faces both count as the result face's origin, as in the native kernel.

**Display: resolved** by tessellating the mirror.

**Speed.** Each result costs a `write_step` and a read on top of the operation. That is under a
millisecond for analytic parts, and tens of milliseconds where long fitted splines are written.

**Memory.** The protocol frees solids only all at once (`reset`), so a long session grows the
worker.

## Every method of the trait

"Adapter" is one protocol function, "composed" several, "mirror" the native query on the mirror.

### Making solids

| `Kernel` | How | Limits |
| --- | --- | --- |
| `primitive` | Adapter: `box`, `cylinder`, `cone`, `sphere`, `torus` | No self-crossing torus |
| `extrude` | Composed: `extrude` for each region, `union_all` | Profile limits below |
| `extrude_with` | As `extrude` | Solid, square to the sketch, blind ends (both sides, symmetric, offset start). Not: surface, thin, up to, through all, oblique, faces |
| `revolve`, `revolve_with` | Composed: `revolve` for each region, `union_all` | Solid, full or by angle, symmetric, second angle. Not: surface, thin, up to, faces |
| `screw`, `slab` | Adapter | |
| `sweep_with` | Adapter: `sweep` (lines and arcs in one plane, tangent), `sweep_path` (one spline) | Solid, profile square to the path's start, no control |
| `sweep_with_law` | Adapter: `sweep_path` with `twist` | No scale |
| `loft_with` | Adapter: `loft_through` | Profiles in parallel planes, no end conditions, no points or faces |
| `cylindrical_box` | Adapter: `revolve` | |
| `sweep_solid`, `cut_swept*`, `sweep_sections`, `sweep_auxiliary`, `sweep_chain`, `loft_guided`, `loft_path`, `evolved`, `extrude_faces` | Impossible | |

**Profiles.** Lines, arcs, circles, ellipses (as rational conics, exact) and second-degree Béziers
map exactly. A closed non-rational spline that is a whole loop maps to the protocol's periodic
spline. An open spline among other curves, a rational spline and an offset ellipse have no segment.

### Combining and changing solids

| `Kernel` | How | Limits |
| --- | --- | --- |
| `boolean` | Adapter: `union`, `difference`, `intersection`, or `union_all`, `difference_all` | |
| `subtract_turned`, `joins`, `overlaps` | The trait's defaults, over `boolean` and `affine` | |
| `transform`, `transform_motion`, `scale` | Adapter: `transform` | |
| `transform_affine`, `scale_axes` | Adapter: `affine` | |
| `split` | Adapter: `split` | By a plane only |
| `split_solids`, `compound` | Mirror; the pieces go back by `read_step` | Without `read_step`, only bodies of one solid can be worked on further |
| `fillet`, `fillet_with` | Adapter: `fillet`, `fillet_conic`, `fillet_g2` | Radius, or conic by setback. Not: width, the quintic sections, overflow off, propagation off |
| `fillet_variable` | Adapter: `fillet_radii` (constant laws), `fillet_variable` (one edge, linear) | |
| `fillet_setback`, `fillet_faces`, `full_round` | Adapter | |
| `chamfer`, `chamfer_with`, `chamfer_distances` | Adapter: `chamfer`, `chamfer_two`, `chamfer_distances` | Two distances on one edge at a time; the distance is straight, the same as cadrs's on flat faces |
| `shell`, `shell_with` | Adapter: `shell` | Inward or closed, not outward |
| `draft` | Adapter: `draft` | Flat faces; angle above 0 |
| `offset` | Adapter: `offset` (rounded, outward), `offset_faces` (sharp) | One distance |
| `move_faces`, `delete_faces` | Adapter | |
| `thicken_surfaces` | Adapter: `thicken` | Faces of one solid, to one side |
| `simplify`, `heal`, `split_faces`, `face_tool`, `replace_faces`, `cells`, `dome`, `offset_meshed`, `fillet_variable_smooth`, `fillet_partial`, `fillet_smooth`, `chamfer_variable` | Impossible | |

### Sheets, wires and points

A `Solid` of the protocol is a closed set of points with volume, so it has no sheet or wire bodies.
Impossible: `loft_curves`, `sweep_curves`, `extrude_curves`, `face_blend`, `fill`, `curve_patches`,
`sew_solid`, `sew_sheets`, `mesh_sheet`, `create_wire`, `create_points`, `sweep_body`, `copy_faces`,
`face_from_surface`, `bspline_face`, `wrap_sheet`. So are the features built on them: surfacing,
wrap, published faces, and sheet metal (which folds and thickens sheets).

### Files and queries

| `Kernel` | How |
| --- | --- |
| `import_step`, `import_model*`, `mesh_solid`, `read_body` | The mirror reads; the adapter gets each solid by `read_step` when it is first used |
| `sew_step` | Adapter: `sew` |
| `export_step`, `export_model`, `export_brep`, `write_body` | Mirror |
| `mass_properties` | Adapter: `volume`, `area`, `centroid`, `inertia`, each where offered |
| `classify*`, `boundary_normals`, `curvatures_at`, `plane_section`, `section_area`, `betti_numbers`, `interference` | Adapter where offered, else mirror |
| `faces`, `edges*`, `vertices`, `tessellate*`, `project`, `silhouettes`, `min_distance`, `max_distance`, `ray_hits`, `tangent_chain`, `bounding_box`, `edge_bspline`, `project_curve`, `face_normals_at`, colours and the rest | Mirror (their answers name faces and edges, or are asked too often for a round trip) |

## What the protocol could add

In order of what each would give cadrs:

1. **An open, rational B-spline profile segment.** Without it any sketch with a spline in it fails.
2. **History**: for each face of a result, the input faces or profile segments it came from. It
   would replace the inference above, and name the faces that it can't.
3. **`release`** of one handle, so a long session doesn't grow.
4. **Extrude ends and directions** (up to a face, oblique), or a half-space to cut with.
5. **The settings of issue #169** on the wire (chain angle, overflow, chamfer measure, join).
6. **Sheet and wire bodies.** This is the large one, and would bring most of the second half of the
   trait within reach.

Face and edge ids (`display` already numbers them) would be convenient, but the mirror does without.
