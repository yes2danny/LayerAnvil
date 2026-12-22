"""Cut placement, exported topology and original-project safety."""

import base64
import io
import json
import unittest
from zipfile import ZipFile

import numpy as np
import trimesh

from forge.cuts import cut_project
from forge.products import defaults
from forge.shapes import shape
from forge.studio import render_request


def builder(*items):
    return {"kind": "builder", "version": 1, "settings": {"items": list(items)}}


def load(blob):
    return trimesh.load_mesh(io.BytesIO(blob), file_type="stl")


class CutTests(unittest.TestCase):
    def setUp(self):
        self.box = shape("Bar", "box", [12, 18, 24], [31, -17, 12])
        self.data = {
            "project": builder(self.box),
            "axis": "x",
            "mode": "split",
            "distance": 4,
        }

    def exported(self, data):
        preview = json.loads(render_request(data, "/cut-preview"))
        self.assertFalse(preview["issue"])
        scene = preview.pop("scene")
        mesh = load(base64.b64decode(scene["model"]))
        self.assertEqual(scene["colors"][-1][0], len(mesh.faces))
        self.assertTrue(np.allclose(mesh.extents, scene["report"]["dimensions"]))
        output = []
        with ZipFile(io.BytesIO(render_request(data, "/cut-export"))) as kit:
            self.assertIsNone(kit.testzip())
            self.assertEqual(preview, json.loads(kit.read("checks.json")))
            self.assertEqual(len(kit.namelist()), len(preview["parts"]) + 2)
            for item in preview["parts"]:
                model = load(kit.read(item["file"]))
                self.assertTrue(model.is_volume and item["watertight"])
                self.assertEqual(item["shells"], 1)
                self.assertAlmostEqual(model.bounds[0, 2], 0)
                self.assertTrue(np.allclose(model.bounds.mean(axis=0)[:2], 0))
                on_bed = np.all(np.abs(model.triangles[:, :, 2]) < 1e-5, axis=1)
                area = model.area_faces[on_bed].sum()
                self.assertAlmostEqual(area, item["contact_mm2"], places=3)
                self.assertGreater(area, 0)
                self.assertTrue(np.all(model.face_normals[on_bed, 2] < -0.99))
                output.append(model)
        return output

    def test_offsets_axes_and_bed_orientation(self):
        for axis, span in zip("xyz", [12, 18, 24], strict=True):
            data = {**self.data, "axis": axis}
            snapshot = json.dumps(data)
            a, b = self.exported(data)
            self.assertAlmostEqual(a.extents[2], 4)
            self.assertAlmostEqual(b.extents[2], span - 4)
            self.assertAlmostEqual(a.volume + b.volume, 12 * 18 * 24)
            self.assertEqual(snapshot, json.dumps(data))
            (base,) = self.exported({**data, "mode": "base", "view": "bed"})
            self.assertTrue(np.array_equal(base.vertices, b.vertices))
            self.assertTrue(np.array_equal(base.faces, b.faces))

    def test_cut_preserves_through_hole(self):
        hole = shape("Bore", "cylinder", [8, 8, 26], [31, -17, 12], cut=True)
        data = {**self.data, "project": builder(self.box, hole), "axis": "z"}
        a, b = self.exported(data)
        self.assertEqual((a.euler_number, b.euler_number), (0, 0))
        self.assertAlmostEqual(a.volume / b.volume, 4 / 20, places=5)

    def test_default_split_avoids_detaching_limbs(self):
        job = builder(
            shape("Spine", "box", [4, 20, 10], [1, 0, 0]),
            shape("Arm", "box", [10, 4, 4], [5, -6, 0]),
            shape("Arm", "box", [10, 4, 4], [5, 6, 0]),
        )
        data = {"project": job, "axis": "auto", "mode": "split"}
        result = json.loads(cut_project(data, "/cut-preview"))
        self.assertEqual(result["axis"], "y")
        self.assertFalse(result["issue"])
        # Users can place a different plane explicitly. Invalid ones remain blocked.
        with self.assertRaisesRegex(ValueError, "separate"):
            cut_project({**data, "axis": "x"}, "/cut-export")

    def test_generator_figure_with_curved_base(self):
        ball = builder(shape("Ball", "sphere", [15] * 3, [0, 0, 0]))
        project = {
            "kind": "product",
            "version": 1,
            "settings": defaults(ball, "figure"),
        }
        data = {"project": project, "axis": "z", "mode": "base"}
        (base,) = self.exported(data)
        self.assertAlmostEqual(base.extents[2], 65 - 0.4, places=4)
        a, b = self.exported({**data, "view": "bed", "mode": "split"})
        self.assertAlmostEqual(a.volume, b.volume, places=4)

    def test_floating_pieces_cannot_export(self):
        foot = shape("Foot", "box", [20, 10, 4], [0, 0, 1])
        left = shape("Left", "box", [4, 4, 10], [-6, 0, 5])
        right = shape("Right", "box", [4, 4, 10], [6, 0, 5])
        data = {"project": builder(foot, left, right), "axis": "z", "distance": 6}
        for mode in ("split", "base"):
            data["mode"] = mode
            preview = json.loads(cut_project(data, "/cut-preview"))
            self.assertIn("2 separate", preview["issue"])
            with self.assertRaisesRegex(ValueError, "2 separate"):
                cut_project(data, "/cut-export")
        data["project"] = builder(left, right)
        with self.assertRaisesRegex(ValueError, "shells"):
            cut_project(data, "/cut-export")

    def test_reject_unsafe_or_unknown_settings(self):
        for values in (
            {"axis": "xy"},
            {"mode": "invert"},
            {"view": "top"},
            {"distance": 0.39},
            {"distance": 11.61},
            {"distance": True},
            {"distance": float("nan")},
            {"distance": []},
            {"distance": None},
            {"project": {}},
        ):
            with self.subTest(values=values), self.assertRaises(ValueError):
                cut_project({**self.data, **values}, "/cut-export")
