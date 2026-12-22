"""Shared project, mesh checks, previews and export for non-puzzle tools."""

import base64
import hashlib
import io
import json
from functools import lru_cache
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

import manifold3d as m
import numpy as np
import trimesh

from .figures import creature
from .flat import height_map, keychain
from .plate import plate
from .shapes import assemble, decode_stl

KINDS = ("keychain", "relief", "creature", "builder")
ROOT = Path(__file__).resolve().parents[1]


def recipe(project):
    if (
        not isinstance(project, dict)
        or project.get("kind") not in KINDS
        or project.get("version") != 1
        or not isinstance(project.get("settings"), dict)
    ):
        raise ValueError("Choose an OpenForge design file.")
    return json.dumps(project, sort_keys=True, separators=(",", ":"), allow_nan=False)


def scale_items(items, factor):
    return [
        {
            **item,
            "size": [round(x * factor, 5) for x in item["size"]],
            "pos": [round(x * factor, 5) for x in item["pos"]],
        }
        for item in items
    ]


@lru_cache(maxsize=3)
def generate(key):
    data = json.loads(key)
    p = data["settings"]
    kind = data["kind"]
    shapes = None
    if kind == "creature":
        shapes, height = creature(p)
        original = assemble(shapes).solid
        bounds = original.bounding_box()
        shapes = scale_items(shapes, height / (bounds[5] - bounds[2]))
        assembly = assemble(shapes)
    elif kind == "builder":
        assembly = assemble(p["items"])
    elif kind == "relief":
        assembly = height_map(p)
    else:
        assembly = keychain(p)
    solid = assembly.solid
    if solid.status() != m.Error.NoError or solid.is_empty():
        raise ValueError("No solid left. Adjust the size or position of the cut.")
    if solid.num_tri() > 250000:
        raise ValueError("Simplify the design to stay under 250,000 faces.")
    bounds = np.asarray(solid.bounding_box()).reshape(2, 3)
    center = bounds.mean(axis=0)
    center[2] = bounds[0, 2]
    solid = solid.translate(tuple(-center))
    raw = solid.to_mesh()
    mesh = trimesh.Trimesh(raw.vert_properties[:, :3], raw.tri_verts, process=False)
    blob = mesh.export(file_type="stl")
    readback = trimesh.load_mesh(io.BytesIO(blob), file_type="stl")
    shells = len(solid.decompose())
    issue = ""
    if shells != 1:
        issue = f"{shells} separate shells. Overlap the solids or open enclosed cavities before exporting."
    elif not readback.is_volume or not np.isclose(
        readback.volume, solid.volume(), rtol=1e-5, atol=0.01
    ):
        issue = "Mesh check failed. Offset touching faces slightly and try again."
    elif np.max(mesh.extents) > 220:
        issue = "Reduce the largest dimension to 220 mm for the standard plate."
    elif min(mesh.extents) < 0.4:
        issue = "Increase thickness to at least 0.4 mm."
    code = hashlib.sha256(key.encode()).hexdigest()[:8].upper()
    report = {
        "code": code,
        "kind": kind,
        "dimensions": [round(float(d), 2) for d in mesh.extents],
        "solid_cm3": round(float(mesh.volume) / 1000, 2),
        "triangles": len(mesh.faces),
        "shells": shells,
        "watertight": bool(readback.is_watertight),
        "issue": issue,
    }
    if kind == "keychain":
        report["hole_mm"] = p["hole"]
    # Manifold returns contiguous runs of faces for each original solid.
    indices = {pid: i for i, pid in enumerate(assembly.paint)}
    runs = [
        [
            int(raw.run_index[i + 1]) // 3,
            assembly.paint.get(int(pid), "#658f9a"),
            indices.get(int(pid), -1),
        ]
        for i, pid in enumerate(raw.run_original_id)
    ]
    result = {
        "report": report,
        "colors": runs,
        "model": base64.b64encode(blob).decode(),
        "shapes": shapes,
    }
    return json.dumps(result).encode(), report, blob


def produce(project, endpoint="/preview"):
    if endpoint == "/inspect":
        return json.dumps(decode_stl(project["data"], inspect=True)).encode()
    key = recipe(project)
    preview, report, stl = generate(key)
    if endpoint == "/preview":
        return preview
    if report["issue"]:
        raise ValueError(report["issue"])
    if endpoint == "/stl":
        return stl
    kind = project["kind"]
    mesh = trimesh.load_mesh(io.BytesIO(stl), file_type="stl")
    platefile = io.BytesIO()
    plate({kind: mesh}, platefile)
    if endpoint == "/plate":
        return platefile.getvalue()
    guidance = {
        "creature": "Print upright on the plinth. Check under the chin, ears and paws. Use tree supports where needed.",
        "builder": "Check the build surface and overhangs. Select orientation and supports in your slicer. Holes may need clearance adjustment.",
        "keychain": "Print flat with the text facing up. Try a filament swap above the base for raised letters. Fit-check the ring before use.",
        "relief": "Print with the flat back on the bed. Fine details depend on the image sampling grid and nozzle width.",
    }[kind]
    guide = f"""OpenForge / {kind} / {report["code"]}

The STL and 3MF represent the same geometry in millimetres. Use one of them.
The 3MF contains one solid with no printer settings. Colors are preview only.
{guidance}

Open design.forge.json in OpenForge to edit this model.
The project includes any sampled artwork or imported STL. Check it before sharing.
A closed mesh is a digital check. Physical fit, durability and print quality still require testing.
"""
    stream = io.BytesIO()
    with ZipFile(stream, "w", ZIP_DEFLATED) as bundle:
        for name, body in [
            (kind + ".stl", stl),
            (kind + ".3mf", platefile.getvalue()),
            ("design.forge.json", key),
            ("checks.json", json.dumps(report, indent=2)),
            ("PRINT.txt", guide),
        ]:
            bundle.writestr(name, body)
        for path in ("LICENSE", "LICENSES/CC-BY-NC-SA-4.0.txt"):
            bundle.write(ROOT / path, path)
    return stream.getvalue()
