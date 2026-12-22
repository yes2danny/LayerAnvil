"""Check individual inlay edits against both previews and exported geometry."""

import base64
import json
import unittest
from io import BytesIO
from zipfile import ZipFile

import numpy as np
import trimesh

from forge.products import defaults, product
from forge.workshop import produce


def rectangle(x, y, w, h):
    return [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]


def drawing():
    # Two white highlights inside a dark pupil plus a thin white stroke.
    art = {
        "extent": 100,
        "edge": "#112233",
        "outline": [rectangle(0, 0, 100, 100)],
        "fills": [
            {
                "color": "#ffdd44",
                "rings": [rectangle(10, 10, 80, 80), rectangle(30, 30, 30, 30)[::-1]],
            },
            {
                "color": "#ffffff",
                "rings": [
                    rectangle(35, 35, 0.6, 0.6),
                    rectangle(40, 40, 3, 3),
                    rectangle(5, 1, 0.3, 5),
                ],
            },
            {"color": "#cd0000", "rings": [rectangle(65, 4, 5, 5)]},
        ],
    }
    params = defaults({"kind": "art", "inlay": True, "contours": art})
    params["size"] = 100
    return {"version": 1, "kind": "product", "settings": params}


def details(job):
    return json.loads(produce(job))["precision"]["regions"]


class PrecisionTests(unittest.TestCase):
    def test_tiny_and_narrow_are_flagged_but_still_exported(self):
        job = drawing()
        parts = sorted(details(job), key=lambda p: p["area"])
        self.assertEqual(len(parts), 6)
        self.assertEqual([p["flagged"] for p in parts], [True, True] + [False] * 4)
        self.assertFalse(parts[0]["narrow"])
        self.assertTrue(parts[1]["narrow"])
        glint = parts[0]["id"]
        job["settings"]["regionPaints"] = {glint: "#55DD99"}
        preview = json.loads(produce(job))
        steps = preview["report"]["steps"]
        self.assertEqual(steps[-2]["color"], "#55dd99")
        self.assertEqual(steps[-2]["regionIds"], [glint])
        self.assertEqual(steps[-2]["inks"], [])
        self.assertEqual(len({s["color"] for s in steps}), 5)
        with ZipFile(BytesIO(produce(job, "/bundle"))) as kit:
            saved = json.loads(kit.read("design.forge.json"))
            self.assertEqual(details(saved), preview["precision"]["regions"])
            self.assertNotIn("precision", json.loads(kit.read("checks.json")))
            areas = {}
            for name in kit.namelist():
                if name.startswith("colors/"):
                    part = trimesh.load_mesh(BytesIO(kit.read(name)), file_type="stl")
                    self.assertTrue(part.is_volume)
                    areas[name[-10:-4]] = part.volume / 0.6
            self.assertAlmostEqual(areas["55dd99"], 0.36, places=4)
            self.assertAlmostEqual(areas["ffffff"], 9 + 1.5, places=4)

    def test_pupil_edit_survives_resize_product_and_global_paint(self):
        job = drawing()
        pupil = next(p for p in details(job) if p["color"] == "#112233")
        self.assertEqual(len(pupil["rings"]), 3)
        for kind in ("keychain", "badge", "magnet", "necklace"):
            with self.subTest(kind=kind):
                job["settings"].update(
                    product=kind,
                    size=80,
                    mount=70,
                    label="BB",
                    border="#223344",
                    paints=[None, None, None, "#223344"],
                    regionPaints={pupil["id"]: "#cd0000"},
                )
                data = json.loads(produce(job))
                face = data["precision"]
                self.assertEqual(face["backing"], "#223344")
                self.assertEqual(face["fixed"][0]["color"], "#ffdd44")
                patch = next(r for r in face["regions"] if r["id"] == pupil["id"])
                self.assertEqual(patch["color"], "#cd0000")
                self.assertEqual(patch["original"], "#223344")
                self.assertAlmostEqual(patch["area"], pupil["area"] * 0.8**2)
                self.assertEqual(data["report"]["issue"], "")

    def test_painting_to_backing_leaves_no_void_or_unused_filament(self):
        job = drawing()
        params = job["settings"]
        params.update(
            regionPaints={p["id"]: "#112233" for p in details(job)}, undercoat=True
        )
        model = product(params)
        self.assertEqual(len(model.steps), 2)
        self.assertTrue(all(s["color"] == "#112233" for s in model.steps))
        self.assertAlmostEqual(
            sum(m.volume() for m in model.layers), model.solid.volume()
        )
        self.assertEqual(len(details(job)), 6)
        with ZipFile(BytesIO(produce(job, "/plate"))) as plate:
            self.assertIsNone(plate.testzip())

    def test_stale_invalid_and_over_budget_edits_fail_closed(self):
        job = drawing()
        a, b, _ = [p["id"] for p in details(job) if p["color"] == "#ffffff"]
        for edits, reason in [
            ([], "Invalid detail"),
            ({"missing": "#aabbcc"}, "no longer match"),
            ({a: "red"}, "six-digit"),
            ({a: "#aa0000", b: "#bb0000"}, "five colors"),
        ]:
            with self.subTest(edits=edits), self.assertRaisesRegex(ValueError, reason):
                job["settings"]["regionPaints"] = edits
                produce(job, "/plate")

    def test_trace_uses_the_same_editor_and_rejects_stale_regions(self):
        rgba = np.zeros((32, 32, 4), np.uint8)
        rgba[3:29, 3:29] = (255, 100, 0, 255)
        for x in (10, 18):
            rgba[10:15, x : x + 4, :3] = 0
        src = {
            "kind": "art",
            "cols": 32,
            "rows": 32,
            "inlay": True,
            "rgba": base64.b64encode(rgba.tobytes()).decode(),
        }
        job = {"version": 1, "kind": "product", "settings": defaults(src)}
        a, b = [p["id"] for p in details(job) if p["color"] == "#000000"]
        job["settings"]["regionPaints"] = {a: "#5522cc"}
        colors = {p["id"]: p["color"] for p in details(job)}
        self.assertEqual((colors[a], colors[b]), ("#5522cc", "#000000"))
        job["settings"]["size"] = 72
        with self.assertRaisesRegex(ValueError, "no longer match"):
            produce(job)
