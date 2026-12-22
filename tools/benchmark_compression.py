"""Compare ZIP compression with the same native geometry and cached preview."""

import argparse
import json
import os
import platform
import zlib
from pathlib import Path
from statistics import median
from time import perf_counter_ns
from unittest.mock import patch

from forge import WORKERS, compression
from forge.workshop import produce
from tools.benchmark_3mf import designs, members


def unpack(blob):
    return {
        name: members(body) if name.endswith(".3mf") else body
        for name, body in members(blob).items()
    }


def measure(rounds, operation, verify):
    samples = {"python": [], "rust": []}
    sizes = {key: [] for key in samples}
    for trial in range(rounds + 1):
        for mode in list(samples) if trial % 2 == 0 else reversed(samples):
            with patch.dict(os.environ, LAYERANVIL_COMPRESSION=mode):
                start = perf_counter_ns()
                blob = operation(mode)
                ms = (perf_counter_ns() - start) / 1e6
            if not verify(blob):
                raise ValueError(f"{mode} output differs from the original export")
            if trial:
                samples[mode].append(ms)
                sizes[mode].append(len(blob))
    times = {k: median(v) for k, v in samples.items()}
    size = {k: median(v) for k, v in sizes.items()}
    ratio = times["python"] / times["rust"]
    delta = 100 * (size["rust"] / size["python"] - 1)
    print(
        f" {times['python']:8.3f} -> {times['rust']:8.3f} ms  {ratio:5.2f}x   {size['python']:10,.0f} -> {size['rust']:10,.0f} B  {delta:+.2f}%"
    )
    return {
        "samples_ms": samples,
        "median_ms": times,
        "speedup": ratio,
        "bytes": size,
        "size_change_percent": delta,
    }


def benchmark(project, rounds):
    with patch.dict(os.environ, LAYERANVIL_COMPRESSION="python"):
        report = json.loads(produce(project))["report"]
        plate = members(produce(project, "/plate"))
        kit = unpack(produce(project, "/bundle"))
    model = plate["3D/3dmodel.model"]

    def compress(mode):
        if mode == "python":
            encoder = zlib.compressobj(6, zlib.DEFLATED, -15)
            return encoder.compress(model) + encoder.flush()
        return compression.deflate_bytes(model, 5)

    def valid(stream):
        decoder = zlib.decompressobj(-15)
        return (
            decoder.decompress(stream) == model
            and decoder.eof
            and not decoder.unused_data
        )

    print(f"{project['kind']} ({report['triangles']:,} faces)")
    result = {"faces": report["triangles"], "xml_bytes": len(model)}
    for label, operation, verify in [
        ("deflate", compress, valid),
        ("plate", lambda _: produce(project, "/plate"), lambda b: members(b) == plate),
        ("bundle", lambda _: produce(project, "/bundle"), lambda b: unpack(b) == kit),
    ]:
        print(f"  {label:9}", end="", flush=True)
        result[label] = measure(rounds, operation, verify)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if compression.deflate_bytes is None:
        parser.error("Run python -m tools.build_native first")
    with patch.dict(os.environ, LAYERANVIL_STL="rust", LAYERANVIL_3MF="rust"):
        result = {
            "workers": WORKERS,
            "python": platform.python_version(),
            "platform": platform.platform(),
            "zlib": zlib.ZLIB_RUNTIME_VERSION,
            "rounds": args.rounds,
            "cases": {p["kind"]: benchmark(p, args.rounds) for p in designs()},
        }
    if args.json:
        args.json.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
