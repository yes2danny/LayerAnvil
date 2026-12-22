import base64
import io
import json
import unittest
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import numpy as np
import trimesh

from forge import stl
from forge.shapes import shape
from forge.supports import survey
from forge.workshop import produce
from tools.check_creature import creatures, support_paths
from tools.support_sample import long_nose, nose_coverage, reference_moves


def members(blob):
    with ZipFile(io.BytesIO(blob)) as archive:
        return {name: archive.read(name) for name in archive.namelist()}


def settings(plate):
    metadata = ET.fromstring(plate["Metadata/model_settings.config"])
    return {m.get("key"): m.get("value") for m in metadata.find("object")}


def preview(project):
    return json.loads(produce(project, "/support-preview"))


class PathTests(unittest.TestCase):
    def test_independent_branches_may_swap_order_but_not_move_or_vanish(self):
        header = b"; Z_HEIGHT: 29.6\n; FEATURE: Support\n"
        left = b"G1 X10 Y12 F1000\nG1 X11 Y12 E.25\n"
        right = b"G1 X5 Y8 F1000\nG3 X7 Y8 I1 J0 E.45\n"

        def signature(rows):
            return reference_moves(header + rows, support_paths(header + rows))

        result = signature(left + right)
        self.assertEqual(result, signature(right + left))
        self.assertNotEqual(result, signature(left))
        self.assertNotEqual(result, signature(left + right + right))
        self.assertNotEqual(result, signature(left.replace(b"X10", b"X9") + right))
        self.assertNotEqual(result, signature(left + right.replace(b"E.45", b"E0")))

    def test_missing_nose_tip_fails_even_if_interface_survives(self):
        theta = np.arange(32) * np.pi / 16
        wall = b"; FEATURE: Outer wall\n" + b"".join(
            f"G1 X{128 + 17.8 * np.cos(t)} Y{128 + 15 * np.sin(t)} E.3\n".encode()
            for t in theta
        )
        paths = (
            wall
            + b"; Z_HEIGHT: 28.8\n; FEATURE: Support\n"
            + b"".join(
                f"G1 X128 Y{128 - y} E.2\n".encode() for y in (16, 19, 22, 25, 27)
            )
            + b"; FEATURE: Support interface\nG1 X128 Y108 E.2\n"
        )
        self.assertEqual(
            nose_coverage(paths, support_paths(paths))["nose_band_endpoints"], [1] * 5
        )
        missing = paths.replace(b"G1 X128 Y101 E.2", b"G1 X128 Y101 F1000")
        with self.assertRaisesRegex(ValueError, "nose root to tip"):
            nose_coverage(missing, support_paths(missing))


class SupportTests(unittest.TestCase):
    def test_survey_includes_tiny_slopes_bed_edges_and_every_orientation(self):
        # A flat bed, a tiny elevated underside, an almost vertical underside
        # touching the bed, a vertical wall and an upward face.
        triangles = np.array(
            [
                [(0, 0, 0), (0, 2, 0), (2, 0, 0)],
                [(0, 0, 1), (0, 0.001, 1), (0.001, 0, 1)],
                [(0, 0, 0), (0, 2, 0), (0.0001, 0, 10)],
                [(0, 0, 0), (0, 2, 0), (0, 0, 10)],
                [(0, 0, 2), (2, 0, 2), (0, 2, 2)],
            ]
        )
        mesh = trimesh.Trimesh(
            triangles.reshape(-1, 3), np.arange(15).reshape(-1, 3), process=False
        )
        result = survey(stl.dump(mesh))
        self.assertEqual(result.count, 2)
        self.assertEqual(result.height, 10)
        self.assertEqual(base64.b64decode(result.mask), b"\x06")

    def test_flat_builder_does_not_force_contacts(self):
        box = shape("Base", "box", [20, 20, 4], [0, 0, 2])
        project = {"version": 1, "kind": "builder", "settings": {"items": [box]}}
        self.assertNotIn("supports", preview(project))
        project["settings"]["adaptiveSupports"] = True
        plan = preview(project)["supports"]
        self.assertEqual(plan["faces"], 0)
        self.assertFalse(plan["reinforced"])
        self.assertEqual(
            settings(members(produce(project, "/plate")))["enable_support"], "1"
        )

    def test_height_selection_and_face_alignment(self):
        for name, project in list(creatures())[:4]:
            with self.subTest(name=name):
                view = preview(project)
                plan = view.pop("supports")
                self.assertEqual(view, json.loads(produce(project)))
                expected = name in ("leaf-65", "leaf-135")
                self.assertEqual(plan["reinforced"], expected)
                actual = settings(members(produce(project, "/plate")))
                self.assertEqual(
                    actual.get("tree_support_branch_diameter"),
                    "3" if expected else None,
                )
                self.assertNotIn("support_threshold_angle", actual)
                self.assertEqual(actual["support_remove_small_overhang"], "0")
                mesh = trimesh.load_mesh(
                    io.BytesIO(base64.b64decode(view["model"])),
                    file_type="stl",
                    process=False,
                )
                down = (mesh.face_normals[:, 2] < 0) & (
                    mesh.triangles[:, :, 2].max(1) > 0
                )
                mask = np.unpackbits(
                    np.frombuffer(base64.b64decode(plan["mask"]), dtype=np.uint8),
                    bitorder="little",
                )
                np.testing.assert_array_equal(mask[: len(down)], down)
                project["settings"]["treeSupports"] = False
                self.assertNotIn("supports", preview(project))

    def test_long_nose_kit_and_plain_builder(self):
        project = long_nose(produce)
        plan = preview(project)["supports"]
        self.assertTrue(plan["reinforced"])
        self.assertAlmostEqual(survey(produce(project, "/stl")).reach, 12, places=1)
        kit = members(produce(project, "/bundle"))
        self.assertEqual(json.loads(kit["design.forge.json"]), project)
        self.assertIn(plan["description"].encode(), kit["PRINT.txt"])
        self.assertIn(b"builder.3mf", kit["PRINT.txt"])
        plate = members(kit["builder.3mf"])
        self.assertEqual(plate, members(produce(project, "/plate")))
        actual = settings(plate)
        self.assertEqual(actual["wall_generator"], "classic")
        self.assertEqual(actual["tree_support_branch_diameter"], "3")
        self.assertEqual(actual["support_threshold_angle"], "40")
        self.assertEqual(actual["support_interface_spacing"], "0.25")
        for key in (
            "bridge_no_support",
            "support_on_build_plate_only",
            "support_remove_small_overhang",
            "support_critical_regions_only",
        ):
            self.assertEqual(actual[key], "0")
        project["settings"]["adaptiveSupports"] = False
        plain = members(produce(project, "/plate"))
        self.assertNotIn("Metadata/model_settings.config", plain)
        self.assertEqual(plain["3D/3dmodel.model"], plate["3D/3dmodel.model"])
        self.assertEqual(kit["builder.stl"], produce(project, "/stl"))
