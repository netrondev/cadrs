#!/usr/bin/env python3
"""Write the statement-only challenge files from the proof library.

There is one challenge for each file of the library. It imports Mathlib alone, restates the
definitions of the library files that file builds on, and then walks the file itself: every
definition whole, and every public theorem with its proof left out. `lake comparator` then
judges the library's proofs against it. The statements are copied from the library's source
so the two cannot drift apart by hand; the checker, not this script, is what establishes
that they agree.

    tools/make_challenges.py           write the challenges, the notes and the catalogue
    tools/make_challenges.py --check   write nothing; fail if any of them is out of date
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

AXIOMS = ["propext", "Quot.sound", "Classical.choice"]

# The library's files in the order of the notes, each with a title and what it covers.
FILES = [
    ("BRep/Boolean.lean", "Booleans",
     "Union, intersection and difference of closed solids in any topological space: which "
     "points of the operands' boundaries are on the result's boundary, the rule that one "
     "point settles a connected piece of a face, that the results are solids, the "
     "regularized intersection, and what is kept where a face of one lies on a face of "
     "the other."),
    ("BRep/Family.lean", "The union of a family of solids",
     "The setting every operation shares: a function on space times a set of parameters, "
     "whose members are the solids where it is zero or less. The union, its buried points "
     "and its shell; with a compact set of parameters and joint continuity the union is "
     "closed and its boundary lies on the shell."),
    ("BRep/Trim.lean", "The trim of a compact family",
     "A sheet leaves the boundary only across a crease or a fold; a connected piece clear "
     "of both is decided whole, by one of its points or by a witness beside it; a crease is "
     "locally a Boolean union; the union is a solid."),
    ("BRep/Finite.lean", "Booleans as finite families",
     "A Boolean union is the union of a family over finitely many parameters, so the "
     "family's theorems apply to it."),
    ("BRep/Contact.lean", "The contact conditions of a sweep",
     "A sweep over the instants [0, 1] given by a function differentiable in time: the "
     "contact condition to first and second order, with its one-sided forms at the two "
     "ends, and the proof that every point of the sweep's boundary meets it. The crossing, "
     "fold and rim sets."),
    ("BRep/SweepTrim.lean", "The trim of a smooth sweep",
     "For a sweep given by one function, smooth in space and time: the conditions under "
     "which a contact has not folded and a sheet has an outside, and the trim by "
     "witnesses, by one point of each piece, and by one probe."),
    ("BRep/Certificate.lean", "Finite certificates",
     "How finitely many evaluations settle the trim's tests of a point, given a bound on "
     "how fast the solid's distance changes in time and in space."),
    ("BRep/Motion.lean", "The sweep of a solid by a motion",
     "The sweep by any continuous motion: it is closed, it is a solid, its boundary is "
     "swept by the solid's boundary, and on it the solid's normal is square to the "
     "velocity (the lead is zero), with the one-sided conditions at the two ends."),
    ("BRep/Extrude.lean", "Extrusion",
     "A solid drawn along a straight line: the Minkowski sum with a segment, the side and "
     "cap conditions, and for a flat region the prism's boundary and volume, between any "
     "two heights and along any direction off the base plane."),
    ("BRep/Revolve.lean", "Revolution",
     "A solid turned about an axis: membership by turning back, the side condition, the "
     "full and the partial turn of a flat profile, and the boundary of each solid of "
     "revolution in terms of its profile, the axis and the two caps included."),
    ("BRep/Parametric.lean", "Faces and bodies swept as images",
     "The boundary of the image of a compact set lies in the image of its boundary and of "
     "the points with no invertible derivative. For a B-rep given by faces this yields the "
     "candidate sheets: the faces at the two ends, the swept edges, and each face's "
     "envelope, which lies where the velocity is along the face."),
    ("BRep/Sheet.lean", "The trim by sheets",
     "A solid, closed and the closure of its interior, whose boundary lies on a known set "
     "of candidate surfaces. Where the candidates are a single two-sided sheet the "
     "boundary takes all of it or none, and it takes it exactly when one of two probes "
     "across the sheet is in the solid. Cutting the candidates where they are not a "
     "single sheet therefore leaves pieces that are kept or dropped whole. No derivative "
     "of the solid is used, so it may have edges and corners. The same for the three "
     "Booleans. A chart, a graph and a regular patch are shown to be sheets, with their "
     "windows."),
    ("BRep/Regular.lean", "The trim in a kernel's terms",
     "The sheet condition reduced to what can be checked on a surface: an equation whose "
     "gradient is not zero, or a patch whose derivative is one to one, with no other "
     "candidate through the point. The keep test of a piece as two probes a small step to "
     "either side. The trim of candidates given by equations, and of an arrangement of "
     "patches. When the cuts hide no boundary. A sweep is a solid; so is the image of a region under a regular map. The parity rule "
     "in terms of the count."),
    ("BRep/Assemble.lean", "The boundary representation",
     "What a boundary representation is: finitely many faces, each a regular surface over a "
     "connected open region, bordered by the edges, apart from the others, with an outward "
     "side. The trim of an arrangement gives one. Cuts of no area hide no boundary. How "
     "long a probe's step may be. The sweep of a solid, from its faces and its motion."),
    ("BRep/Envelope.lean", "The envelope as patches",
     "The zeros of a regular equation are a smooth patch; a compact part of a moving "
     "face's envelope is held by finitely many, each regular where the contact does not "
     "fold; the envelope's equation as a determinant."),
    ("BRep/Cuts.lean", "The least cut set",
     "The cut set of any finite family of smooth patches, by definition: it makes them an "
     "arrangement, it is closed, and it is the least that does. A crossing at an angle "
     "takes no area from either patch, so the cuts take none where the borders, the "
     "singular points and the tangential contacts do not."),
    ("BRep/Merge.lean", "Patches that lie on one another",
     "Each patch cut back to what no earlier one covers. No point is lost, and merged "
     "patches touch without crossing at an angle only in sets of no area, where the "
     "overlaps have null borders."),
    ("BRep/General.lean", "The general trim",
     "From any finite family of smooth patches that holds a solid's boundary to a boundary "
     "representation, with the cuts and the regions given by definition and each region "
     "kept by two probes. The three Booleans at once. For the sweep of a solid with smooth faces the patches are "
     "constructed from the faces and the motion."),
    ("BRep/Count.lean", "The count",
     "With time divided into spans, in how many of them the body holds a point. Zero is "
     "outside; across one span's sheet the count changes by one; clear of every sheet it "
     "does not change."),
    ("BRep/Search.lean", "The search and its shortcuts",
     "Subdivision that loses nothing: every point of a cell that is not proved clear is in "
     "a cell that is returned. Balls proved outside the sweep or inside it from one "
     "evaluation; pairs of pieces proved apart; a patch proved to pass no point twice."),
    ("BRep/Walk.lean", "The walk through time",
     "Whether the solid ever holds a point, decided by steps through the motion's time "
     "whose length a bound on the distance's rate of change allows. The walk ends, and "
     "each of its answers is right."),
    ("BRep/Prune.lean", "What may be skipped",
     "The largest ball and the longest stride that one evaluation settles, a stand-in "
     "distance with a known error, and that pruning more never changes the search's "
     "answer."),
    ("BRep/Exec/Boxes.lean", "Runs: subdivision over the rationals",
     "The search as a program over boxes with rational corners, with the proofs that it "
     "returns every box that holds a marked point and nothing else."),
    ("BRep/Exec/About.lean", "Runs: the count about a cut",
     "The counts of the pieces about a cut from the count of one of them, and their spread "
     "across the pieces of a body, as programs over the integers, proved sound."),
    ("BRep/Exec/Spans.lean", "Runs: the spans of time that hold a point",
     "The walk as a program over any ordered field, counting the stretches of time in "
     "which the solid holds a point; over the rationals it gives the answer over the reals."),
    ("BRep/Exec/Slide.lean", "Runs: a point against an extrusion",
     "An exact test, in rational arithmetic, of whether the extrusion of a convex body "
     "given by its faces holds a point. Proved equal to membership in the extrusion."),
    ("BRep/Example.lean", "A worked trim on the line",
     "An interval of the line that goes out and comes part of the way back. Three "
     "candidates, one dropped. The trim by witnesses and the trim of a smooth sweep each "
     "give the boundary that a direct computation gives."),
    ("BRep/Corner.lean", "A worked Boolean with a crease",
     "The union of two half-planes in the plane. Four half-lines are the pieces and the "
     "origin is the cut; the trim of regular pieces keeps two, and the trim by equations, "
     "deciding each half-line by two probes, keeps the same two."),
    ("BRep/Push.lean", "A worked sweep of a solid with corners",
     "The unit square pushed half its width in the plane. The candidates are derived "
     "from its four edges by the theorem on swept faces, cut at the eight points where "
     "they meet, and trimmed by sheets, each piece decided by two probes: eight of ten "
     "pieces are kept, and the two dropped are the edges left inside the sweep. A direct "
     "computation of the boundary agrees."),
    ("BRep/Capsule.lean", "A worked sweep in space, with curved faces",
     "The unit ball pushed one unit along a line, in space of three dimensions or more. "
     "The contact conditions give the two spheres and the tube; three circles cut them "
     "into seven pieces; two probes decide each; three are kept. The whole boundary "
     "follows, the cut circles sorted by whether kept pieces come up to them."),
    ("BRep/Orbit.lean", "A worked sweep in the plane, with a turn",
     "The unit disc carried half way round a point inside it. The contact condition to "
     "second order leaves out the arc that the near side draws; the two circles and the "
     "outer arc are cut at four points into seven arcs; two probes decide each; three are "
     "kept, and their closure is the whole boundary. The boundary representation, three "
     "faces, from the candidates and the probes alone."),
    ("BRep/Turn.lean", "A worked sweep in space of a turning box",
     "A box turned a full circle about an axis beside it. Its flat faces draw cylinders as "
     "envelopes, its upright edges draw two more, its top and bottom slide along "
     "themselves. Ten patches, each decided by two probes a certified step away; eight "
     "faces are the boundary representation. The general trim applies and gives one too."),
    ("BRep/Swallow.lean", "A worked sweep whose envelope folds and crosses itself",
     "A half-plane moved rigidly so that its edge touches a curve with two cusps and one "
     "self-crossing. The cuts are found from their equations; of six pieces the two flaps "
     "past the crossing are dropped; the closure of the other four is the whole boundary."),
    ("BRep/Arcs.lean", "The edges are arcs",
     "Near a crossing at an angle the crossings of two regular patches are a smooth arc; "
     "finitely many arcs hold a compact set of them, and the same for the folds of an "
     "envelope."),
    ("BRep/Solids.lean", "The boundary representations of a prism and a turn",
     "A profile bounded by finitely many smooth arcs, drawn up or turned: its caps and one "
     "face for each arc are a boundary representation."),
    ("BRep/Parity.lean", "The pieces about an edge",
     "How many of the pieces about an edge are boundary is always even, and the last "
     "undecided one follows from the others without a measurement."),
    ("BRep/Clear.lean", "A sheet that could not be made",
     "A sheet spoils the parity about an edge only where it passes the point asked at; a "
     "moving face that stays farther off than a radius has no contact within it."),
    ("BRep/Layers.lean", "Where two layers of one sheet come together",
     "A sheet's crossing with itself ends inside the sheet only where its two tangents are "
     "parallel: the end solves an equation."),
    ("BRep/Near.lean", "Two faces' contacts along an almost smooth edge",
     "How far apart the contacts of two faces that meet at a hair of an angle can lie."),
    ("BRep/Fold.lean", "A fold taken out of a shell",
     "A strip that runs back over a part of a sheet is taken out with that part: the shell "
     "stays closed, and no point moves more than twice the strip's depth."),
    ("BRep/Shared.lean", "Two cuts that lie along each other",
     "One of two cuts between the same nodes may stand for both."),
    ("BRep/Back.lean", "The sweep run backwards",
     "A sweep is the same set whichever way time runs, and a spline moves no farther than "
     "its control points do."),
    ("BRep/Refit.lean", "A surface on fewer knots",
     "How far a surface moves when it is put on fewer knots one way and then the other."),
    ("BRep/Over.lean", "A surface on fewer points over its face",
     "How far a face moves when its surface is fitted over the face alone."),
    ("BRep/Knots.lean", "Rounded knots",
     "How far a B-spline moves when its knots are rounded."),
    ("BRep/Cover.lean", "A face shown to be boundary from finitely many points",
     "A point of a face looked at one way out and one way in speaks for the points about it."),
    ("BRep/Ray.lean", "A line against a spline patch",
     "When a rectangle of a spline patch holds no point of a line, and when at most one, "
     "told from the control points."),
    ("BRep/Tip.lean", "Which side of a hole's tip a cut leaves by",
     "A cut through a hole's lowest point leaves by the nearer of the hole's two sides."),
    ("BRep/Exec/Alone.lean", "Runs: a walk that may stop early",
     "A walk that has found a second turn may stop: the answer is the same."),
    ("BRep/Exec/Rides.lean", "Runs: a walk with less patience",
     "A walk that gives up sooner answers the same wherever it answers."),
]

# The main results, in the order of the manuscript; the rest of the library supports them.
MAIN = ["BRep." + name for name in """
    frontier_swept_subset_shell trim_regular trim_correct
    frontier_union_diff_common union_kept_pieces inter_kept_pieces diff_kept_pieces
    closure_interior_union frontier_prism frontier_oblique_prism volume_prism
    frontier_revolve_meridian_full frontier_revolve_meridian
    frontier_sweptI_subset_contactSet trim_sweptI_smooth frontier_sweep_faces
    closure_interior_sweep trim_sweep_sheets_probes probe_decided
    Arrangement.isBRep_steps frontier_subset_closure_sdiff_of_null
    exists_finite_envelope_patches measure_crossing_eq_zero measure_tangentialOf_merged
    solid_isBRep_merged boolean_isBRep faceAt_mem_keptFaces_iff_step sweepSheets_subset
    exists_envelope_charts sweep_isBRep sweep_isBRep_general
    """.split()]
# The worked cases among them. Each is checked by its own file's challenge: the names Lean
# gives to the small proofs inside a definition depend on the files it has seen, so cases
# that do not import one another cannot share a challenge.
CASES = ["BRep." + name for name in """
    Capsule.frontier_eq Orbit.isBRep Turn.isBRep Turn.isBRep_general Swallow.frontier_eq
    """.split()]

HEAD = re.compile(
    r"\s*((?:private |protected |noncomputable )*)"
    r"(theorem|lemma|def|abbrev|structure|inductive|instance)\s+(\S+)")
PREFIX = re.compile(r"(omit [^\n]* in|open [^\n]* in|set_option [^\n]* in|@\[[^\]]*\])\s*")
STRUCTURAL = re.compile(r"(variable|section|end|open|namespace|universe)\b")


def declaration(block):
    """The declaration a block of source holds: (modifiers, kind, name, where it starts)."""
    rest = block
    while True:
        rest = rest.lstrip("\n")
        if rest.startswith("/-"):
            rest = rest[rest.index("-/") + 2:]
            continue
        m = PREFIX.match(rest)
        if m:
            rest = rest[m.end():]
            continue
        break
    m = HEAD.match(rest)
    if not m:
        return None
    return m.group(1), m.group(2), m.group(3), len(block) - len(rest)


def statement(block, start):
    """A theorem up to its proof: the text before the first `:=`, `where` that ends a
    line, or case of a proof by cases, outside every bracket."""
    depth = 0
    for i in range(start, len(block)):
        ch = block[i]
        if ch in "([{⟨":
            depth += 1
        elif ch in ")]}⟩":
            depth -= 1
        elif depth == 0 and (block.startswith(":=", i) or block.startswith(" where\n", i)
                             or block.startswith("\n  | ", i)):
            return block[:i].rstrip() + " := by\n  sorry"
    raise ValueError(block)


def walk(path, theorems):
    """A library file as challenge text: its sections, variables and definitions as they
    stand, and each public theorem that is asked for with its proof left out: all of them, none,
    or those whose full names are in the set `theorems`. Returns the lines and
    the full names of the theorems."""
    lines, names, stack = [], [], []
    # Comments that are not a declaration's own go; they may hold blank lines.
    text = re.sub(r"/-(?!-)(?:.|\n)*?-/", "", (ROOT / path).read_text())
    for block in re.split(r"\n[ \t]*\n", text):
        block = block.strip("\n")
        if not block or block[0] in " \t":
            continue
        found = declaration(block)
        if found:
            mods, kind, name, start = found
            if "private" in mods:
                continue
            if kind in ("theorem", "lemma"):
                full = ".".join(["BRep"] + [n for k, n in stack if k == "ns"] + [name])
                if theorems is True or (theorems and full in theorems):
                    lines += [statement(block, start), ""]
                    names.append(full)
            else:
                lines += [block, ""]
            continue
        if not STRUCTURAL.match(block):
            continue
        for line in block.split("\n"):
            word, _, arg = line.partition(" ")
            arg = arg.strip()
            if word == "namespace":
                if arg == "BRep":
                    stack.append(("root", arg))
                    continue
                inner = arg[len("BRep."):] if arg.startswith("BRep.") else arg
                stack.append(("ns", inner))
                line = f"namespace {inner}"
            elif word == "section":
                stack.append(("section", arg))
            elif word == "end":
                kind, inner = stack.pop()
                if kind == "root":
                    continue
                line = f"end {inner}".rstrip()
            lines.append(line)
        lines.append("")
    assert not stack, (path, stack)
    return lines, names


def imports(path, seen):
    """The library files a file builds on, each after the files it builds on itself."""
    for m in re.finditer(r"^import BRep\.(\S+)", (ROOT / path).read_text(), re.M):
        dep = "BRep/" + m.group(1).replace(".", "/") + ".lean"
        if dep not in seen:
            imports(dep, seen)
            seen.append(dep)
    return seen


def challenge_name(path):
    return path[len("BRep/"):-len(".lean")].replace("/", "")


def build():
    """Every file this script writes, by its path under lean/."""
    out, catalogue, counts = {}, [], []
    for path, title, scope in FILES:
        name = challenge_name(path)
        lines = ["import Mathlib", "", f"/-! {title}: the statements of `{path}`. -/", "",
                 "namespace BRep", ""]
        for dep in imports(path, []):
            # A section of its own, so that its variables and opens end with it.
            lines += [f"/-! The definitions of `{dep}`. -/", "", "section", ""]
            lines += walk(dep, theorems=False)[0] + ["end", ""]
        lines += [f"/-! The statements of `{path}`. -/", ""]
        body, names = walk(path, theorems=True)
        lines += body + ["end BRep", ""]
        out[f"ComparatorChallenges/{name}.lean"] = "\n".join(lines)
        config = {
            "challenge_module": f"ComparatorChallenges.{name}",
            "solution_module": path[:-len(".lean")].replace("/", "."),
            "theorem_names": names,
            "definition_names": [],
            "permitted_axioms": AXIOMS,
        }
        out[f"ComparatorChallenges/{name}.json"] = json.dumps(config, indent=2) + "\n"
        catalogue += [(n, path, f"ComparatorChallenges/{name}.json") for n in names]
        counts.append((name, title, scope, path, names))

    # One more challenge with the general main results alone, for a reader who wants only those.
    lines = ["import Mathlib", "", "/-! The main results, from every file of the library. -/", "",
             "namespace BRep", ""]
    order, main = [], []
    for path, _, _ in FILES:
        if walk(path, theorems=set(MAIN))[1]:
            order += [dep for dep in imports(path, []) + [path] if dep not in order]
    for path in order:
        lines += [f"/-! From `{path}`. -/", "", "section", ""]
        body, names = walk(path, theorems=set(MAIN))
        lines += body + ["end", ""]
        main += names
    assert sorted(main) == sorted(MAIN), sorted(set(MAIN) ^ set(main))
    out["ComparatorChallenges/Main.lean"] = "\n".join(lines + ["end BRep", ""])
    out["ComparatorChallenges/Main.json"] = json.dumps({
        "challenge_module": "ComparatorChallenges.Main",
        "solution_module": "BRep",
        "theorem_names": main,
        "definition_names": [],
        "permitted_axioms": AXIOMS,
    }, indent=2) + "\n"

    total = sum(len(names) for *_, names in counts)
    index = ["# Notes by file", "",
             "One note per file of the library: what it covers, and the statements that",
             "Lean's `comparator` checks, which are all of the file's public theorems.",
             "Written by `tools/make_challenges.py`.", "",
             "| Note | File | Covers | Theorems |", "|---|---|---|---|"]
    for n, (name, title, scope, path, names) in enumerate(counts, start=1):
        note = [f"# {n:03d}. {title}", "", "## Scope", "", scope, "", "## Comparator links", "",
                f"Library file `{path}`; challenge `ComparatorChallenges/{name}.lean`, "
                f"configuration `ComparatorChallenges/{name}.json`.", "",
                "| Declaration |", "|---|"]
        note += [f"| `{d}` |" for d in names]
        note += ["", "Check it, from `lean/`:", "", "```sh",
                 f"lake comparator --config ComparatorChallenges/{name}.json", "```", ""]
        out[f"docs/{n:03d}.md"] = "\n".join(note)
        index.append(f"| [{n:03d}]({n:03d}.md) | `{path}` | {title} | {len(names)} |")
    index += ["", f"Total: {total} theorems.", ""]
    out["docs/README.md"] = "\n".join(index)

    yaml = [
        "# Catalogue of the formalized results. Paths are relative to lean/.",
        "# Written by tools/make_challenges.py; do not edit by hand.",
        'version: "v0.5"',
        "",
        "project:",
        '  name: "Exact B-rep algorithms in Lean"',
        '  description: "Lean proofs of the mathematics under exact B-rep operations: '
        'Booleans, extrusion, revolution, and the trim of a general sweep."',
        "",
        "sources:",
        '  - title: "The exact trim of a swept solid"',
        "    id: papers/exact-trim.md",
        "    type: article",
        "",
        "status:",
        '  scope: "The main results first: the general ones, all checked by the one challenge Main, '
        'and the worked cases; then every '
        'other public theorem of the library, with the challenge of its own file."',
        "  main_results:",
    ]
    where = {decl: (path, cfg) for decl, path, cfg in catalogue}
    for decl in MAIN + CASES:
        cfg = "ComparatorChallenges/Main.json" if decl in MAIN else where[decl][1]
        yaml += [f"    - comparator_config: {cfg}", f"      declaration: {decl}",
                 f"      file: {where[decl][0]}", ""]
    yaml.append("  supporting_results:")
    for decl, path, cfg in catalogue:
        if decl not in MAIN + CASES:
            yaml += [f"    - comparator_config: {cfg}", f"      declaration: {decl}",
                     f"      file: {path}", ""]
    out["formalization.yaml"] = "\n".join(yaml)
    return out, counts, total


def main():
    out, counts, total = build()
    listed = {path for path, _, _ in FILES}
    on_disk = {str(p.relative_to(ROOT)) for p in (ROOT / "BRep").rglob("*.lean")}
    assert listed == on_disk, f"files not listed or missing: {sorted(listed ^ on_disk)}"
    stale = [p for p in (ROOT / "ComparatorChallenges").glob("*")
             if p.suffix in (".lean", ".json")]
    stale += list((ROOT / "docs").glob("*.md"))
    stale = [p for p in stale if str(p.relative_to(ROOT)) not in out]
    if "--check" in sys.argv:
        bad = [rel for rel, text in out.items()
               if not (ROOT / rel).exists() or (ROOT / rel).read_text() != text]
        bad += [str(p.relative_to(ROOT)) for p in stale]
        if bad:
            print("out of date (run tools/make_challenges.py):", *sorted(bad), sep="\n  ")
            sys.exit(1)
        print(f"challenges in step with the library: {len(counts)} files, {total} theorems")
        return
    for p in stale:
        p.unlink()
    (ROOT / "docs").mkdir(exist_ok=True)
    for rel, text in out.items():
        (ROOT / rel).write_text(text)
    for name, _, _, _, names in counts:
        print(f"{name}: {len(names)} theorems")
    print(f"total: {total}")


if __name__ == "__main__":
    main()
