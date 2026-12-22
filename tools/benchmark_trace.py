"""Compare the artwork pipeline with fixed STL and 3MF backends."""

import argparse
import base64
import json
import os
import platform
from pathlib import Path
from statistics import median
from time import perf_counter_ns
from unittest.mock import patch

import numpy as np

from forge import tracing
from forge.catalog import presets
from forge.products import defaults
from forge.workshop import generate, produce


def designs():
    # A dark rim, two islands, an enclosed white glint and a color gradient.
    # Keep each workload deterministic and independent of the user's library.
    for name, w, h, flat in [
        ("icon", 64, 64, False),
        ("badge", 160, 128, True),
        ("gradient", 256, 256, True),
    ]:
        y, x = np.mgrid[:h, :w]
        x = (x + 0.5) / w
        y = (y + 0.5) / h
        d = (x - 0.5) ** 2 + (y - 0.5) ** 2
        pixels = np.full((h, w, 4), 255, np.uint8)
        pixels[d < 0.45**2, :3] = [24, 27, 48]
        fill = d < 0.405**2
        if name == "gradient":
            pixels[fill, :3] = np.column_stack(
                [186 + 65 * x[fill], 113 + 97 * y[fill], 21 + 52 * x[fill] * y[fill]]
            )
        else:
            pixels[fill, :3] = [246, 179, 24]
        for cx in (0.33, 0.67):
            pixels[(x - cx) ** 2 + (y - 0.39) ** 2 < 0.096**2, :3] = [24, 27, 48]
            pixels[(x - cx + 0.024) ** 2 + (y - 0.365) ** 2 < 0.035**2, :3] = 255
        pixels[((x - 0.5) / 0.21) ** 2 + ((y - 0.665) / 0.092) ** 2 < 1, :3] = [
            197,
            32,
            54,
        ]
        source = {
            "kind": "art",
            "rows": h,
            "cols": w,
            "rgba": base64.b64encode(pixels).decode(),
        }
        settings = defaults(source, "badge")
        settings.update(inlay=flat, softEdges=flat)
        yield name, {"kind": "product", "version": 1, "settings": settings}


def trace_args(project):
    p = project["settings"]
    return (
        json.dumps(p["source"], sort_keys=True),
        p["angle"],
        p["background"],
        p["tolerance"],
        p["colors"],
        p["size"],
        p["smooth"],
        p["tilt"],
        p["softEdges"],
    )


def paths(profiles):
    return [
        (color, [p.tobytes() for p in region.to_polygons()])
        for region, color in profiles
    ]


def clear():
    generate.cache_clear()
    tracing.trace.cache_clear()


def measure(rounds, run, signature):
    values = {"python": [], "rust": []}
    expected = None
    for trial in range(rounds + 1):
        for mode in list(values) if trial % 2 == 0 else list(reversed(values)):
            with patch.dict(os.environ, LAYERANVIL_TRACE=mode):
                clear()
                start = perf_counter_ns()
                result = run()
                ms = (perf_counter_ns() - start) / 1e6
                actual = signature(result)
                if expected is None:
                    expected = actual
                elif actual != expected:
                    raise ValueError("Artwork output differs from Python reference")
                del result
                if trial:
                    values[mode].append(ms)
    times = {name: median(data) for name, data in values.items()}
    ratio = times["python"] / times["rust"]
    print(
        f" Python {times['python']:8.3f} ms  Rust {times['rust']:8.3f} ms  {ratio:.2f}x"
    )
    return {"samples_ms": values, "median_ms": times, "speedup": ratio}


def benchmark(project, rounds):
    args = trace_args(project)
    p = project["settings"]
    image = tracing.raster(p["source"])
    with patch.dict(os.environ, LAYERANVIL_TRACE="python"):
        clear()
        mask = tracing.ink(image, args[2], args[3])
        samples = image[:, :, :3][mask]
        if json.loads(produce(project))["report"]["issue"]:
            raise ValueError("Invalid benchmark design")
    yy, xx = np.where(mask)
    cropped = mask[yy.min() : yy.max() + 1, xx.min() : xx.max() + 1]
    scale = p["size"] / max(cropped.shape)

    def contour():
        section = tracing.outline(
            cropped, scale, p["smooth"] * (0.56 if args[-1] else 1)
        )
        return tracing.soften(section, scale) if args[-1] else section

    results = {}
    for name, run, signature in [
        (
            "background",
            lambda: tracing.ink(image, args[2], args[3]),
            lambda a: a.tobytes(),
        ),
        (
            "segmentation",
            lambda: tracing.reduce_colors(samples, args[4], args[-1]),
            lambda a: (a[0].tobytes(), a[1]),
        ),
        (
            "contour_runs",
            lambda: tracing.rectangles(cropped, scale),
            lambda r: [p.tobytes() for p in r],
        ),
        ("silhouette", contour, lambda a: [p.tobytes() for p in a.to_polygons()]),
        ("full_trace", lambda: tracing.trace(*args), paths),
        ("uncached_preview", lambda: produce(project), lambda b: b),
    ]:
        print(f"  {name:20}", end="", flush=True)
        results[name] = measure(rounds, run, signature)
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if tracing.ink_mask is None:
        parser.error("Run python -m tools.build_native first")
    cases = {}
    with patch.dict(os.environ, LAYERANVIL_STL="rust", LAYERANVIL_3MF="rust"):
        for name, project in designs():
            print(name)
            cases[name] = benchmark(project, args.rounds)
        items = dict(presets())["Sprout"]["settings"]["items"]
        print("Sprout front view", end="", flush=True)
        cases["front_view"] = measure(
            args.rounds,
            lambda: tracing.render(items, 17, tilt=9),
            lambda a: (a.shape, a.tobytes()),
        )
    if args.json:
        report = {
            "python": platform.python_version(),
            "platform": platform.platform(),
            "numpy": np.__version__,
            "rounds": args.rounds,
            "cases": cases,
        }
        args.json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
