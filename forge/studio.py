"""Local, dependency-free HTTP front end for the CAD generator."""

import base64
import json
import os
import webbrowser
from dataclasses import asdict
from functools import lru_cache
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Lock
from zipfile import ZIP_DEFLATED, ZipFile

from . import discover, parallel, tracing
from .build import build_project
from .catalog import library, remember
from .compression import write_member
from .project import Project
from .workshop import produce

ROOT = Path(__file__).resolve().parent.parent
ASSETS = {
    "/": "home.html",
    "/discover": "discover.html",
    "/discover.css": "discover.css",
    "/discover.js": "discover.js",
    "/anvil.svg": "anvil.svg",
    "/orbit": "index.html",
    "/generate": "generate.html",
    "/generate.js": "generate.js",
    "/precision.js": "precision.js",
    "/precision.css": "precision.css",
    "/cuts.css": "cuts.css",
    "/cuts.js": "cuts.js",
    "/recovery.js": "recovery.js",
    "/shelf.js": "shelf.js",
    "/generate.css": "generate.css",
    "/make": "make.html",
    "/make.js": "make.js",
    "/home.js": "home.js",
    "/makers.css": "makers.css",
    **{
        "/" + name + ".png": name + ".png"
        for name in ["keychain", "builder", "creature", "relief", "orbit"]
    },
    "/app.js": "app.js",
    "/style.css": "style.css",
    "/viewer.js": "viewer.js",
    "/route.js": "route.js",
}


build_lock = Lock()
NEW = {
    "/discover/status": "application/json",
    "/discover/selection": "application/json",
    "/discover/review": "application/json",
    "/cut-preview": "application/json",
    "/cut-export": "application/zip",
    "/recovery": "application/json",
    "/remember": "application/json",
    "/library": "application/json",
    "/collection": "application/zip",
    "/inspect": "application/json",
    "/preview": "application/json",
    "/support-preview": "application/json",
    "/stl": "model/stl",
    "/plate": "model/3mf",
    "/ams": "model/3mf",
    "/bundle": "application/zip",
}
EXPORTS = {
    "/kit": ("application/zip", None),
    "/fit": ("model/3mf", "01-fit.3mf"),
    "/box": ("model/3mf", "02-orbit.3mf"),
    "/card": ("text/html; charset=utf-8", "SPOILER.html"),
}


@lru_cache(maxsize=4)
def compile_project(project):
    with TemporaryDirectory() as folder:
        report = build_project(folder, project)
        maze = project.maze()
        result = {
            "report": report,
            "project": asdict(project),
            "path": maze.path,
            "edges": maze.edges,
            "rows": maze.rows,
        }
        files = {f.name: f.read_bytes() for f in Path(folder).iterdir()}
        for key in ("core", "lid"):
            result[key] = base64.b64encode(files[f"02-orbit-{key}.stl"]).decode("ascii")
        return json.dumps(result).encode(), files


def render_request(data, endpoint="/build"):
    if endpoint == "/discover/status":
        return json.dumps(
            {
                "ready": discover.companion_ready(),
                "presets": discover.installed_presets(),
            }
        ).encode()
    if endpoint == "/discover/selection":
        return json.dumps(discover.selection(data.get("url"))).encode()
    if endpoint == "/discover/review":
        return json.dumps(discover.review(data)).encode()
    if endpoint == "/library":
        return json.dumps(library(data)).encode()
    if endpoint == "/recovery":
        from .recovery import recovery

        return recovery(data)
    if endpoint in NEW:
        with build_lock:
            if endpoint in ("/cut-preview", "/cut-export"):
                from .cuts import cut_project

                return cut_project(data, endpoint)
            if endpoint == "/remember":
                return json.dumps(remember(data)).encode()
            return produce(data, endpoint)
    project = Project.load(data)
    with build_lock:
        preview, files = compile_project(project)
    if endpoint == "/build":
        return preview
    if endpoint == "/kit":
        stream = BytesIO()
        with ZipFile(stream, "w", ZIP_DEFLATED) as z:
            for name, content in files.items():
                write_member(z, name, content)
        return stream.getvalue()
    return files[EXPORTS[endpoint][1]]


class Handler(BaseHTTPRequestHandler):
    def respond(self, content, mime):
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(content)))
        self.send_header("Cache-Control", "no-store")
        self.send_header(
            "Content-Security-Policy",
            "default-src 'self'; img-src 'self' data:; frame-ancestors 'none'",
        )
        self.end_headers()
        try:
            self.wfile.write(content)
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
            # Moving the cutting plane cancels an earlier preview in flight.
            self.close_connection = True

    def do_GET(self):
        route = self.path.partition("?")[0]
        if route not in ASSETS:
            return self.send_error(404)
        if route == "/generate" and tracing.native():
            parallel.start()
        name = ASSETS[route]
        if name.endswith((".png", ".svg")):
            mime = "image/svg+xml" if name.endswith(".svg") else "image/png"
            return self.respond((ROOT / "forge/web" / name).read_bytes(), mime)
        mime = {"js": "text/javascript", "css": "text/css", "html": "text/html"}[
            name.split(".")[-1]
        ]
        self.respond(
            (ROOT / "forge" / "web" / name).read_bytes(), mime + "; charset=utf-8"
        )

    def do_POST(self):
        is_review = self.path == "/discover/review"
        expected = "application/octet-stream" if is_review else "application/json"
        if (
            self.path not in ("/build", *EXPORTS, *NEW)
            or self.headers.get("Origin") != self.server.url
            or self.headers.get_content_type() != expected
        ):
            return self.send_error(403)
        try:
            length = int(self.headers.get("Content-Length", "0"))
            limit = (
                discover.MAX_PROJECT
                if is_review
                else (12_000_000 if self.path in NEW else 8192)
            )
            if not 0 < length <= limit:
                return self.send_error(400)
            raw = self.rfile.read(length)
            data = raw if is_review else json.loads(raw)
            if (
                isinstance(data, dict)
                and data.get("kind") == "product"
                and tracing.native()
            ):
                parallel.start()
            result = render_request(data, self.path)
        except (
            AttributeError,
            ValueError,
            TypeError,
            KeyError,
            RuntimeError,
            IndexError,
            OverflowError,
            RecursionError,
        ) as exc:
            self.send_response(400)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.end_headers()
            self.wfile.write(str(exc).encode())
            return
        if self.path in NEW:
            return self.respond(result, NEW[self.path])
        self.respond(
            result,
            "application/json" if self.path == "/build" else EXPORTS[self.path][0],
        )


def main(*, open_url=None):
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.url = f"http://127.0.0.1:{server.server_port}"
        print("LayerAnvil at", server.url, "- Ctrl+C to stop", flush=True)
        if open_url is not None:
            open_url(server.url)
        elif not (
            os.environ.get("LAYERANVIL_NO_BROWSER")
            or os.environ.get("OPENFORGE_NO_BROWSER")
        ):
            webbrowser.open(server.url)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
        finally:
            parallel.stop()


if __name__ == "__main__":
    main()
