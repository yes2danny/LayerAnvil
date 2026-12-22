import json
import os
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
from uuid import uuid4

from forge.recovery import _folder, recovery
from forge.studio import render_request


class TestRecovery(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name) / "recovery"
        env = patch.dict(os.environ, LAYERANVIL_RECOVERY_DIR=str(self.folder))
        env.start()
        self.addCleanup(env.stop)
        self.session = str(uuid4())
        self.design = {
            "version": 1,
            "kind": "product",
            "name": "Café",
            "settings": {"regionPaints": {"spot": "#abcdef"}},
        }

    def call(self, action, **data):
        payload = render_request(dict(action=action, **data), "/recovery")
        self.assertIsInstance(payload, bytes)
        return json.loads(payload)

    def save(self, slot, project, session=None):
        result = self.call(
            "save", slot=slot, session=session or self.session, project=project
        )
        self.assertEqual(result, {})

    def test_existing_draft_location_and_legacy_configuration(self):
        root = self.folder.parent
        with patch.dict(
            os.environ,
            {"LOCALAPPDATA": str(root), "XDG_STATE_HOME": str(root)},
            clear=True,
        ):
            self.assertEqual(_folder(), root / "LayerAnvil" / "Recovery")
            prior = root / "OpenForge" / "Recovery"
            prior.mkdir(parents=True)
            self.assertEqual(_folder(), prior)
            self.save("product", self.design)
            self.assertEqual(self.call("open", slot="product"), self.design)
            os.environ["OPENFORGE_RECOVERY_DIR"] = str(self.folder)
            self.assertEqual(_folder(), self.folder)
            os.environ["LAYERANVIL_RECOVERY_DIR"] = str(root / "custom")
            self.assertEqual(_folder(), root / "custom")

    def test_list_and_open_every_tool(self):
        self.assertEqual(self.call("list"), [])
        self.assertFalse(self.folder.exists())
        projects = {
            "product": self.design,
            "color": self.design,
            "orbit": {"level": "classic", "seed": 21, "gap": 0.35},
        }
        for slot in ("builder", "keychain", "relief", "creature"):
            projects[slot] = {"kind": slot, "settings": {}, "version": 1}
        for slot, value in projects.items():
            self.save(slot, value)
        rows = self.call("list")
        self.assertEqual({row["slot"] for row in rows}, set(projects))
        self.assertEqual(rows, sorted(rows, key=lambda r: -r["updated"]))
        for row in rows:
            self.assertEqual(set(row), {"slot", "updated", "name"})
            self.assertGreater(row["updated"], 1_000_000_000_000)
            self.assertIsInstance(row["updated"], int)
            if row["slot"] in ("product", "color"):
                self.assertEqual(row["name"], "Café")
            self.assertEqual(self.call("open", slot=row["slot"]), projects[row["slot"]])

    def test_corrupt_generation_falls_back_and_can_be_replaced(self):
        with patch("forge.recovery.time.time_ns", return_value=1_000_000):
            for n in range(4):
                self.save("product", dict(self.design, name=str(n)))
        files = list(self.folder.iterdir())
        self.assertEqual(len(files), 2)
        newest = next(path for path in files if b'"name":"3"' in path.read_bytes())
        newest.write_bytes(newest.read_bytes().replace(b'"3"', b'"4"'))
        self.assertEqual(self.call("list")[0]["name"], "2")
        self.assertEqual(self.call("open", slot="product")["name"], "2")
        self.save("product", self.design)
        self.assertEqual(self.call("open", slot="product"), self.design)
        for path in files:
            path.write_bytes(b"truncated")
        self.assertEqual(self.call("list"), [])
        with self.assertRaises(ValueError):
            self.call("open", slot="product")

    def test_discard_is_scoped_to_slot_and_optional_session(self):
        other = str(uuid4())
        self.save("product", self.design)
        self.save("color", self.design)
        changed = dict(self.design, name="Another tab")
        self.save("color", changed, other)
        self.call("discard", slot="color", session=self.session)
        self.assertEqual(self.call("open", slot="color"), changed)
        self.call("discard", slot="color", session=other)
        self.assertEqual([r["slot"] for r in self.call("list")], ["product"])
        self.save("product", changed)
        self.assertEqual(self.call("discard", slot="product"), {})
        self.assertEqual(self.call("list"), [])

    def test_bad_inputs_and_size_limit_leave_good_data_intact(self):
        self.save("product", self.design)
        valid = {
            "action": "save",
            "slot": "product",
            "project": self.design,
            "session": self.session,
        }
        for changes in (
            {"slot": "../outside"},
            {"slot": "C:\\outside", "action": "discard"},
            {"slot": []},
            {"action": "write"},
            {"session": "bad"},
            {"action": "discard", "session": None},
            {"project": None},
            {"project": dict(self.design, kind="orbit")},
            {"project": dict(self.design, version=True)},
            {"project": dict(self.design, settings=[])},
            {"project": dict(self.design, settings={"size": float("nan")})},
        ):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                recovery(valid | changes)
        with patch("forge.recovery.MAX_BYTES", 64), self.assertRaises(ValueError):
            recovery(valid)
        self.assertEqual(self.call("open", slot="product"), self.design)

    def test_failed_write_preserves_originals_and_cleans_up(self):
        self.save("product", self.design)
        original = self.folder / "saved.forge.json"
        original.write_bytes(b"customer copy")
        with (
            patch("forge.recovery.os.replace", side_effect=PermissionError),
            self.assertRaises(ValueError),
        ):
            self.save("product", dict(self.design, name="Unwritten"))
        self.assertEqual(self.call("open", slot="product"), self.design)
        self.call("discard", slot="product")
        self.assertEqual(list(self.folder.iterdir()), [original])
        self.assertEqual(original.read_bytes(), b"customer copy")

    def test_overlapping_saves_keep_two_complete_generations(self):
        drafts = [dict(self.design, name=f"Name {i}") for i in range(12)]
        with ThreadPoolExecutor(max_workers=4) as pool:
            list(pool.map(lambda item: self.save("product", item), drafts))
        self.assertIn(self.call("open", slot="product"), drafts)
        self.assertEqual(len(list(self.folder.iterdir())), 2)
