"""Convert one arbitrary source into product geometry with millimetre hardware."""

import json
import math

import numpy as np

from .contours import outlines
from .flat import rounded
from .paired import paired_figure
from .sculpt import sculpt
from .shapes import GLYPHS, Assembly, C, M, assemble, color, number, text_profile
from .tracing import trace

PRODUCTS = (
    "keychain",
    "badge",
    "magnet",
    "necklace",
    "stamp",
    "cutter",
    "standee",
    "figure",
)
DARK = "#243344"


def positive(section):
    """Fill gaps inside the backer so face details never punch through."""
    loops = []
    for q in section.to_polygons():
        if np.sum(q[:, 0] * np.roll(q[:, 1], -1) - q[:, 1] * np.roll(q[:, 0], -1)) > 0:
            loops.append(q)
    return C(loops)


def backer(section, rim):
    clean = positive(section.offset(rim, quality=32)).simplify(0.055)
    # Disconnected artwork needs bridges. Round the joins before resorting
    # to a hull for widely separated islands.
    for r in (2, 5, 12):
        if len(clean.decompose()) <= 1:
            break
        clean = positive(clean.offset(r, quality=24).offset(-r, quality=24)).simplify(
            0.05
        )
    if len(clean.decompose()) > 1:
        clean = clean.hull()
    return clean


def disk(x, y, r):
    return C.circle(r, 64).translate((x, y))


def add_loop(base, hole, angle):
    # Locate an actual supporting extremum, even for forked outlines.
    vec = np.array([math.sin(math.radians(angle)), math.cos(math.radians(angle))])
    pts = np.vstack(base.to_polygons())
    p = pts[(pts @ vec).argmax()]
    r = hole / 2
    q = p + vec * (r + 1.3)
    tab = disk(*q, r + 2.4)
    root = disk(*(p - vec * 1.3), r + 1.8)
    return (base + (root + tab).hull()) - disk(*q, r)


def center_loop(base, hole, angle=0):
    """Put a ring along the requested axis through the backing's area centroid."""
    theta = math.radians(angle)
    up = np.array([math.sin(theta), math.cos(theta)])
    side = np.array([up[1], -up[0]])
    loops = base.to_polygons()
    a = np.vstack(loops)
    b = np.vstack([np.roll(loop, -1, axis=0) for loop in loops])
    wedge = a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]
    center = ((a + b) * wedge[:, None]).sum(0) / (3 * wedge.sum())
    r = hole / 2
    # Find the first position where a 1.3 mm buffer around the hole
    # contacts the silhouette while approaching from outside.
    expanded = base.offset(r + 1.3, quality=64)
    ceiling = -math.inf
    for loop in expanded.to_polygons():
        x, y = (loop - center) @ side, (loop - center) @ up
        X, Y = np.roll(x, 1), np.roll(y, 1)
        hit = (x > 0) != (X > 0)
        if hit.any():
            cuts = y[hit] + (Y - y)[hit] * x[hit] / (x - X)[hit]
            ceiling = max(ceiling, cuts.max())
    if not math.isfinite(ceiling):
        raise ValueError("Move the loop to a wider area.")
    q = center + up * ceiling
    # Attach to the actual nearest segment. This can be off-axis for a slope.
    d = b - a
    t = np.sum((q - a) * d, axis=1) / np.maximum(np.sum(d * d, axis=1), 1e-12)
    near = a + d * np.clip(t[:, None], 0, 1)
    p = near[np.argmin(np.linalg.norm(near - q, axis=1))]
    vec = (q - p) / np.linalg.norm(q - p)
    root = disk(*(p - vec * 1.3), r + 1.8)
    tab = disk(*q, r + 2.4)
    outline = positive(base + (root + tab).hull())
    return outline - disk(*q, r)


def inset_pocket(base, diameter):
    possible = base.offset(-diameter / 2 - 1.65, quality=24)
    if possible.is_empty():
        raise ValueError(
            "This magnet will not fit. Reduce its diameter or enlarge the artwork."
        )
    region = max(possible.decompose(), key=lambda x: x.area())
    x, y, u, v = region.bounds()
    center = np.array([(x + u) / 2, (y + v) / 2])
    if (disk(*center, 0.06) - region).is_empty():
        return center
    pts = np.vstack(region.to_polygons())
    return pts[np.argmin(np.linalg.norm(pts - center, axis=1))]


def figure(p):
    source = p["source"]
    if source["kind"] == "art":
        if source.get("surface") and p.get("useSurface", True):
            return paired_figure(p)
        return sculpt(p)
    parts = source["settings"]["items"]
    model = assemble(parts)
    original = model.solid
    b = original.bounding_box()
    if original.is_empty() or b[5] - b[2] < 0.01:
        raise ValueError("Choose a nonempty model.")
    k = p["size"] / (b[5] - b[2])
    model.solid = original.scale((k, k, k))
    model.steps = []
    model.solid = model.solid.rotate((0, 0, p["angle"]))
    return model


def product(p):
    kind = p["product"]
    if kind not in PRODUCTS:
        raise ValueError("Unknown product.")
    source = p["source"]
    if not isinstance(source, dict) or source.get("kind") not in ("builder", "art"):
        raise ValueError("Choose 3D solids or a sampled image.")
    size = number(p["size"], 28, 150, "Design size")
    number(p["angle"], -180, 180, "View angle")
    result = Assembly()
    result.steps = []
    result.layers = []
    if kind == "figure":
        return figure(p)
    rim = number(p["rim"], 1, 6, "Border")
    thickness = number(p["thickness"], 2, 7, "Backing")
    count = p["colors"]
    if type(count) != int or not 1 <= count <= 6:
        raise ValueError("Choose 1–6 colors.")
    smooth = number(p["smooth"], 0.12, 0.9, "Smoothing")
    if kind == "standee" and "standeeSmoothing" in source:
        smooth = max(
            smooth, number(source["standeeSmoothing"], 0.12, 0.9, "Standee smoothing")
        )
    tolerance = number(p["tolerance"], 0, 190, "Tolerance")
    layer = number(p["layer"], 0.4, 1.4, "Color depth")
    overrides = p.get("paints", [])
    if not isinstance(overrides, list) or len(overrides) > 6:
        raise ValueError("Invalid palette.")
    if source["kind"] == "builder" and p.get("trimBase"):
        items = [
            s
            for s in source["settings"]["items"]
            if s["name"].lower()
            not in ("display base", "upper platform", "plinth", "pedestal", "base")
        ]
        if items:
            source = {"kind": "builder", "settings": {"items": items}}
    inlay = p.get("inlay", False) and kind in (
        "keychain",
        "badge",
        "magnet",
        "necklace",
    )
    vector = bool(inlay and source.get("contours") and p.get("useContours", True))
    if vector:
        art, profiles = outlines(source["contours"], size)
    else:
        profiles = trace(
            json.dumps(
                {k: v for k, v in source.items() if k not in ("surface", "contours")},
                sort_keys=True,
            ),
            p["angle"],
            p["background"],
            tolerance,
            count,
            size,
            smooth,
            number(p.get("tilt", 0), -90, 90, "Tilt"),
            inlay and p.get("softEdges", False),
        )
        art = profiles[0][0]
    base = backer(art, rim)
    if p["border"] == "auto":
        # Reuse an existing dark filament where possible.
        colors = [
            color(overrides[i]) if i < len(overrides) and overrides[i] else tint
            for i, (_, tint) in enumerate(profiles)
        ]
        darkest = (
            colors[-1]
            if vector
            else min(colors, key=lambda c: sum(bytes.fromhex(c[1:])))
        )
        paint = (
            darkest
            if (inlay or sum(bytes.fromhex(darkest[1:])) < 245) and len(colors) > 1
            else DARK
        )
    else:
        paint = color(p["border"])
    if kind == "cutter":
        # Wide press flange, stiff middle wall, blunt narrow cutting edge.
        cavity = positive(
            art.offset(0.85, quality=24).offset(-0.85, quality=24)
        ).simplify(0.08)
        if len(cavity.decompose()) > 1:
            cavity = base
        for radius, h in [(4, 2.4), (1.65, 11), (0.86, 15)]:
            wall = cavity.offset(radius, quality=32) - cavity
            result.add(M.extrude(wall, h), paint)
        return result
    if kind == "keychain":
        loop = center_loop if p.get("balance") else add_loop
        base = loop(
            base,
            number(p["hole"], 3, 8, "Hole"),
            number(p["mount"], -180, 180, "Loop angle"),
        )
    if kind == "necklace":
        hole = number(p["hole"], 3, 8, "Hole")
        for angle in (-65, 65):
            base = add_loop(base, hole, angle)
    if kind == "stamp":
        # Stamp the silhouette, internal dividing lines and major detail shapes.
        outline = art - art.offset(-1.15)
        for region, _ in profiles[1:]:
            outline += region - region.offset(-1.1)
        result.add(M.extrude(base.mirror((1, 0)), thickness), paint)
        result.add(
            M.extrude(outline.mirror((1, 0)), 2.2).translate((0, 0, thickness - 0.2)),
            profiles[0][1],
        )
        return result
    title = p.get("label", "").strip().upper()
    if len(title) > 14 or any(c not in GLYPHS and c != " " for c in title):
        raise ValueError("Use up to 14 letters, spaces or digits.")
    x, y, u, _v = base.bounds()
    engraving = None
    if title:
        factor = min(1.6, max(0.72, (u - x - 5) / (len(title) * 6.2)))
        label = text_profile(title, factor)
        w = max(u - x, len(title) * factor * 6.2 + 6)
        z = 7.26 * factor + 6
        loc = ((x + u) / 2, y - z / 2 + 1.8)
        base += rounded(w, z, 2.7).translate(loc)
        engraving = label.translate(loc)

    # Each new slice is a subset of the previous slice. Use a contact
    # overlap for unions, record only the exposed interval for filament swaps.
    def step(region, bottom, top, tint):
        extra = 0.12 if bottom else 0
        solid = M.extrude(region, top - bottom + extra).translate(
            (0, 0, bottom - extra)
        )
        result.add(solid, tint)
        result.layers.append(M.extrude(region, top - bottom).translate((0, 0, bottom)))
        result.steps.append(
            {"from_mm": round(bottom, 3), "to_mm": round(top, 3), "color": tint}
        )

    step(base, 0, thickness, paint)
    if kind == "magnet":
        bore = number(p["magnet"], 4, 18, "Magnet diameter") + 0.35
        depth = number(p["depth"], 1, 5, "Magnet thickness") + 0.2
        if thickness - depth < 1.19:
            raise ValueError(
                "Increase the backing. The pocket needs 1.2 mm of roof above the magnet."
            )
        center = inset_pocket(base, bore)
        tool = M.extrude(disk(*center, bore / 2), depth + 0.4).translate((0, 0, -0.4))
        result.add(tool, paint, True)
        result.layers[0] -= tool
    if inlay:
        # The carrier has a continuous first layer. The last layers are
        # coplanar partitions of its footprint, one region per material.
        result.add(
            M.extrude(base, layer + 0.1).translate((0, 0, thickness - 0.1)), paint
        )
        remaining = base
        inks = {}
        indices = {}
        for i, (region, tint) in enumerate(profiles):
            if i < len(overrides) and overrides[i]:
                tint = color(overrides[i])
            if i == 0 and engraving is not None:
                region += engraving
            if not vector and i + 1 < len(profiles):
                region -= profiles[i + 1][0]
            indices.setdefault(tint.lower(), []).append(i)
            if tint.lower() == paint.lower():
                continue
            if not vector:
                region = (
                    region.offset(-0.10, quality=12)
                    .offset(0.08, quality=12)
                    .simplify(0.027)
                )
                region = C(
                    [
                        loop
                        for part in region.decompose()
                        if part.area() > 0.085
                        for loop in part.to_polygons()
                    ]
                )
            inks[tint.lower()] = inks.get(tint.lower(), C()) + region
            remaining -= region
        inks[paint.lower()] = remaining
        for tint, region in inks.items():
            if region.is_empty():
                continue
            result.layers.append(M.extrude(region, layer).translate((0, 0, thickness)))
            result.steps.append(
                {
                    "from_mm": thickness,
                    "to_mm": round(thickness + layer, 3),
                    "color": tint,
                    "inks": indices.get(tint, []),
                    "backing": tint == paint.lower(),
                }
            )
        if p.get("undercoat") and kind != "magnet":
            # Keep the light material completely internal, including at the bore.
            # One buried part adds opacity without another full multicolor band.
            tint = max(inks, key=lambda value: sum(bytes.fromhex(value[1:])))
            # Do not put a light sheet beneath the outline or a color seam.
            # Inset each fill separately and leave the carrier below narrow tips.
            patches = C()
            for shade, region in inks.items():
                if shade != paint.lower():
                    patches += region.offset(-1.15, quality=24).offset(0.30, quality=24)
            core = (patches ^ base.offset(-1.45, quality=32)).simplify(0.025)
            core = C(
                [
                    ring
                    for part in core.decompose()
                    if part.area() > 3
                    for ring in part.to_polygons()
                ]
            )
            if tint == paint.lower() or core.is_empty():
                raise ValueError(
                    "The undercoat needs a light face color and wider filled regions."
                )
            insert = M.extrude(core, 0.4).translate((0, 0, thickness - 0.4))
            result.layers[0] -= insert
            result.layers.append(insert)
            result.steps.append(
                {
                    "from_mm": round(thickness - 0.4, 3),
                    "to_mm": thickness,
                    "color": tint,
                    "internal": True,
                }
            )
        result.contours = vector
        result.inlay = True
        return result
    for i, (region, tint) in enumerate(profiles):
        if i < len(overrides) and overrides[i]:
            tint = color(overrides[i])
        if i == 0 and engraving is not None:
            region += engraving
        step(region, thickness + i * layer, thickness + (i + 1) * layer, tint)
    if kind == "standee":
        # Upright on a printed foot with a full-width sill. Anchor even
        # pointed silhouettes by sinking the lower edge into the sill.
        a, b, c, d = base.bounds()
        depth = max(19, (d - b) * 0.37)
        foot = rounded(c - a + 6, depth, 4)
        # Resolve the horizontal unions before changing the working plane.
        result.solid.num_tri()
        body = result.solid.translate((-(a + c) / 2, -b + 1, -thickness / 2)).rotate(
            (90, 0, 0)
        )
        result.solid = body
        result.add(M.extrude(foot, 4), paint)
        result.steps = []
        result.layers = []
    return result


def defaults(source, kind="keychain"):
    return {
        "source": source,
        "product": kind,
        "size": 65,
        "angle": 0,
        "tilt": 0,
        "puff": 38,
        "useSurface": True,
        "softEdges": False,
        "useContours": True,
        "balance": bool(source and source.get("balance")),
        "undercoat": bool(source and source.get("undercoat")),
        "fineWalls": bool(source and source.get("fineWalls")),
        "inlay": bool(source and source.get("inlay")),
        "emboss": 1.2,
        "resin": "#e9ac6a",
        "colors": 4,
        "smooth": 0.25,
        "background": "auto",
        "tolerance": 35,
        "rim": 2,
        "thickness": 4,
        "layer": 0.6,
        "border": "auto",
        "paints": [],
        "label": "",
        "hole": 5,
        "mount": 0,
        "magnet": 8,
        "depth": 2,
        "trimBase": True,
    }
