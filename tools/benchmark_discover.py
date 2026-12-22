"""Measure the local review endpoint with an in-memory, synthetic 3MF upload."""

import argparse
import gc
import json
import statistics
import threading
import time
import tracemalloc
from http.client import HTTPConnection
from http.server import ThreadingHTTPServer
from io import BytesIO
from zipfile import ZipFile

from forge.studio import Handler


def sample(mebibytes):
    buf = BytesIO()
    with ZipFile(buf, "w") as z:
        z.writestr(
            "3D/3dmodel.model", b"<model>" + b" " * (mebibytes << 20) + b"</model>"
        )
        z.writestr(
            "Metadata/project_settings.config",
            b'{"wall_loops":"5","enable_support":"0"}',
        )
        z.writestr(
            "Metadata/model_settings.config",
            b'<config><object id="2"><metadata key="enable_support" value="1"/></object></config>',
        )
    return buf.getvalue()


def trial(server, body):
    client = HTTPConnection(*server.server_address, timeout=30)
    try:
        client.request(
            "POST",
            "/discover/review",
            body,
            {
                "Content-Type": "application/octet-stream",
                "Origin": server.url,
            },
        )
        response = client.getresponse()
        result = json.loads(response.read())
        if (
            response.status != 200
            or result["wall_loops"] != "5"
            or result["objects"][0]["values"]["enable_support"] != "1"
        ):
            raise ValueError("Unexpected review result")
    finally:
        client.close()


def measure(size, rounds):
    body = sample(size)
    timings = []
    peaks = []
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.url = f"http://127.0.0.1:{server.server_port}"
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            trial(server, body)
            for _ in range(rounds):
                start = time.perf_counter()
                trial(server, body)
                timings.append(1000 * (time.perf_counter() - start))
            for _ in range(rounds):
                gc.collect()
                tracemalloc.start()
                try:
                    trial(server, body)
                    peaks.append(tracemalloc.get_traced_memory()[1])
                finally:
                    tracemalloc.stop()
        finally:
            server.shutdown()
            thread.join()
    return {
        "input_bytes": len(body),
        "rounds": rounds,
        "median_ms": round(statistics.median(timings), 2),
        "median_peak_python_bytes": statistics.median(peaks),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("Choose at least one round")
    print(json.dumps([measure(size, args.rounds) for size in (1, 32)], indent=2))
