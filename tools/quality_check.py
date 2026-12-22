"""Compare two trusted Windows portable ZIPs without touching live projects.

Run python -m tools.quality_check OLD.zip NEW.zip [--profiles library] [--report out.json].
Only pass packages you trust. Both applications are run locally.
"""

import argparse
import base64
import hashlib
import json
from copy import deepcopy
from io import BytesIO
from pathlib import Path
from urllib.request import Request, urlopen
from zipfile import ZipFile

import numpy as np
import trimesh

from forge.catalog import presets
from forge.products import defaults
from tests.test_precision import drawing
from tools.benchmark_3mf import designs as meshes
from tools.benchmark_trace import designs as artwork
from tools.browser_smoke import studio


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def unpack(blob):
    """Read every entry (including CRC checks), ignoring ZIP dates and compression."""
    with ZipFile(BytesIO(blob)) as z:
        if len(z.namelist()) != len(set(z.namelist())):
            raise ValueError("Duplicate archive member")
        files = {name: z.read(name) for name in z.namelist()}
    for name, data in files.items():
        if name.lower().endswith(".3mf"):
            files[name] = unpack(data)
    return files


def hashes(files):
    if isinstance(files, bytes):
        return digest(files)
    return {name: hashes(value) for name, value in files.items()}


def check_solid(name, data):
    mesh = trimesh.load_mesh(BytesIO(data), file_type="stl")
    if not mesh.is_volume or not np.isfinite(mesh.vertices).all():
        raise ValueError(f"{name} is not a closed, consistently wound solid")
    return mesh


def post(url, route, project):
    req = Request(
        url + route,
        json.dumps(project).encode(),
        {"Content-Type": "application/json", "Origin": url},
    )
    with urlopen(req, timeout=90) as response:
        return response.read()


def compare(urls, profiles, *, plain_creature=False):
    checks = {}
    designs = {}
    solids = 0

    def match(label, route, project):
        nonlocal solids
        key = label + route
        before, after = [post(url, route, project) for url in urls]
        if route in ("/plate", "/bundle", "/ams", "/kit", "/cut-export"):
            before, after = unpack(before), unpack(after)
            for name, data in after.items():
                if name.lower().endswith(".stl"):
                    check_solid(key + "/" + name, data)
                    solids += 1
        if before != after:
            raise ValueError(f"Output changed at {key}")
        checks[key] = hashes(after)
        return after

    def model(label, project):
        preview = json.loads(match(label, "/preview", project))
        stl = match(label, "/stl", project)
        mesh = check_solid(label, stl)
        extents = json.loads(
            match(label, "/inspect", {"data": base64.b64encode(stl).decode()})
        )
        info = preview["report"]
        if (
            info["issue"]
            or len(mesh.faces) != info["triangles"]
            or not np.allclose(mesh.extents, extents)
        ):
            raise ValueError(f"Inconsistent dimensions or triangle count for {label}")
        match(label, "/plate", project)
        kit = match(label, "/bundle", project)
        if stl not in kit.values():
            raise ValueError(f"Main STL missing from {label} kit")
        designs[label] = {
            "dimensions_mm": mesh.extents.round(4).tolist(),
            "triangles": len(mesh.faces),
            "volume_mm3": round(float(mesh.volume), 4),
            "colors": list(dict.fromkeys(s["color"] for s in info.get("steps", []))),
        }
        print(f"{label}: {len(mesh.faces):,} triangles, identical")
        return preview

    for project in meshes():
        if plain_creature and project["kind"] == "creature":
            project["settings"]["treeSupports"] = False
        model(project["kind"], project)
    for label, source in presets():
        model(label, {"kind": "product", "version": 1, "settings": defaults(source)})

    for label, project in [*artwork(), ("detail", drawing())]:
        preview = model(label, project)
        if not project["settings"]["inlay"]:
            continue
        if label == "badge":
            if profiles:
                match(label, "/ams", project)
            # Exercise every other product with the same raster, including the
            # hidden undercoat on a flat keychain and the mirrored stamp.
            for kind in (
                "keychain",
                "necklace",
                "magnet",
                "cutter",
                "stamp",
                "standee",
                "figure",
            ):
                variant = deepcopy(project)
                variant["settings"].update(product=kind, undercoat=kind == "keychain")
                model("art-" + kind, variant)
        regions = preview["precision"]["regions"]
        white = [r for r in regions if r["color"] == "#ffffff"]
        target = min(white, key=lambda r: r["area"])["id"]
        project["settings"]["regionPaints"] = {target: "#55DD99"}
        edited = model(label + "-edited", project)
        expected = {r["id"]: r["color"] for r in regions}
        expected[target] = "#55dd99"
        if expected != {r["id"]: r["color"] for r in edited["precision"]["regions"]}:
            raise ValueError(f"Recolor changed other details in {label}")
        if profiles and label == "detail":
            match("five-color", "/ams", project)
            project["settings"]["fineWalls"] = True
            match("five-color-fine", "/ams", project)

    for mode, axis in [("split", "x"), ("base", "z")]:
        cut = {"project": next(meshes()), "mode": mode, "axis": axis, "view": "bed"}
        if mode == "base":
            cut["distance"] = 0.4
        match(mode, "/cut-preview", cut)
        match(mode, "/cut-export", cut)
    orbit = json.loads(Path("examples/Orbit/design.orbit.json").read_text())
    match("orbit", "/build", orbit)
    match("orbit", "/kit", orbit)
    print(f"{len(checks)} matched responses, {solids} solid STL files in kits.")
    return {"designs": designs, "kit_stls": solids, "checks": checks}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument(
        "--profiles", type=Path, help="Folder with both local AMS profiles"
    )
    parser.add_argument(
        "--plain-creature",
        action="store_true",
        help="Request geometry-only creature 3MFs when comparing with releases before 0.8.8.",
    )
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    releases = {p.name: digest(p.read_bytes()) for p in (args.before, args.after)}
    if len(set(releases.values())) != 2:
        parser.error("Supply two distinct packages with different filenames")
    with (
        studio(args.before, profiles=args.profiles) as old,
        studio(args.after, profiles=args.profiles) as new,
    ):
        result = compare([old, new], args.profiles, plain_creature=args.plain_creature)
        result["plain_creature"] = args.plain_creature
    if args.report:
        args.report.write_text(
            json.dumps({"packages": releases, **result}, indent=2) + "\n",
            encoding="utf8",
        )


if __name__ == "__main__":
    main()
