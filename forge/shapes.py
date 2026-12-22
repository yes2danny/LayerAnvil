"""Reusable millimetre primitives. A shape list is a small ordered CAD program."""

import base64
import binascii
import itertools
import math
import re

import manifold3d as m
import numpy as np

from . import stl
from .lettering import GLYPHS

M = m.Manifold
C = m.CrossSection
SHAPES = ("box", "sphere", "cylinder", "cone", "ring", "wedge", "star", "text", "stl")
TEAL = "#279997"
AMBER = "#f39744"
INK = "#243242"
CREAM = "#ffeba9"
CORAL = "#ed6954"


def number(value, low, high, name="Value"):
    if type(value) not in (int, float) or not low <= value <= high:
        raise ValueError(f"{name} must be between {low} and {high}.")
    return value


def color(value):
    if not isinstance(value, str) or not re.fullmatch("#[0-9A-Fa-f]{6}", value):
        raise ValueError("Use a six-digit hex color.")
    return value


def vector(values, low, high):
    if not isinstance(values, (list, tuple)) or len(values) != 3:
        raise ValueError("Expected X, Y and Z values.")
    return tuple(number(v, low, high, "Dimension or position") for v in values)


def decode_stl(data, inspect=False):
    if not isinstance(data, str) or len(data) > 11200000:
        raise ValueError("Choose a closed STL smaller than 8 MB.")
    try:
        blob = base64.b64decode(data, validate=True)
        # The count at byte 80 is little endian for binary STL. ASCII is also accepted.
        if not 84 <= len(blob) <= 8388608:
            raise ValueError("Invalid size")
        obj = stl.load(blob)
        if (
            len(obj.faces) > 160000
            or not stl.check(obj).is_volume
            or not np.all(obj.extents > 0)
        ):
            raise ValueError("Not a solid")
        if inspect:
            return obj.extents.tolist()
        unit = (obj.vertices - obj.bounds.mean(axis=0)) / obj.extents
        return M(
            m.Mesh(
                np.array(unit, dtype=np.float32, order="C"),
                np.array(obj.faces, dtype=np.uint32, order="C"),
            )
        )
    except (
        ValueError,
        RuntimeError,
        TypeError,
        IndexError,
        binascii.Error,
        OverflowError,
    ) as exc:
        raise ValueError(
            "Use a closed, correctly wound STL up to 8 MB and 160,000 triangles."
        ) from exc


def text_profile(text, scale):
    lines = []
    disk = C.circle(0.63, 20)
    for index, letter in enumerate(text):
        for path in GLYPHS.get(letter, "").split():
            pts = [
                disk.translate(
                    (6.2 * (index - (len(text) - 1) / 2) + (int(a) - 2), int(b) - 3)
                )
                for a, b in zip(path[::2], path[1::2])
            ]
            lines.extend((a + b).hull() for a, b in itertools.pairwise(pts))
    return C.batch_boolean(lines, m.OpType.Add).scale((scale, scale))


def primitive(kind, data=None):
    if kind == "text":
        if (
            not isinstance(data, str)
            or not data.strip()
            or len(data) > 14
            or any(c not in GLYPHS and c != " " for c in data)
        ):
            raise ValueError("Use 1–14 letters, spaces or numbers for text.")
        solid = M.extrude(text_profile(data, 1), 1)
        box = np.array(solid.bounding_box()).reshape(2, 3)
        return solid.translate(tuple(-box.mean(axis=0))).scale(
            tuple(1 / (box[1] - box[0]))
        )
    if kind == "sphere":
        return M.sphere(0.5, 48)
    if kind == "cylinder":
        return M.cylinder(1, 0.5, quality=64, center=True)
    if kind == "cone":
        return M.cylinder(1, 0.5, 0, quality=48, center=True)
    if kind == "ring":
        return M.revolve(C.circle(0.1, 24).translate((0.4, 0)), 64).scale((1, 1, 5))
    if kind == "star":
        pts = [
            (math.sin(-i * math.pi / 5) * r, math.cos(i * math.pi / 5) * r)
            for i, r in enumerate([0.5, 0.245] * 5)
        ]
        solid = M.extrude(C(pts), 1)
        box = np.array(solid.bounding_box()).reshape(2, 3)
        return solid.translate(tuple(-box.mean(axis=0))).scale(
            tuple(1 / (box[1] - box[0]))
        )
    if kind == "box":
        return M.cube((1, 1, 1), center=True)
    if kind == "wedge":
        return M.hull_points(
            np.array(
                [
                    (x, y, z)
                    for y in (-0.5, 0.5)
                    for x, z in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5)]
                ]
            )
        )
    if kind == "stl":
        return decode_stl(data)
    raise ValueError("Unknown primitive.")


def shape(name, kind, size, position, paint=TEAL, rotation=(0, 0, 0), cut=False):
    return {
        "name": name,
        "shape": kind,
        "size": list(size),
        "pos": list(position),
        "color": paint,
        "rotation": list(rotation),
        "cut": cut,
    }


class Assembly:
    """Keep face lineage for preview colors. All exports use a single solid."""

    def __init__(self):
        self.paint = {}
        self.solid = M()

    def add(self, solid, paint, cut=False):
        if solid.is_empty() or solid.status() != m.Error.NoError:
            raise ValueError("An operation produced invalid geometry.")
        block = solid.as_original()
        self.paint[block.original_id()] = color(paint)
        if cut and self.solid.is_empty():
            raise ValueError("Start with a solid, then cut a hole.")
        self.solid = self.solid - block if cut else self.solid + block


def assemble(items):
    if not isinstance(items, list) or not 1 <= len(items) <= 64:
        raise ValueError("Use 1–64 shapes.")
    result = Assembly()
    for item in items:
        if (
            not isinstance(item, dict)
            or not isinstance(item.get("name"), str)
            or len(item["name"]) > 48
        ):
            raise ValueError("Invalid shape name.")
        if item.get("shape") not in SHAPES or type(item.get("cut")) is not bool:
            raise ValueError("Invalid shape or operation.")
        part = primitive(item["shape"], item.get("data"))
        part = (
            part.scale(vector(item["size"], 0.2, 220))
            .rotate(vector(item["rotation"], -360, 360))
            .translate(vector(item["pos"], -220, 220))
        )
        result.add(part, item["color"], item["cut"])
    return result
