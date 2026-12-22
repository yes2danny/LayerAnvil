"""Make an editable, single-material long-nose test from the reference creature."""

import argparse
import json
import re
from pathlib import Path

import numpy as np

from tools.check_creature import PROFILES, creatures, slice_plate
from tools.quality_check import digest, post, studio, unpack


def long_nose(preview):
    reference = next(creatures())[1]
    reference["settings"]["height"] = 55
    items = json.loads(preview(reference))["shapes"]
    nose = next(item for item in items if item["name"] == "Nose")
    # Keep the root embedded in the face, project the tip ~12 mm beyond the foot.
    nose["size"] = [4.4, 14, 3.8]
    nose["pos"][1] = -20.0
    return {
        "kind": "builder",
        "version": 1,
        "settings": {"items": items, "adaptiveSupports": True, "classicWalls": True},
    }


def reference_moves(gcode, paths):
    # Studio can visit independent trees in a different order, even on
    # identical input. Keep every segment start, end, layer, arc and E value,
    # including duplicates, while ignoring the visit order.
    return {
        "moves_sha256": digest(
            b"\n".join(
                f"{feature} {z} ".encode() + x + b" " + y + b" " + move
                for feature, rows in paths.items()
                for z, (x, y), move in sorted(rows)
            )
        )
    }


def nose_coverage(gcode, paths):
    """Measure positive extrusion endpoints under the known 55 mm sample."""
    # Studio arranges the test piece at an arbitrary in-plane rotation.
    # Fit the elliptical plinth's first perimeter to recover the local axes.
    wall = gcode.split(b"; FEATURE: Outer wall", 1)[1].split(b"; FEATURE:", 1)[0]
    xy = np.array(re.findall(rb"G[123] X([-\d.]+) Y([-\d.]+) .*?E[.\d]", wall), float)
    if len(xy) < 6:
        raise ValueError("Cannot locate the plinth perimeter")
    origin = xy.mean(axis=0)
    x, y = (xy - origin).T
    terms = np.stack([x * x, 2 * x * y, y * y, x, y], axis=1)
    a, b, d, e, f = np.linalg.lstsq(terms, np.ones(len(xy)), rcond=None)[0]
    q = np.array([[a, b], [b, d]])
    center = origin - np.linalg.solve(q, [e, f]) / 2
    values, axes = np.linalg.eigh(q)
    if np.any(values <= 0) or not np.allclose(
        1 / np.sqrt(values), [17.8, 15.0], atol=0.6
    ):
        raise ValueError("Unexpected first perimeter for the long-nose sample")
    # Mirror the short axis if necessary. Only the nose projects beyond
    # 20 mm along that axis, so the two signs are unambiguous here.
    pattern = re.compile(rb"X([-\d.]+) Y([-\d.]+)")

    def ends(key):
        points = [
            (float(match[1]), float(match[2]))
            for z, _, move in paths[key]
            if 27 < z <= 30.8 and (match := pattern.search(move))
        ]
        if not points:
            raise ValueError(f"No {key} at nose height")
        across, along = ((points - center) @ axes).T
        return along[np.abs(across) <= 2.1]

    tips = ends("Support")
    if not len(tips):
        raise ValueError("No support below the nose")
    sign = np.sign(tips[np.argmax(np.abs(tips))])
    bands = np.histogram(sign * tips, bins=[15, 18, 21, 24, 26, 28])[0]
    middle = int(np.count_nonzero(sign * ends("Support interface") > 15))
    if not bands.all() or not middle:
        raise ValueError("Missing support from nose root to tip or missing interface")
    return {"nose_band_endpoints": bands.tolist(), "nose_interface_endpoints": middle}


def main():
    parser = argparse.ArgumentParser(
        description="Check an X2D slice offline. Never sends a job."
    )
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--slicer", type=Path, required=True)
    parser.add_argument("--x2d", type=Path, required=True)
    parser.add_argument("--preset", choices=PROFILES, default="0.20")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()

    def run(blob, inspect):
        return slice_plate(
            args.slicer.resolve(),
            blob,
            args.x2d.resolve(),
            args.preset,
            inspect_paths=inspect,
        )

    with studio(args.before) as old, studio(args.after) as new:
        reference = next(creatures())[1]
        plates = [post(url, "/plate", reference) for url in (old, new)]
        if (
            unpack(plates[0])["3D/3dmodel.model"]
            != unpack(plates[1])["3D/3dmodel.model"]
        ):
            raise ValueError("Reference model changed")
        baseline, adaptive = (run(blob, reference_moves) for blob in plates)
        if baseline["moves_sha256"] != adaptive["moves_sha256"]:
            raise ValueError("Reference tree or interface toolpaths changed")
        project = long_nose(lambda p: post(new, "/preview", p))
        sample = post(new, "/plate", project)
        report = {
            "presets": PROFILES[args.preset],
            "baseline": baseline,
            "adaptive": adaptive,
            "sample": run(sample, nose_coverage),
            "sample_model_sha256": digest(unpack(sample)["3D/3dmodel.model"]),
            "nose_bands_mm": [15, 18, 21, 24, 26, 28],
        }
    print(
        "Matched reference support moves. Found extrusion under all five nose sections."
    )
    if args.report:
        args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
