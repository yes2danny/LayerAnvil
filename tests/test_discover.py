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
            "makerworld.com/models/1-slug%23profileId-9",
            "makerworld.com/models/1?%70rofileID=9",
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

    def test_partial_overrides_are_scoped_to_the_object_or_part(self):
        meta = b"""<config>
          <object id="2">
            <metadata key="enable_support" value="true"/>
            <metadata key="bridge_no_support" value="0"/>
            <part id="3">
              <metadata key="enable_support" value="false"/>
              <metadata key="source_file" value="private"/>
            </part>
            <part id="4"><metadata key="support_on_build_plate_only" value="1"/></part>
          </object>
          <object id="5"><metadata key="support_critical_regions_only" value="0"/></object>
          <plate><metadata key="enable_support" value="1"/></plate>
        </config>"""
        report = discover.review(
            project(b'{"enable_support":false,"bridge_no_support":true}', objects=meta)
        )
        self.assertEqual(report["enable_support"], "0")
        self.assertEqual(report["bridge_no_support"], "1")
        self.assertEqual(
            report["objects"],
            [
                {
                    "object": "2",
                    "values": {"enable_support": "1", "bridge_no_support": "0"},
                },
                {"object": "2", "part": "3", "values": {"enable_support": "0"}},
                {
                    "object": "2",
                    "part": "4",
                    "values": {"support_on_build_plate_only": "1"},
                },
                {"object": "5", "values": {"support_critical_regions_only": "0"}},
            ],
        )

    def test_display_does_not_shift_slots_or_hide_more_than_eight_colors(self):
        settings = {
            "nozzle_diameter": [None, 0.4],
            "filament_type": ["PLA"] * 8 + ["Support PLA"],
        }
        report = discover.review(project(json.dumps(settings).encode()))
        self.assertEqual(report["nozzle_diameter"], "?, 0.4")
        self.assertEqual(report["filament_type"], ", ".join(settings["filament_type"]))

    def test_conflicting_or_missing_support_settings_are_rejected(self):
        for second in (b' value="0"', b""):
            xml = (
                b'<config><object id="1"><metadata key="enable_support" value="1"/>'
                b'<metadata key="enable_support"' + second + b"/></object></config>"
            )
            with self.assertRaisesRegex(ValueError, "conflicting"):
                discover.review(project(objects=xml))

    def test_settings_members_accept_case_variants_but_reject_duplicates(self):
        buf = BytesIO()
        with ZipFile(buf, "w") as archive:
            archive.writestr("3D/3dmodel.model", b"<model/>")
            archive.writestr(discover.SETTINGS.lower(), b'{"layer_height":"0.16"}')
        self.assertEqual(discover.review(buf)["layer_height"], "0.16")
        with ZipFile(buf, "a") as archive:
            archive.writestr(discover.SETTINGS, b'{"layer_height":"0.20"}')
        with self.assertRaisesRegex(ValueError, "exactly one"):
            discover.review(buf)

    def test_duplicate_fields_cannot_hide_support_settings(self):
        with self.assertRaisesRegex(ValueError, "Duplicate field"):
            discover.review(project(b'{"enable_support":"0","enable_support":"1"}'))

    def test_seekable_upload_bypasses_geometry_and_stays_open(self):
        class MeteredStream(BytesIO):
            read_bytes = 0

            def read(self, size=-1):
                chunk = super().read(size)
                self.read_bytes += len(chunk)
                return chunk

        upload = MeteredStream()
        with ZipFile(upload, "w") as z:
            z.writestr("3D/3dmodel.model", b"x" * 1024 * 1024)
            z.writestr(discover.SETTINGS, b'{"wall_loops": 3}')
        self.assertEqual(discover.review(upload)["wall_loops"], "3")
        self.assertFalse(upload.closed)
        self.assertLess(upload.read_bytes, 128 * 1024)
        with (
            patch.object(discover, "MAX_PROJECT", 256),
            self.assertRaisesRegex(ValueError, "64 MiB"),
        ):
            discover.review(upload)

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
