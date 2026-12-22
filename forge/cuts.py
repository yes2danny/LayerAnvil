"""Planar cuts on the original solid. All output meshes are in millimetres."""

import base64
import io
import json
import math
from functools import lru_cache
from zipfile import ZIP_DEFLATED, ZipFile

import manifold3d as m
import numpy as np
import trimesh

from . import stl
from .shapes import number
from .workshop import project_assembly, recipe

# Rotate the inward normal at the cut to +Z, without mirroring the part.
LOW = ((0, 90, 0), (-90, 0, 0), (180, 0, 0))
HIGH = ((0, -90, 0), (90, 0, 0), (0, 0, 0))
TEAL, AMBER, OFFCUT = "#1d9996", "#fa914a", "#aab9bf"


@lru_cache(maxsize=1)
def _source(key):
    """Keep native topology and precision across repeated slider moves."""
    solid = project_assembly(json.loads(key)).solid
    if solid.status() != m.Error.NoError or solid.is_empty():
        raise ValueError("Choose a solid model before cutting.")
    if solid.num_tri() > 250000:
        raise ValueError("Simplify the model to 250,000 faces before cutting.")
    if len(solid.decompose()) != 1:
        raise ValueError("Join the separate shells before cutting.")
    return solid


def _mesh(solid):
    raw = solid.to_mesh()
    return trimesh.Trimesh(raw.vert_properties[:, :3], raw.tri_verts, process=False)


def _on_bed(solid, rotation, name):
    turned = solid.rotate(rotation)
    bounds = np.array(turned.bounding_box()).reshape(2, 3)
    origin = bounds.mean(axis=0)
    origin[2] = bounds[0, 2]
    mesh = _mesh(turned.translate(tuple(-origin)))
    blob = stl.dump(mesh)
    # Validate the actual float32 triangle soup the slicer receives.
    check = stl.load(blob)
    validation = stl.check(check)
    flat = np.all(np.abs(check.triangles[:, :, 2]) < 1e-5, axis=1)
    contact = float(check.area_faces[flat].sum())
    shells = len(solid.decompose())
    issue = ""
    if shells != 1:
        label = {"part-a": "A", "part-b": "B", "flat-base": "the kept side"}[name]
        issue = f"The cut leaves {shells} separate pieces in {label}."
    elif not validation.is_volume or not np.isclose(
        validation.volume, solid.volume(), rtol=1e-5, atol=0.01
    ):
        issue = "This cut fails the STL mesh check."
    elif contact <= 0 or abs(check.bounds[0, 2]) > 1e-5:
        issue = "The cut has no flat bed contact."
    elif check.extents.min() < 0.4 - 1e-5:
        issue = "The cut leaves a part smaller than 0.4 mm."
    elif check.extents.max() > 220 + 1e-5:
        issue = "A part exceeds the 220 mm size limit."
    return (
        mesh,
        blob,
        {
            "file": name + ".stl",
            "dimensions": check.extents.round(2).tolist(),
            "volume_mm3": round(float(validation.volume), 4),
            "contact_mm2": round(contact, 3),
            "watertight": bool(validation.is_watertight),
            "shells": shells,
        },
        issue,
    )


@lru_cache(maxsize=1)
def _cut(key, mode, axis, distance):
    """Preview and export share the exact same checked STL bytes."""
    solid = _source(key)
    i = "xyz".index(axis)
    bounds = np.array(solid.bounding_box()).reshape(2, 3)
    span = bounds[1] - bounds[0]
    split = mode == "split"
    minimum = 0.4 if split else 0.05
    maximum = math.floor((float(span[i]) - 0.4 + 1e-7) * 100) / 100
    if maximum < minimum:
        raise ValueError("This axis is too thin. Choose a different axis.")
    if distance is None:
        start = round(float(span[i]) / 2, 2) if split else 0.4
        distance = max(minimum, min(maximum, start))
    number(distance, minimum, maximum, "Cut position in mm")
    normal = np.eye(3)[i]
    high, low = solid.split_by_plane(normal, bounds[0, i] + distance)
    for piece in (low, high):
        if piece.is_empty() or piece.status() != m.Error.NoError:
            raise ValueError("The plane missed the solid. Move the cut inward.")
    if not np.isclose(high.volume() + low.volume(), solid.volume(), rtol=1e-6):
        raise ValueError("The cut changed the volume. Move the plane slightly.")

    parts = [(high, HIGH[i], "flat-base")]
    if split:
        parts = [(low, LOW[i], "part-a"), (high, HIGH[i], "part-b")]
    checked = [_on_bed(*part) for part in parts]
    issue = next((why for _, _, _, why in checked if why), "")
    report = {
        "mode": mode,
        "axis": axis,
        "distance": distance,
        "minimum": minimum,
        "maximum": maximum,
        "span": round(float(span[i]), 2),
        "parts": [item[2] for item in checked],
        "issue": issue + " Move the plane or change axes." if issue else "",
    }
    return report, checked, (low, high)


def _scene(report, checked, halves, view):
    """Only the viewing copies are offset. Downloads sit on individual beds."""
    split = report["mode"] == "split"
    if view == "cut":
        models = [_mesh(s) for s in halves]
        axis = "xyz".index(report["axis"])
        colors = [TEAL, AMBER] if split else [OFFCUT, TEAL]
    else:
        models = [mesh.copy() for mesh, *_ in checked]
        axis = 0
        colors = [TEAL, AMBER]
    if len(models) == 2:
        left, right = models
        gap = max(1, max(*left.extents, *right.extents) * 0.12)
        offset = left.bounds[1, axis] - right.bounds[0, axis] + gap
        right.apply_translation(np.eye(3)[axis] * offset)
    mesh = trimesh.util.concatenate(models)
    origin = mesh.bounds.mean(axis=0)
    origin[2] = mesh.bounds[0, 2]
    mesh.apply_translation(-origin)
    runs, count = [], 0
    for piece, color in zip(models, colors, strict=False):
        count += len(piece.faces)
        runs.append([count, color, -1])
    return {
        "report": {"kind": "cut", "dimensions": mesh.extents.tolist()},
        "colors": runs,
        "model": base64.b64encode(stl.dump(mesh)).decode("ascii"),
    }


def _first_cut(key):
    """Prefer a central plane. On complex figures also try lower cuts near the foot."""
    bounds = _source(key).bounding_box()
    height = bounds[5] - bounds[2]
    candidates = [(axis, None) for axis in "xyz"]
    candidates.extend(("z", round(height * ratio, 2)) for ratio in (0.15, 0.04))
    first = None
    for axis, position in candidates:
        try:
            result = _cut(key, "split", axis, position)
        except ValueError:
            continue
        if not result[0]["issue"]:
            return result
        first = first or result
    if first is None:
        raise ValueError("No split available. Try Flat base instead.")
    return first


def cut_project(data, endpoint):
    """Measure from the low end of the chosen axis, independent of model origin."""
    if not isinstance(data, dict) or endpoint not in ("/cut-preview", "/cut-export"):
        raise ValueError("Choose a cut operation.")
    mode, axis = data.get("mode"), data.get("axis")
    auto = (
        axis == "auto"
        and mode == "split"
        and endpoint == "/cut-preview"
        and "distance" not in data
    )
    if not auto and (mode not in ("split", "base") or axis not in ("x", "y", "z")):
        raise ValueError("Choose Split or Flat base and an X, Y or Z plane.")
    view = data.get("view", "cut")
    if view not in ("cut", "bed"):
        raise ValueError("Choose the cut or bed view.")
    if "distance" in data:
        number(data["distance"], 0, 1000, "Cut position in mm")
    key = recipe(data.get("project"))
    result = _first_cut(key) if auto else _cut(key, mode, axis, data.get("distance"))
    report, checked, halves = result
    if endpoint == "/cut-preview":
        scene = _scene(report, checked, halves, view)
        return json.dumps({**report, "scene": scene}).encode()
    if report["issue"]:
        raise ValueError(report["issue"])
    stream = io.BytesIO()
    with ZipFile(stream, "w", ZIP_DEFLATED) as kit:
        for _, blob, part, _ in checked:
            kit.writestr(part["file"], blob)
        kit.writestr("checks.json", json.dumps(report, indent=2))
        kit.writestr(
            "PRINT.txt",
            "LayerAnvil · Cut solid in millimetres\n"
            f"Plane measured {report['distance']} mm from minimum {axis.upper()}.\n"
            + (
                "A is the low side and B is the high side. Join the matching faces after printing.\n"
                if mode == "split"
                else "The low side was removed.\n"
            )
            + "Each STL is centered separately, cut face down. Import separately "
            "or arrange before slicing. Colors in the preview identify geometry only. "
            "Check bed contact, supports and thin features before printing.\n",
        )
    return stream.getvalue()
