"""Optional Windows slicing regression test for two trusted portable releases."""

import argparse
import itertools
import json
import re
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from tools.benchmark_3mf import designs
from tools.browser_smoke import studio
from tools.quality_check import digest, post, unpack


def creatures():
    example = next(p for p in designs() if p["kind"] == "creature")
    yield "original", example
    defaults = {
        "ears": "leaf",
        "accessory": "sprout",
        "face": "bright",
        "color": "#2d9b91",
    }
    for height in (65, 35, 135):
        yield (
            f"leaf-{height}",
            {
                "kind": "creature",
                "version": 1,
                "settings": {**defaults, "height": height},
            },
        )
    for ears, face, crown in itertools.product(
        ("round", "leaf", "point", "flop"),
        ("bright", "curious", "resting"),
        ("horn", "sprout", "tuft", "none"),
    ):
        settings = dict(example["settings"], ears=ears, face=face, accessory=crown)
        if settings != example["settings"]:
            yield f"{ears}-{face}-{crown}", {**example, "settings": settings}


def support_paths(gcode):
    """Read positive XY extrusion commands from Studio relative-E G-code."""
    paths = {"Support": [], "Support interface": []}
    height = 0
    feature = None
    coords = re.compile(rb"([XYE])([-\d.]+)")
    x = y = b""
    for line in gcode.splitlines():
        if line.startswith(b"; Z_HEIGHT: "):
            height = float(line.split()[-1])
            feature = None
        elif line.startswith(b"; FEATURE: "):
            feature = line[11:].strip().decode()
        elif line.startswith((b"G0 ", b"G1 ", b"G2 ", b"G3 ")):
            fields = dict(coords.findall(line.split(b";", 1)[0]))
            origin = (x, y)
            x, y = fields.get(b"X", x), fields.get(b"Y", y)
            if (
                feature in paths
                and (b"X" in fields or b"Y" in fields)
                and float(fields.get(b"E", 0)) > 0
            ):
                paths[feature].append((height, origin, line))
    return paths


PROFILES = {
    "0.20": (
        "0.20mm Standard @BBL X2D.json",
        "Bambu PLA Basic @BBL X2D 0.4 nozzle.json",
    ),
    "0.16": ("0.16mm Standard @BBL X2D.json", "Generic PLA @BBL X2D 0.4 nozzle.json"),
}


def slice_plate(slicer, blob, profiles=None, preset="0.20", *, inspect_paths=None):
    # Keep CLI files out of the workspace and never submit a print job.
    with TemporaryDirectory() as folder:
        root = Path(folder)
        plate = root / "creature.3mf"
        plate.write_bytes(blob)
        # Studio's generic CLI bed is only 100 mm tall. Use a taller test
        # volume for the 135 mm case without adding a profile to the file.
        options = ["--printable-height", "256"]
        if profiles:
            machine = profiles / "Bambu Lab X2D 0.4 nozzle.json"
            process_file, pla = (profiles / name for name in PROFILES[preset])
            options = [
                "--load-settings",
                f"{machine};{process_file}",
                "--load-filaments",
                str(pla),
            ]
        process = subprocess.run(
            [
                slicer,
                *options,
                "--slice",
                "0",
                "--outputdir",
                root,
                plate,
            ],
            check=False,
            cwd=root,
            timeout=180,
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        if not (root / "result.json").is_file():
            process.check_returncode()
        result = json.loads((root / "result.json").read_text(encoding="utf8"))
        if (
            process.returncode
            or result["return_code"]
            or len(result["sliced_plates"]) != 1
        ):
            details = [
                p.get("warning_message", "") for p in result.get("sliced_plates", [])
            ]
            raise ValueError(" ".join([result["error_string"], *details]))
        plate_info = result["sliced_plates"][0]
        times = plate_info["feature_type_times"]
        if plate_info["warning_message"]:
            raise ValueError(plate_info["warning_message"])
        if times.get("Support", 0) <= 0 or times.get("Support interface", 0) <= 0:
            raise ValueError("No support or support interface toolpaths")
        gcode = (root / "plate_1.gcode").read_bytes()
        if b"; FEATURE: Support\n" not in gcode.replace(b"\r\n", b"\n"):
            raise ValueError("Missing support in G-code")
        if profiles and (
            b"; printer_model = Bambu Lab X2D" not in gcode
            or round(result["layer_height"], 4) != float(preset)
        ):
            raise ValueError("Expected the X2D Standard profile")
        paths = support_paths(gcode)
        if not all(paths.values()):
            raise ValueError("Missing support or interface extrusion")
        return {
            **(inspect_paths(gcode, paths) if inspect_paths else {}),
            "support_moves": {k: len(v) for k, v in paths.items()},
            "support_top_mm": max(z for moves in paths.values() for z, _, _ in moves),
            "grams": round(sum(f["total_used_g"] for f in plate_info["filaments"]), 2),
            "triangles": plate_info["triangle_count"],
            "layer_height": round(result["layer_height"], 4),
            "support_seconds": times["Support"],
            "interface_seconds": times["Support interface"],
            "estimated_seconds": plate_info["total_predication"],
        }


def check(old, new, project, slicer, profiles=None, preset="0.20"):
    preview = post(new, "/preview", project)
    stl = post(new, "/stl", project)
    if preview != post(old, "/preview", project) or stl != post(old, "/stl", project):
        raise ValueError("Creature preview or STL changed")
    report = json.loads(preview)["report"]
    blob = post(new, "/plate", project)
    plate = unpack(blob)
    before = unpack(post(old, "/plate", project))
    for name in ("3D/3dmodel.model", "_rels/.rels"):
        if before[name] != plate[name]:
            raise ValueError(f"Changed 3MF member {name}")
    kit = unpack(post(new, "/bundle", project))
    if kit["creature.3mf"] != plate or kit["creature.stl"] != stl:
        raise ValueError("Print kit differs from standalone downloads")
    if json.loads(kit["design.forge.json"]) != project:
        raise ValueError("Saved design changed")
    result = slice_plate(slicer, blob, profiles, preset)
    if profiles:
        plan = json.loads(post(new, "/support-preview", project))["supports"]
        result["support_plan"] = plan["description"]
    if result["triangles"] != report["triangles"]:
        raise ValueError("Slicer changed triangle count")
    return {
        **result,
        "dimensions_mm": report["dimensions"],
        "stl_sha256": digest(stl),
        "model_sha256": digest(plate["3D/3dmodel.model"]),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--slicer", type=Path, required=True)
    parser.add_argument("--report", type=Path)
    parser.add_argument(
        "--x2d",
        type=Path,
        help="Directory of resolved X2D machine, process and PLA profiles",
    )
    parser.add_argument(
        "--preset",
        choices=PROFILES,
        help="0.20 mm with PLA Basic (default) or 0.16 mm with Generic PLA",
    )
    args = parser.parse_args()
    if args.preset and not args.x2d:
        parser.error("--preset requires --x2d")
    preset = args.preset or "0.20"
    cases = {}
    with studio(args.before) as old, studio(args.after) as new:
        for name, project in creatures():
            print(f"{name} ...", flush=True)
            cases[name] = check(
                old,
                new,
                project,
                args.slicer.resolve(),
                args.x2d.resolve() if args.x2d else None,
                preset,
            )
    print(f"{len(cases)} unchanged models with support toolpaths and no warnings.")
    if args.report:
        args.report.write_text(
            json.dumps(
                {
                    "before": args.before.name,
                    "after": args.after.name,
                    "x2d": bool(args.x2d),
                    "presets": PROFILES[preset] if args.x2d else None,
                    "cases": cases,
                },
                indent=2,
            )
            + "\n",
            encoding="utf8",
        )


if __name__ == "__main__":
    main()
