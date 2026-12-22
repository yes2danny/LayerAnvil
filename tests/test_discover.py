import http.client
import json
import tempfile
import threading
import unittest
from http.server import ThreadingHTTPServer
from io import BytesIO
from pathlib import Path
from unittest.mock import patch
from zipfile import ZIP_DEFLATED, ZipFile

from forge import discover, studio


def project(settings=b"{}", sliced=False, objects=None):
    buf = BytesIO()
    with ZipFile(buf, "w", ZIP_DEFLATED) as z:
        z.writestr("3D/3dmodel.model", b"<model/>")
        if settings is not None:
            z.writestr(discover.SETTINGS, settings)
        if objects is not None:
            z.writestr(discover.OBJECTS, objects)
        if sliced:
            z.writestr("Metadata/plate_1.gcode", b"")
    return buf.getvalue()


class DiscoverTests(unittest.TestCase):
    def test_canonical(self):
        for prefix in (
            "makerworld.com",
            "https://www.makerworld.com/en",
            "https://makerworld.com/zh-CN",
        ):
            with self.subTest(prefix=prefix):
                self.assertEqual(
                    discover.selection(
                        prefix + "/models/123-sprout?from=app#profileId-456"
                    ),
                    {"model": "123", "profile": "456"},
                )
        self.assertEqual(
            discover.selection("makerworld.com/models/2/")["profile"], None
        )
        self.assertEqual(
            discover.selection("makerworld.com/models/2#profileId=7")["profile"], "7"
        )

    def test_bad_links_never_downgrade_to_another_profile(self):
        for link in (
            "https://makerworld.com.example.org/models/2",
            "https://makerworld.com@localhost/models/2",
            "http://makerworld.com/models/2",
            "makerworld.com/models/2#profileId-123oops",
            "https://makerworld.com/models/2?profileId=5",
            "makerworld.com/models/0",
            "makerworld.com/models/1/other",
            "makerworld.com/models/1#other",
            "file:///test",
            None,
        ):
            with self.subTest(link=link), self.assertRaises(ValueError):
                discover.selection(link)

    def test_optional_companion_is_fixed_and_requires_marker(self):
        with patch.object(discover.http.client, "HTTPConnection") as connection:
            client = connection.return_value
            resp = client.getresponse.return_value
            resp.status = 200
            resp.getheader.return_value = None
            self.assertFalse(discover.companion_ready())
            connection.assert_called_once_with("127.0.0.1", 18483, timeout=1)
            client.request.assert_called_once_with("GET", "/health")
            resp.getheader.return_value = "1"
            self.assertTrue(discover.companion_ready())
            resp.status = 302
            self.assertFalse(discover.companion_ready())
            client.request.side_effect = ConnectionRefusedError
            self.assertFalse(discover.companion_ready())

    def test_known_presets_only(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            self.assertEqual(discover.installed_presets(root), [])
            (root / "machine").mkdir()
            (root / "machine" / "private.json").touch()
            (root / "machine" / (discover.MACHINE + ".json")).touch()
            self.assertEqual(discover.installed_presets(root), [discover.MACHINE])

    def test_inspect_never_echoes_other_settings(self):
        settings = {
            "wall_loops": 5,
            "filament_type": ["PLA", "PETG"],
            "custom_gcode": "ignored",
            "support_remove_small_overhang": "0",
            "printer_settings_id": discover.MACHINE,
        }
        data = project(json.dumps(settings).encode())
        report = discover.review(data)
        self.assertEqual(report["wall_loops"], "5")
        self.assertEqual(report["filament_type"], "PLA, PETG")
        self.assertEqual(report["support_remove_small_overhang"], "0")
        self.assertNotIn("ignored", json.dumps(report))

    def test_object_settings_override_project_defaults(self):
        meta = b'<config><object id="2"><metadata key="enable_support" value="1"/><metadata key="name" value="private"/></object></config>'
        report = discover.review(project(b'{"enable_support":"0"}', objects=meta))
        self.assertEqual(report["enable_support"], "0")
        self.assertEqual(
            report["objects"], [{"object": "2", "values": {"enable_support": "1"}}]
        )
        self.assertIsNone(
            discover.review(project(None, objects=meta))["printer_settings_id"]
        )
        with self.assertRaises(ValueError):
            discover.review(project(objects=b"<!DOCTYPE config><config/>"))

    def test_invalid_files_and_sliced_jobs(self):
        for data in (
            b"not a zip",
            project(None),
            project(b"[]"),
            project(b"broken"),
            project(sliced=True),
            project(b" " * (discover.MAX_METADATA + 1)),
        ):
            with self.assertRaises((ValueError, TypeError)):
                discover.review(data)

    def test_http_review_requires_local_origin_and_binary(self):
        with ThreadingHTTPServer(("127.0.0.1", 0), studio.Handler) as server:
            server.url = f"http://127.0.0.1:{server.server_port}"
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                binary = "application/octet-stream"
                for origin, mime, expect in [
                    (server.url, binary, 200),
                    ("https://makerworld.com", binary, 403),
                    (server.url, "application/json", 403),
                ]:
                    conn = http.client.HTTPConnection(
                        "127.0.0.1", server.server_port, timeout=3
                    )
                    try:
                        conn.request(
                            "POST",
                            "/discover/review",
                            project(b'{"wall_loops":"5"}'),
                            {"Origin": origin, "Content-Type": mime},
                        )
                        res = conn.getresponse()
                        self.assertEqual(res.status, expect)
                        if expect == 200:
                            self.assertEqual(json.loads(res.read())["wall_loops"], "5")
                    finally:
                        conn.close()
            finally:
                server.shutdown()
                thread.join()
