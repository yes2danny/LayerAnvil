"""Time 08D's STL changes with the same native 3MF writer on both sides."""

import argparse
import json
import os
import platform
from pathlib import Path
from statistics import median
from time import perf_counter_ns
from unittest.mock import patch

import numpy as np
import trimesh

from forge import stl
from forge.plate import mesh_xml
from forge.workshop import generate, produce
from tools.benchmark_3mf import designs, members


def measure(rounds, prepare, run, verify):
    samples = {"python": [], "rust": []}
    for i in range(rounds + 1):
        for mode in list(samples) if i % 2 else list(reversed(samples)):
            with patch.dict(os.environ, LAYERANVIL_STL=mode):
                source = prepare()
                start = perf_counter_ns()
                result = run(source)
                elapsed = (perf_counter_ns() - start) / 1e6
                verify(result)
                del result, source
            if i:
                samples[mode].append(elapsed)
    ms = {key: median(values) for key, values in samples.items()}
    ratio = ms["python"] / ms["rust"]
    print(f" Python {ms['python']:8.3f} ms  Rust {ms['rust']:8.3f} ms  {ratio:.2f}x")
    return {"samples_ms": samples, "median_ms": ms, "speedup": ratio}


def benchmark(project, rounds):
    generate.cache_clear()
    with patch.dict(os.environ, LAYERANVIL_STL="python"):
        preview = produce(project)
        blob = produce(project, "/stl")
        plate = members(produce(project, "/plate"))
        mesh = stl.load(blob)
        reference = stl.check(mesh)
    if not reference.is_volume:
        raise ValueError("Invalid benchmark input")

    def fresh():
        # Exclude fixture construction and avoid Trimesh's cached normals,
        # edge groups and mass properties on repeated passes.
        return trimesh.Trimesh(mesh.vertices.copy(), mesh.faces.copy(), process=False)

    def verify_checks(result):
        if result[:2] != reference[:2] or result.is_volume != reference.is_volume:
            raise ValueError("Mesh validation differs")
        np.testing.assert_allclose(
            result.volume, reference.volume, rtol=1e-12, atol=1e-10
        )

    def read_check(data):
        loaded = stl.load(data)
        return loaded, stl.check(loaded)

    def verify_load(result):
        loaded, checks = result
        np.testing.assert_array_equal(loaded.vertices, mesh.vertices)
        np.testing.assert_array_equal(loaded.faces, mesh.faces)
        verify_checks(checks)

    def same(value, expected):
        if value != expected:
            raise ValueError("Output differs from the reference")

    print(f"{project['kind']} ({len(mesh.faces):,} triangles)")
    row = {"triangles": len(mesh.faces)}
    for name, prepare, run, verify in [
        ("binary_write", fresh, stl.dump, lambda b: same(b, blob)),
        ("validation", fresh, stl.check, verify_checks),
        ("read_and_validate", lambda: blob, read_check, verify_load),
        (
            "uncached_preview",
            generate.cache_clear,
            lambda _: produce(project),
            lambda b: same(b, preview),
        ),
        (
            "plate_after_preview",
            lambda: project,
            lambda p: produce(p, "/plate"),
            lambda b: same(members(b), plate),
        ),
    ]:
        print(f"  {name:21}", end="", flush=True)
        row[name] = measure(rounds, prepare, run, verify)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if stl.read_stl is None or mesh_xml is None:
        parser.error("Run python -m tools.build_native first")
    with patch.dict(os.environ, LAYERANVIL_3MF="rust"):
        report = {
            "python": platform.python_version(),
            "platform": platform.platform(),
            "numpy": np.__version__,
            "trimesh": trimesh.__version__,
            "rounds": args.rounds,
            "cases": {p["kind"]: benchmark(p, args.rounds) for p in designs()},
        }
    if args.json:
        args.json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
