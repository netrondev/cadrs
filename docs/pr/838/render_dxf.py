"""Draws DXF files side by side: entities coloured by their (effective) ACI colour, numbered
in file order, with the header's units and the layer each entity is on."""
import sys, math
import ezdxf
from ezdxf.colors import aci2rgb
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

UNITS = {1: "inches", 4: "millimetres"}

def color(e, doc):
    c = e.dxf.get("color", 256)
    if c == 256:
        c = doc.layers.get(e.dxf.layer).color
    if c == 7:
        return (0.1, 0.1, 0.1)
    r, g, b = aci2rgb(c)
    return (r / 255, g / 255, b / 255)

def pts(e):
    t = e.dxftype()
    if t == "LINE":
        return [(e.dxf.start.x, e.dxf.start.y), (e.dxf.end.x, e.dxf.end.y)]
    if t in ("ARC", "CIRCLE"):
        c, r = e.dxf.center, e.dxf.radius
        a0, a1 = (e.dxf.start_angle, e.dxf.end_angle) if t == "ARC" else (0, 360)
        if a1 < a0:
            a1 += 360
        n = 48
        return [(c[0] + r * math.cos(math.radians(a0 + (a1 - a0) * k / n)),
                 c[1] + r * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)]
    return []

def main(out, *files):
    fig, axes = plt.subplots(1, len(files), figsize=(7.5 * len(files), 7.5), dpi=110)
    if len(files) == 1:
        axes = [axes]
    for ax, path in zip(axes, files):
        title, path = path.split("=", 1)
        doc = ezdxf.readfile(path)
        msp = doc.modelspace()
        u = doc.header.get("$INSUNITS", 0)
        layers_used = []
        for i, e in enumerate(msp):
            p = pts(e)
            if not p:
                continue
            xs, ys = zip(*p)
            dashed = (e.dxf.get("linetype", "BYLAYER").upper() == "CENTER"
                      or doc.layers.get(e.dxf.layer).dxf.linetype.upper() == "CENTER")
            ax.plot(xs, ys, color=color(e, doc), lw=1.6, ls=(0, (8, 2, 2, 2)) if dashed else "-")
            if e.dxf.layer not in layers_used:
                layers_used.append(e.dxf.layer)
            if e.dxf.layer in ("0", "CUTOUTS", "OUTLINE", "TEAR_SLITS") and i < 40 and not dashed:
                m = ((p[0][0] + p[-1][0]) / 2, (p[0][1] + p[-1][1]) / 2) if len(p) == 2 else p[len(p) // 2]
                ax.annotate(str(i + 1), m, fontsize=7, color="white", ha="center", va="center",
                            bbox=dict(boxstyle="circle,pad=0.15", fc=color(e, doc), lw=0))
        ax.set_aspect("equal")
        ax.grid(True, lw=0.3, alpha=0.5)
        unit = UNITS.get(u, str(u))
        raw = open(path).read().split("\n")
        # The LAYER table's names as written (ezdxf adds Defpoints on load).
        t0 = next(i for i in range(len(raw) - 1) if raw[i].strip() == "2" and raw[i + 1].strip() == "LAYER")
        t1 = next(i for i in range(t0, len(raw)) if raw[i].strip() == "ENDTAB")
        names = [raw[i + 1].strip() for i in range(t0 + 2, t1) if raw[i].strip() == "2"]
        ax.set_title(f"{title}\n\\$INSUNITS {u} ({unit}), \\$MEASUREMENT {doc.header.get('$MEASUREMENT')}"
                     f"\nlayers in the file's table: {', '.join(names)}", fontsize=9)
        ax.set_xlabel(f"x ({unit})")
        ax.set_ylabel(f"y ({unit})")
    fig.suptitle("Numbers: file order of the cut entities (cut-outs first, then the outline)", fontsize=10)
    fig.tight_layout()
    fig.savefig(out)

if __name__ == "__main__":
    main(*sys.argv[1:])
