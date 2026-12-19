# Product packages (`.cadrs-product`)

A product package publishes one configured Part Studio or Assembly for a CPQ (configure, price,
quote) tool. The CPQ side reads it without CADrs: a ZIP holding JSON, the model and a picture.
The document menu's **Publish product package…** writes it
(`crates/cadrs_core/src/product_package.rs`). sloworks/cadrs-cpq `docs/package-format.md` is
the reader's side.

## Contents

| Entry | What it is |
|---|---|
| `product.json` | The manifest below. |
| `model.cadrs` | The whole document as a native `.cadrs` package (Export document… writes the same). |
| `preview.png` | The document's thumbnail, when it has one. |
| `combinations/<key>/model.glb` | Each pre-built combination's model: a node per solid part (the studio's own and its instances') in its colour, metres, +Y up. Each node's `extras.partId` is the part's id, the same in every combination. |
| `combinations/<key>/bom.json` | The same combination's BOM in the shape of MCP `get_bom`, which the CPQ prices by: `properties`, `parts` (by `extras.partId`, with each part's text properties such as Price code for CPQ) `rows` (`quantity`, `parts`, `cells` by column label) and `explode` (its exploded view's moves, for the CPQ page's Explode button). |

## `product.json`, version 1

```json
{
  "format": "cadrs-product",
  "version": 1,
  "name": "Table",
  "generator": "CADrs 0.1.0",
  "document": { "id": "3f2a…", "name": "Tables" },
  "studio": { "id": "9b1c…", "name": "Table" },
  "inputs": [
    { "id": "a1…", "name": "Top", "type": "list",
      "options": [ { "id": "r1…", "name": "Oak" }, { "id": "r2…", "name": "Glass" } ],
      "default": "r1…" },
    { "id": "a2…", "name": "Length", "type": "value", "unit": "mm", "default": 1200.0,
      "limits": { "min": 800.0, "max": 2400.0, "allowed": [] } },
    { "id": "a3…", "name": "Legs", "type": "value", "unit": "", "default": 4.0,
      "limits": { "min": 3.0, "max": 6.0, "allowed": [], "whole": true }, "step": 1.0 },
    { "id": "a4…", "name": "Shelf", "type": "checkbox", "default": true }
  ],
  "rules": [
    { "name": "Glass legs", "enabled": true, "text": "if Top = Glass then Legs: 4; 6",
      "when": { "input": "a1…", "op": "=", "value": "r2…" },
      "then": { "restrict": "a3…", "min": null, "max": null, "allowed": [4.0, 6.0] } }
  ],
  "explode": [ { "parts": ["7c…"], "order": 1, "direction": [0.0, 1.0, 0.0], "distance": 0.1 } ],
  "combinations": [
    { "key": "c001",
      "values": { "a1…": "r1…", "a2…": 1200.0, "a3…": 4.0, "a4…": false },
      "model": "combinations/c001/model.glb",
      "bom": [ { "name": "Top", "parts": ["5d…-0"], "part_number": "T-100", "description": null,
                 "material": "Oak", "appearance": "#9B6B3D", "volume": 14400000.0, "mass": 9.5 } ],
      "parts": { "5d…-0": { "name": "Top", "partNumber": "T-100", "material": "Oak",
                            "appearance": "#9B6B3D", "mass": 9.5, "volume": 14400000.0,
                            "properties": { "Part number": "T-100", "Price code for CPQ": "TOP-Oak",
                                            "Area m²": "1.44", "Length m": "1.6" } } },
      "explode": [ … ] }
  ]
}
```

- `inputs` are the configuration inputs in the Configuration panel's order. Their ids stay the
  same when the product is published again, so a CPQ can keep prices and saved quotes keyed on
  them.
- `type` is `list` (one of `options`, `default` is an option's id), `checkbox` or `value`.
- A `value`'s `unit` is `mm`, `deg`, or empty for a plain number. `limits` are the input's
  (Properties of the input): `min` and `max` are `null` for no limit, ends included; a non-empty
  `allowed` is the only values accepted; `whole` (left out when false) takes whole numbers only,
  and then `step` is 1.
- `rules` are the configuration's rules in order. `when` (left out: always) compares an input,
  by id, with `op` (`=` `!=` `<` `<=` `>` `>=`) and a `value`: an option id, `true`/`false`, or a
  number in mm or degrees. `then` restricts the input `restrict`: a Value to `min`..`max` and/or
  `allowed`, a List to the `allowed` option ids. `text` is the rule as typed in CADrs. A
  combination breaks a rule when its `when` holds and its value is outside `then`.
- `combinations` lists every combination the rules allow, built when the package is published:
  each List option, both Checkbox states, and a Value's `allowed` values, each whole number of a
  whole-number range, or its default alone. `values` gives each input's value by input id.
  More than 200 combinations publishes none, and `combinations` is empty.
- Each part's `properties` carry "Area m²" (its largest flat face: faces in one plane facing one
  way added up, holes left out) and "Length m" (its longest side) for the CPQ's per-m² and
  per-metre prices, measured per combination; a typed property of the same name wins.
- A combination's `bom` lists its solid parts, its instances' included: `volume` in mm³, `mass`
  in kg (`null` without a material), `material` and `appearance` as that combination shows them
  (a Material or Appearance column's value, else the part's), `parts` its GLB node ids.
  `appearance` is `#RRGGBB`, with ` 50%` when not opaque.
- A combination's `parts` holds each part by node id: the row's fields and every text property
  set (`properties`, by label), combined values (`TOP-{Material}`) read for that combination.
- `explode` is the studio's first exploded view as steps on the GLB's nodes: each step moves
  `parts` along `direction` (a unit vector) by `distance` (m), or turns them by `rotate`
  (`point` in m, `axis`, `angle` in radians), all in the GLB's frame (+Y up). Steps play in
  `order`, each from where the earlier left its parts. A combination has its own; the
  top-level one is the first combination's.
- `floor` (on a combination and in its `bom.json`) is where the studio's plane named
  `cpq-floor-plane` (any case) lies, as sloworks/cadrs-cpq `docs/package-format.md` "Floor plane
  (room mode)" reads it: `name` (as written), `origin` (m), `normal` (unit, from the floor into
  the product), `xAxis` (the plane's x, the product's 0° in the room), all in the GLB's frame
  (+Y up). Without the plane it is left out (the CPQ stands the model on its box's lowest
  point), and Publish product package warns, in the dialog and after publishing.
- A reader refuses a `version` above the one it knows. Fields added later are optional, so a
  version 1 reader ignores what it does not know.
