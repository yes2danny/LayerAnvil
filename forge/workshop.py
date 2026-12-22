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

from . import stl as mesh_io
from .compression import write_member
from .figures import creature
from .flat import height_map, keychain
from .plate import plate
from .products import PRODUCTS, product
from .shapes import assemble, decode_stl
from .supports import enabled, plate_settings, survey

KINDS = ("product", "keychain", "relief", "creature", "builder")
ROOT = Path(__file__).resolve().parents[1]


def recipe(project):
    if (
        not isinstance(project, dict)
        or project.get("kind") not in KINDS
        or project.get("version") != 1
        or not isinstance(project.get("settings"), dict)
    ):
        raise ValueError("Choose a LayerAnvil design file.")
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


def project_assembly(data):
    """Build a project in its native coordinates before preparing output."""
    p = data["settings"]
    kind = data["kind"]
    if kind == "product":
        return product(p)
    if kind == "creature":
        shapes, height = creature(p)
        original = assemble(shapes).solid
        bounds = original.bounding_box()
        shapes = scale_items(shapes, height / (bounds[5] - bounds[2]))
        assembly = assemble(shapes)
        assembly.items = shapes
        return assembly
    if kind == "builder":
        return assemble(p["items"])
    if kind == "relief":
        return height_map(p)
    return keychain(p)


@lru_cache(maxsize=3)
def generate(key):
    data = json.loads(key)
    p = data["settings"]
    kind = data["kind"]
    assembly = project_assembly(data)
    shapes = getattr(assembly, "items", None)
    solid = assembly.solid
    if solid.status() != m.Error.NoError or solid.is_empty():
        raise ValueError("No solid left. Adjust the size or position of the cut.")
    if solid.num_tri() > 250000:
        raise ValueError("Simplify the design to stay under 250,000 faces.")
    bounds = np.asarray(solid.bounding_box()).reshape(2, 3)
    center = bounds.mean(axis=0)
    center[2] = bounds[0, 2]
    solid = solid.translate(tuple(-center))
    painted = getattr(assembly, "painted", False)
    raw = solid.calculate_normals(52).to_mesh() if painted else solid.to_mesh()
    mesh = trimesh.Trimesh(raw.vert_properties[:, :3], raw.tri_verts, process=False)
    blob = mesh_io.dump(mesh)
    readback = mesh_io.check(mesh_io.load(blob))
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
    volume = mesh_io.volume(mesh)
    code = hashlib.sha256(key.encode()).hexdigest()[:8].upper()
    report = {
        "code": code,
        "kind": kind,
        "dimensions": [round(float(d), 2) for d in mesh.extents],
        "solid_cm3": round(volume / 1000, 2),
        "triangles": len(mesh.faces),
        "shells": shells,
        "watertight": bool(readback.is_watertight),
        "issue": issue,
    }
    if kind == "product":
        report.update(product=p["product"], steps=assembly.steps)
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
    if getattr(assembly, "inlay", False):
        result["precision"] = assembly.precision
        report["inlay"] = True
        report["contours"] = assembly.contours
        # Render the actual material parts. The separate STL export is the
        # fused envelope and contains no internal material boundaries.
        parts = []
        runs = []
        count = 0
        for piece, band in zip(assembly.layers, assembly.steps, strict=True):
            material = piece.translate(tuple(-center)).to_mesh()
            parts.append(
                trimesh.Trimesh(
                    material.vert_properties[:, :3], material.tri_verts, process=False
                )
            )
            count += len(material.tri_verts)
            runs.append([count, band["color"], -1])
        artwork = trimesh.util.concatenate(parts)
        if not np.isclose(mesh_io.volume(artwork), volume, rtol=1e-5, atol=0.03):
            raise ValueError("Color regions do not fill the face. Adjust the outline.")
        result["model"] = base64.b64encode(mesh_io.dump(artwork)).decode()
        result["colors"] = runs
    if painted:
        values = raw.vert_properties
        rgb = values[:, 6:9].copy()
        # Encode display attributes in STL corner order, preserving hard edges.
        for j, pid in enumerate(raw.run_original_id):
            a, b = raw.run_index[j : j + 2] // 3
            points = raw.tri_verts[a:b].ravel()
            unpainted = points[rgb[points, 0] < 0.5]
            rgb[unpainted] = (
                np.array(list(bytes.fromhex(assembly.paint[int(pid)][1:]))) + 1
            )
        attrs = np.column_stack(
            [np.clip(values[:, 3:6] * 127 + 128, 1, 255), np.clip(rgb - 1, 0, 255)]
        )
        result["surface"] = base64.b64encode(
            np.rint(attrs[raw.tri_verts]).astype(np.uint8).tobytes()
        ).decode()
    return json.dumps(result).encode(), report, blob


def produce(project, endpoint="/preview"):
    if endpoint == "/inspect":
        return json.dumps(decode_stl(project["data"], inspect=True)).encode()
    key = recipe(project)
    if endpoint == "/collection":
        return collection(project)
    preview, report, stl = generate(key)
    if endpoint == "/support-preview":
        if not report["issue"] and enabled(project):
            scan = survey(stl)
            data = json.loads(preview)
            data["supports"] = {
                "description": scan.describe(),
                "reinforced": scan.reinforce,
                "faces": scan.count,
                "mask": scan.mask,
            }
            return json.dumps(data).encode()
        return preview
    if endpoint == "/preview":
        return preview
    if report["issue"]:
        raise ValueError(report["issue"])
    if endpoint == "/stl":
        return stl
    kind = project["kind"]
    if report.get("inlay") and endpoint == "/plate":
        return layer_files(project["settings"])["layered.3mf"]
    if endpoint == "/ams":
        from .ams import bambu

        if not report.get("steps"):
            raise ValueError("Choose a flat color product.")
        return bambu(project["settings"], report, layer_files(project["settings"]))
    mesh = mesh_io.load(stl)
    platefile = io.BytesIO()
    title = report.get("product", kind)
    options = plate_settings(project, stl)
    plate({title: mesh}, platefile, object_settings=options)
    if endpoint == "/plate":
        return platefile.getvalue()
    guidance = {
        "product": product_guide(report),
        "creature": "Print upright on the plinth. Check under the chin, ears and paws. Use tree supports where needed.",
        "builder": "Check the build surface and overhangs. Select orientation and supports in your slicer. Holes may need clearance adjustment.",
        "keychain": "Print flat with the text facing up. Try a filament swap above the base for raised letters. Fit-check the ring before use.",
        "relief": "Print with the flat back on the bed. Fine details depend on the image sampling grid and nozzle width.",
    }[kind]
    settings_note = "No printer settings are included."
    if options:
        settings_note = "No printer or filament profile is included."
        guidance = (
            f"Open {title}.3mf in Bambu Studio to request automatic tree supports. "
            f"{survey(stl).describe()} Slice in the exported orientation. "
            "Check the support paths under projecting details in Preview. "
            "For STL or slicers that ignore object settings, enable supports manually. "
            "Remove supports carefully after printing."
        )
        if kind == "creature":
            guidance += (
                " Print upright on the plinth. Check the paws, nose, cheeks and ears."
            )
        if "wall_generator" in options:
            guidance += " Use Classic walls to keep the horn tip layers continuous."
    guide = f"""LayerAnvil / {title} / {report["code"]}

The main STL and {title}.3mf contain the same single solid in millimetres. Choose one for a single filament.\n{settings_note}
{guidance}

Open design.forge.json in LayerAnvil to edit this model.
The project includes any sampled artwork or imported STL. Check it before sharing.
A closed mesh is a digital check. Physical fit, durability and print quality still require testing.
"""
    stream = io.BytesIO()
    with ZipFile(stream, "w", ZIP_DEFLATED) as bundle:
        for name, body in [
            (title + ".stl", stl),
            (title + ".3mf", platefile.getvalue()),
            ("design.forge.json", key),
            ("checks.json", json.dumps(report, indent=2)),
            ("PRINT.txt", guide),
        ]:
            write_member(bundle, name, body)
        if report.get("steps"):
            for name, blob in layer_files(project["settings"]).items():
                write_member(bundle, name, blob)
        for path in ("LICENSE", "LICENSES/CC-BY-NC-SA-4.0.txt"):
            bundle.write(ROOT / path, path)
    return stream.getvalue()


def product_guide(report):
    if "product" not in report:
        return ""
    note = {
        "figure": "Print upright. Check the base contact and add supports for overhangs. Colors are for preview.",
        "standee": "Print upright on the foot with supports for the lower edges and any floating details. Colors are for preview.",
        "cutter": "Print wide flange down. Use for crafts such as modeling clay.",
        "stamp": "Print flat back down. The stamping face is already mirrored.",
        "keychain": "Print flat back down. Test the split ring and check the joint.",
        "necklace": "Print flat back down. Test both holes before fitting jump rings.",
        "magnet": "Pocket faces the bed. Check bridging and test fit the magnet before securing it.",
        "badge": "Print flat back down. Attach your own pin or adhesive to the back.",
    }[report["product"]]
    if report.get("inlay"):
        note += "\n\nFor the flat multicolor face, open layered.3mf as one assembly or load colors/*.stl as parts of one object. Keep their coordinates. The main STL is the outline only.\n"
        if any(step.get("internal") for step in report["steps"]):
            note += "The backing includes a hidden 0.4 mm undercoat using the lightest face color. Keep this part in place.\n"
        slots = list(dict.fromkeys(s["color"].upper() for s in report["steps"]))
        return note + "\n".join(f"Filament {i + 1}  {c}" for i, c in enumerate(slots))
    if report["steps"]:
        note += "\n\nFor multicolor, open layered.3mf as one assembly. If your slicer merges parts,\nload all colors/*.stl together as parts of one object instead.\nKeep their relative positions and assign each part its filament.\nAlternatively load just the main model. Change filament BEFORE printing each new band.\nHeights below are boundaries above the bed. Layer numbers assume 0.20 mm throughout, including layer 1.\n"
        for n, s in enumerate(report["steps"], 1):
            z = s["from_mm"]
            index = round(z * 5) + 1
            layer = (
                f"layer {index}"
                if abs(z * 5 - round(z * 5)) < 0.0001
                else "align layers in slicer"
            )
            note += f"\n{n:02d}  {s['color']}  {z:.2f} to {s['to_mm']:.2f} mm   {layer}"
    return note


def layer_files(settings):
    model = product(settings)
    origin = np.array(model.solid.bounding_box()).reshape(2, 3).mean(0)
    origin[2] = 0
    result = {}
    components = {}
    for i, (solid, step) in enumerate(zip(model.layers, model.steps, strict=True), 1):
        raw = solid.translate(tuple(-origin)).to_mesh()
        mesh = trimesh.Trimesh(raw.vert_properties[:, :3], raw.tri_verts, process=False)
        blob = mesh_io.dump(mesh)
        component = mesh_io.load(blob)
        check = mesh_io.check(component)
        if not check.is_volume or not np.isclose(
            check.volume, solid.volume(), atol=0.01, rtol=1e-5
        ):
            raise ValueError(
                f"Color band {i} needs simpler contours. Increase smoothing or reduce colors."
            )
        name = f"{i:02d}-{step['color'][1:]}"
        result[f"colors/{name}.stl"] = blob
        components[name] = component
    out = io.BytesIO()
    plate(components, out, colors=[s["color"] for s in model.steps])
    result["layered.3mf"] = out.getvalue()
    return result


def collection(project):
    if project["kind"] != "product":
        raise ValueError("Select a source first.")
    out = io.BytesIO()
    summary = {}
    with ZipFile(out, "w", ZIP_DEFLATED) as bundle:
        for name in PRODUCTS:
            settings = {**project["settings"], "product": name}
            try:
                payload = produce({**project, "settings": settings}, "/bundle")
            except (ValueError, RuntimeError) as exc:
                summary[name] = {"skipped": str(exc)}
                continue
            with ZipFile(io.BytesIO(payload)) as child:
                summary[name] = json.loads(child.read("checks.json"))
                for item in child.namelist():
                    write_member(bundle, name + "/" + item, child.read(item))
        if all("skipped" in entry for entry in summary.values()):
            raise ValueError(next(iter(summary.values()))["skipped"])
        bundle.writestr("collection.json", json.dumps(summary, indent=2))
    return out.getvalue()
