"""Flat-back projects with the front face toward positive Z."""

import base64

import manifold3d as m
import numpy as np

from .lettering import GLYPHS
from .shapes import CREAM, Assembly, C, M, color, number, text_profile


def rounded(width, depth, r):
    return C.square((width - 2 * r, depth - 2 * r), center=True).offset(r, quality=64)


def keychain(p):
    name = p["text"]
    if (
        not isinstance(name, str)
        or not 1 <= len(name) <= 14
        or not name.strip()
        or any(c not in GLYPHS and c != " " for c in name)
    ):
        raise ValueError("Use 1–14 uppercase letters, spaces or numbers.")
    size = number(p["letter"], 7, 14, "Letter height")
    hole = number(p["hole"], 3, 7, "Hole diameter")
    base = number(p["thickness"], 2, 6, "Thickness")
    if p["style"] not in ("capsule", "outline", "label") or p["detail"] not in (
        "raised",
        "recessed",
    ):
        raise ValueError("Choose a tag shape and lettering style.")
    design = Assembly()
    label = text_profile(name, size / 7.26)
    width = (len(name) * 6.2 - 0.94) * size / 7.26
    depth = size + 9
    length = width + hole + 15
    if length > 210:
        raise ValueError("Use fewer letters or a smaller font to stay within 210 mm.")
    radius = depth / 2 - 0.1 if p["style"] == "capsule" else 3.8
    body = rounded(length, depth, radius)
    x = -length / 2 + 4 + hole / 2
    letters = label.translate(((hole + 5) / 2, 0))
    if p["style"] == "outline":
        # Keep a continuous load path through spaces and isolated strokes.
        body = (
            letters.offset(2.25, quality=24)
            + rounded(length - 6, 5.6, 2.5)
            + C.circle(hole / 2 + 3.4, 64).translate((x, 0))
        )
        body = body.offset(1.1, quality=24).offset(-1.1, quality=24)
    aperture = C.circle(hole / 2, 64).translate((x, 0))
    design.add(M.extrude(body - aperture, base), color(p["color"]))
    raised = p["detail"] == "raised"
    decoration = letters
    if p["style"] == "label":
        decoration += body.offset(-1.15) - body.offset(-2.05)
    design.add(
        M.extrude(decoration, 1.2).translate((0, 0, base - (0.2 if raised else 0.8))),
        CREAM,
        not raised,
    )
    return design


def height_map(p):
    """Sampled watertight heightfield with a flat bottom and matching boundary loops."""
    w = number(p["cols"], 8, 160, "Pixel width")
    h = number(p["rows"], 8, 160, "Pixel height")
    if type(w) != int or type(h) != int or not isinstance(p["pixels"], str):
        raise ValueError("Invalid image grid.")
    raw = base64.b64decode(p["pixels"], validate=True)
    if len(raw) != w * h:
        raise ValueError("Invalid pixel count.")
    values = np.frombuffer(raw, dtype=np.uint8).reshape(h, w)[::-1].astype(float) / 255
    width = number(p["span"], 30, 160, "Long side")
    low = number(p["thickness"], 1.6, 6, "Base")
    high = number(p["height"], 0.6, 8, "Relief height")
    mid = number(p["threshold"], 1, 99, "Threshold") / 100
    if type(p["invert"]) != bool:
        raise ValueError("Invalid invert setting.")
    if not p["invert"]:
        values = 1 - values
    if p["tone"] == "stamp":
        values = (values >= mid).astype(float)
    elif p["tone"] == "steps":
        values = np.round(values * 4) / 4
    elif p["tone"] != "smooth":
        raise ValueError("Choose a relief style.")
    if np.ptp(values) < 0.005:
        raise ValueError(
            "The relief is flat. Change the threshold or choose different artwork."
        )
    pitch = width / (max(w, h) - 1)
    x, y = np.meshgrid(np.arange(w) - (w - 1) / 2, np.arange(h) - (h - 1) / 2)
    roof = np.column_stack(
        (x.ravel() * pitch, y.ravel() * pitch, low + high * values.ravel())
    )
    index = np.arange(w * h).reshape(h, w)
    ring = np.concatenate(
        [index[0, :-1], index[:-1, -1], index[-1, :0:-1], index[:0:-1, 0]]
    )
    foot = roof[ring].copy()
    foot[:, 2] = 0
    a = index[:-1, :-1].ravel()
    b = ring
    c = np.roll(b, -1)
    d = np.arange(len(ring)) + w * h
    e = np.roll(d, -1)
    center = len(roof) + len(foot)
    verts = np.vstack([roof, foot, [0, 0, 0]]).astype(np.float32)
    faces = np.vstack(
        [
            np.column_stack(f)
            for f in [
                (a, a + 1, a + w + 1),
                (a, a + w + 1, a + w),
                (b, d, e),
                (e, c, b),
                (e, d, np.full_like(d, center)),
            ]
        ]
    ).astype(np.uint32)
    model = Assembly()
    model.add(M(m.Mesh(verts, faces)).simplify(0.003), color(p["color"]))
    return model
