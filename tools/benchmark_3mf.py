"""Compare identical 3MF workloads. Run with python -m tools.benchmark_3mf."""

import argparse
import base64
import json
import os
import platform
from io import BytesIO
from pathlib import Path
from statistics import median
from time import perf_counter_ns
from unittest.mock import patch
from zipfile import ZipFile

import numpy as np
import trimesh

from forge.plate import mesh_xml, plate
from forge.supports import plate_settings
from forge.workshop import produce


def designs():
    pixels = np.random.default_rng(123).bytes(160 * 160)
    for kind, settings in [
        (
            "keychain",
            {
                "style": "label",
                "text": "A B09",
                "thickness": 3,
                "letter": 10,
                "hole": 5,
                "detail": "raised",
                "color": "#4972f5",
            },
        ),
        (
            "creature",
            {
                "height": 72,
                "face": "bright",
                "accessory": "horn",
                "ears": "round",
                "color": "#906733",
            },
        ),
        (
            "relief",
            {
                "cols": 160,
                "rows": 160,
                "pixels": base64.b64encode(pixels).decode(),
                "span": 100,
                "thickness": 2,
                "height": 3,
                "threshold": 50,
                "invert": False,
                "tone": "smooth",
                "color": "#906733",
            },
        ),
    ]:
        yield {"kind": kind, "version": 1, "settings": settings}


def members(blob):
    with ZipFile(BytesIO(blob)) as archive:
        return {name: archive.read(name) for name in archive.namelist()}


def measure(operation, rounds, reference):
    samples = {"python": [], "rust": []}
    for i in range(rounds + 1):
        # Discard one warmup per backend. Alternate which backend goes first.
        for mode in list(samples) if i % 2 else list(reversed(samples)):
            with patch.dict(os.environ, LAYERANVIL_3MF=mode):
                start = perf_counter_ns()
                blob = operation()
                elapsed = (perf_counter_ns() - start) / 1e6
            # ZIP creation times can differ, compare uncompressed files instead.
            if members(blob) != reference:
                raise ValueError(f"{mode} output differs from Python reference")
            if i:
                samples[mode].append(elapsed)
    times = {key: median(values) for key, values in samples.items()}
    speedup = times["python"] / times["rust"]
    print(
        f"  Python {times['python']:7.2f} ms   Rust {times['rust']:7.2f} ms   {speedup:.2f}x"
    )
    return {"samples_ms": samples, "median_ms": times, "speedup": speedup}


def benchmark(project, rounds):
    # Generate once, just as the UI previews before allowing a download.
    report = json.loads(produce(project))["report"]
    if report["issue"]:
        raise ValueError(report["issue"])
    stl = produce(project, "/stl")
    parts = {project["kind"]: trimesh.load_mesh(BytesIO(stl), file_type="stl")}

    def writer():
        out = BytesIO()
        plate(parts, out, object_settings=plate_settings(project, stl))
        return out.getvalue()

    def export():
        return produce(project, "/plate")

    with patch.dict(os.environ, LAYERANVIL_3MF="python"):
        reference = members(export())
    print(f"{project['kind']} ({report['triangles']:,} triangles)")
    row = {"triangles": report["triangles"]}
    for name, operation in [("writer", writer), ("export_after_preview", export)]:
        print(f"  {name:21}", end="", flush=True)
        row[name] = measure(operation, rounds, reference)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if mesh_xml is None:
        parser.error("Run python -m tools.build_native first")
    result = {
        "python": platform.python_version(),
        "platform": platform.platform(),
        "numpy": np.__version__,
        "trimesh": trimesh.__version__,
        "rounds": args.rounds,
        "cases": {p["kind"]: benchmark(p, args.rounds) for p in designs()},
    }
    if args.json:
        args.json.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
