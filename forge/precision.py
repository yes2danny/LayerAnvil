"""Partition inlay artwork into selectable shapes before grouping by filament."""

import hashlib

from .shapes import C, color

# Resolve vector intersections once in a fixed coordinate system. Changing
# print size must not change a component's identity or move edits between eyes.
VECTOR_SPAN = 65
SMALL_AREA_MM2 = 1.0
NOZZLE_RADIUS_MM = 0.2


def rings(section):
    return [path.round(7).tolist() for path in section.to_polygons()]


def component_id(part, vector):
    # A spatial ID survives palette changes, merging a detail into the backing,
    # and edits to unrelated components. Include hole boundaries in the key.
    key = hashlib.sha256(b"vector" if vector else b"trace")
    for path in part.to_polygons():
        key.update(len(path).to_bytes(4, "little"))
        key.update(path.astype("<f8", copy=False).tobytes())
    return key.hexdigest()[:20]


def cleaned(section):
    section = section.offset(-0.10, quality=12).offset(0.08, quality=12).simplify(0.027)
    return C(
        [
            loop
            for part in section.decompose()
            if part.area() > 0.085
            for loop in part.to_polygons()
        ]
    )


def partition(base, profiles, colors, backing, edits, engraving, vector, size):
    """Return exact face partitions and the corresponding 2D editing map."""
    if not isinstance(edits, dict) or any(not isinstance(key, str) for key in edits):
        raise ValueError("Invalid detail colors.")
    backing = backing.lower()
    scale = size / VECTOR_SPAN if vector else 1
    indices = {}
    for i, tint in enumerate(colors):
        indices.setdefault(tint.lower(), []).append(i)
    order = list(indices)
    regions = []
    fixed = []
    changes = {}
    paths = {shade: [] for shade in order}
    # Open strokes touching the outside use the rim. Enclosed details of this
    # very same ink (such as pupils) can be edited independently of the rim.
    edge = C.square((4 * VECTOR_SPAN, 4 * VECTOR_SPAN), center=True) if vector else None
    for i, (section, _) in enumerate(profiles):
        original = colors[i].lower()
        if i == 0 and engraving is not None:
            label = engraving if vector else cleaned(engraving)
            paths[original].extend(label.to_polygons())
            fixed.append({"rings": rings(label), "color": original})
        if vector:
            if i + 1 < len(profiles):
                edge -= section
            elif original == backing:
                section = edge
        else:
            if i + 1 < len(profiles):
                section -= profiles[i + 1][0]
            section = cleaned(section)
        for part in section.decompose():
            if section is edge and part.bounds() == edge.bounds():
                continue
            ident = component_id(part, vector)
            shade = original
            if ident in edits:
                shade = color(edits[ident]).lower()
                changes.setdefault(shade, []).append(ident)
            if scale != 1:
                part = part.scale((scale, scale))
            # A review hint only, never a deletion rule. A long thin stroke
            # may have ample total area yet fit no 0.4 mm bead anywhere.
            area = part.area()
            narrow = part.offset(-NOZZLE_RADIUS_MM, quality=12).is_empty()
            regions.append(
                {
                    "id": ident,
                    "color": shade,
                    "original": original,
                    "area": area,
                    "flagged": area < SMALL_AREA_MM2 or narrow,
                    "narrow": narrow,
                    "rings": rings(part),
                }
            )
            if shade != backing:
                paths.setdefault(shade, []).extend(part.to_polygons())
    if len(edits) != sum(map(len, changes.values())):
        raise ValueError("Detail colors no longer match this artwork. Reset colors.")
    # Combine only once per material. Recompute the backing as the complement,
    # so an erased detail leaves neither a void nor a second overlapping part.
    inks = {}
    remaining = base
    for shade, polygons in paths.items():
        if shade != backing and polygons:
            inks[shade] = C(polygons)
            remaining -= inks[shade]
    inks[backing] = remaining
    if edits and len(inks) > 5:
        raise ValueError("Use up to five colors including the backing.")
    precision = {
        "base": rings(base),
        "backing": backing,
        "regions": regions,
        "fixed": fixed,
        "order": order,
    }
    return inks, indices, changes, precision
