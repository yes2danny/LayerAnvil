"""Compare one, two and automatic LayerAnvil worker budgets in fresh processes."""

import argparse
import hashlib
import json
import os
import platform
import subprocess
import sys
from contextlib import ExitStack
from pathlib import Path
from statistics import median
from time import perf_counter_ns


def digest(data):
    return hashlib.sha256(data).hexdigest()


def worker():
    from forge._layeranvil_mesh import mesh_xml

    from forge import WORKERS, parallel, stl, tracing
    from forge.workshop import produce
    from tools import benchmark_3mf as mesh
    from tools import benchmark_trace as art

    parallel.start()
    try:
        ready = parallel.ready(wait=True)
        models = {p["kind"]: p for p in mesh.designs()}
        drawings = dict(art.designs())
        fixtures = {}
        for name, project in models.items():
            model = stl.load(produce(project, "/stl"))
            fixtures[name] = (model, model.vertices.tobytes(), model.faces.tobytes())
        print(json.dumps({"workers": WORKERS, "contours_ready": ready}), flush=True)
        for line in sys.stdin:
            name, stage = json.loads(line)
            if name in models:
                project = models[name]
                model, vertices, faces = fixtures[name]
            else:
                project = drawings[name]
                args = art.trace_args(project)

            if stage in ("preview", "trace"):
                art.clear()
            if stage == "plate":
                produce(project)
            start = perf_counter_ns()
            if stage == "write":
                result = stl.dump(model)
            elif stage == "check":
                result = stl.check(model)
            elif stage == "xml":
                result = mesh_xml(vertices, faces)
            elif stage == "trace":
                result = tracing.trace(*args)
            elif stage == "preview":
                result = produce(project)
            elif stage == "plate":
                result = produce(project, "/plate")
            else:
                raise ValueError(stage)
            elapsed = (perf_counter_ns() - start) / 1e6
            if stage == "plate":
                signature = {
                    key: digest(value) for key, value in mesh.members(result).items()
                }
            elif stage == "trace":
                signature = [
                    (color, list(map(digest, rings)))
                    for color, rings in art.paths(result)
                ]
            elif stage == "check":
                if not result.is_volume:
                    raise ValueError("Invalid benchmark mesh")
                signature = list(result)
            else:
                signature = digest(result)
            print(json.dumps([elapsed, signature]), flush=True)
            del result
    finally:
        parallel.stop()


def receive(process):
    line = process.stdout.readline()
    if not line:
        raise RuntimeError(f"Benchmark process exited with status {process.wait()}")
    return json.loads(line)


def measure(processes, name, stage, rounds):
    times = {mode: [] for mode in processes}
    modes = list(processes)
    expected = None
    for i in range(rounds + 1):
        # Alternate the order, discard one warmup per process.
        offset = i % len(modes)
        order = modes[offset:] + modes[:offset]
        for mode in order if i % 2 == 0 else reversed(order):
            child = processes[mode]
            child.stdin.write(json.dumps([name, stage]) + "\n")
            child.stdin.flush()
            elapsed, signature = receive(child)
            if expected is None:
                expected = signature
            elif signature != expected:
                raise ValueError(f"Output differs for {mode} workers on {name}/{stage}")
            if i:
                times[mode].append(elapsed)
    ms = {mode: median(samples) for mode, samples in times.items()}
    speedup = ms["1"] / ms["auto"]
    print(
        f"{name:10} {stage:8} {ms['1']:9.3f} {ms['2']:9.3f} {ms['auto']:9.3f} {speedup:6.2f}x",
        flush=True,
    )
    return {"samples_ms": times, "median_ms": ms, "speedup": speedup}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--json", type=Path)
    parser.add_argument("--worker", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker:
        worker()
        return
    if args.rounds < 1:
        parser.error("--rounds must be positive")

    info, cases, processes = {}, {}, {}
    with ExitStack() as stack:
        for mode in ("1", "2", "auto"):
            env = dict(
                os.environ,
                LAYERANVIL_THREADS=mode,
                LAYERANVIL_3MF="rust",
                LAYERANVIL_STL="rust",
                LAYERANVIL_TRACE="rust",
            )
            child = stack.enter_context(
                subprocess.Popen(
                    [sys.executable, "-m", "tools.benchmark_parallel", "--worker"],
                    env=env,
                    stdin=subprocess.PIPE,
                    stdout=subprocess.PIPE,
                    text=True,
                )
            )
            stack.callback(child.stdin.close)
            info[mode] = receive(child)
            processes[mode] = child
        print(info)
        print("Case       Stage          1         2      auto    gain")
        for name in ("keychain", "creature", "relief", "icon", "badge", "gradient"):
            stages = (
                ("trace", "preview")
                if name in ("icon", "badge", "gradient")
                else ("write", "check", "xml", "plate", "preview")
            )
            cases[name] = {
                stage: measure(processes, name, stage, args.rounds) for stage in stages
            }
    if args.json:
        report = {
            "python": platform.python_version(),
            "platform": platform.platform(),
            "rounds": args.rounds,
            "modes": info,
            "cases": cases,
        }
        args.json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
