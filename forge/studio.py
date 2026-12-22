"""Local, dependency-free HTTP front end for the CAD generator."""

import base64
import json
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile

from .build import build
from .maze import LEVELS, generate

ROOT = Path(__file__).resolve().parent.parent
ASSETS = {"/": "index.html", "/app.js": "app.js", "/style.css": "style.css"}


def render_request(data):
    seed, level, gap = data["seed"], data["level"], data["gap"]
    if type(seed) is not int or not 0 <= seed <= 999999999 or level not in LEVELS:
        raise ValueError("Choose a seed from 0 to 999999999 and a listed difficulty.")
    if type(gap) not in (float, int) or not 0.25 <= gap <= 0.55:
        raise ValueError("Choose a clearance from 0.25 to 0.55 mm.")

    def encode(blob):
        return base64.b64encode(blob).decode("ascii")

    with TemporaryDirectory() as folder:
        report = build(folder, seed, level, gap)
        result = {"report": report, "path": generate(seed, level).path}
        for key in ("core", "lid"):
            result[key] = encode((Path(folder) / f"02-orbit-{key}.stl").read_bytes())
        stream = BytesIO()
        with ZipFile(stream, "w", ZIP_DEFLATED) as archive:
            for f in Path(folder).iterdir():
                archive.write(f, f.name)
        result["kit"] = encode(stream.getvalue())
        return json.dumps(result).encode()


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
        self.wfile.write(content)

    def do_GET(self):
        if self.path not in ASSETS:
            return self.send_error(404)
        name = ASSETS[self.path]
        mime = {"js": "text/javascript", "css": "text/css", "html": "text/html"}[
            name.split(".")[-1]
        ]
        self.respond(
            (ROOT / "forge" / "web" / name).read_bytes(), mime + "; charset=utf-8"
        )

    def do_POST(self):
        if (
            self.path != "/build"
            or self.headers.get("Origin") != self.server.url
            or self.headers.get_content_type() != "application/json"
        ):
            return self.send_error(403)
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 1024:
                return self.send_error(400)
            result = render_request(json.loads(self.rfile.read(length)))
        except (ValueError, TypeError, KeyError, RuntimeError) as exc:
            return self.send_error(400, str(exc))
        self.respond(result, "application/json")


def main():
    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.url = f"http://127.0.0.1:{server.server_port}"
        print("OpenForge at", server.url, "• Ctrl+C to stop", flush=True)
        webbrowser.open(server.url)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
