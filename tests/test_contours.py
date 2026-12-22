"""Exercise the exported parts of an asymmetric, three-color drawing."""

import json
import unittest
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
from zipfile import ZipFile

import numpy as np

from forge.contours import outlines
from forge.products import center_loop, defaults, product
from forge.workshop import produce


def design(**settings):
    art = {
        "extent": 10,
        "edge": "#112233",
        "outline": [[[0, 0], [10, 0], [10, 6], [4, 6], [4, 9], [0, 9]]],
        "fills": [
            {"color": "#ffaa00", "rings": [[[1, 1], [5, 1], [5, 5], [1, 5]]]},
            {"color": "#ffffff", "rings": [[[5, 1], [9, 1], [9, 5], [5, 5]]]},
        ],
    }
    source = {"kind": "art", "inlay": True, "contours": art, "balance": True}
    return {
        "version": 1,
        "kind": "product",
        "settings": {**defaults(source), **settings},
    }


class ContourTests(unittest.TestCase):
    def test_off_center_silhouette_can_hang_upright(self):
        s = design()["settings"]
        section, _ = outlines(s["source"]["contours"], 65)
        for angle in (0, 45, 180, -70):
            ring = center_loop(section, 5, angle)
            mesh = ring.to_polygons()
            self.assertEqual(len(mesh), 2)
            circle = min(mesh, key=lambda p: np.ptp(p, axis=0).max())
            hole = circle.mean(axis=0)
            self.assertTrue(np.allclose(np.linalg.norm(circle - hole, axis=1), 2.5))

            def centroid(r):
                q = np.vstack(r.to_polygons())
                n = np.roll(q, 1, axis=0)
                w = q[:, 0] * n[:, 1] - n[:, 0] * q[:, 1]
                return ((q + n) * w[:, None]).sum(0) / (3 * w.sum())

            side = np.array([np.cos(np.radians(angle)), -np.sin(np.radians(angle))])
            self.assertAlmostEqual(np.dot(hole - centroid(section), side), 0, places=5)
            self.assertEqual(len(ring.decompose()), 1)

    def test_lining_is_buried_with_no_overlap(self):
        job = design(undercoat=True)
        model = product(job["settings"])
        self.assertEqual(len(model.layers), 5)
        core = model.layers[-1]
        self.assertEqual(model.steps[-1]["color"], "#ffffff")
        self.assertTrue(np.allclose(np.array(core.bounding_box())[[2, 5]], [3.6, 4]))
        self.assertAlmostEqual((core ^ model.layers[0]).volume(), 0, places=5)
        self.assertAlmostEqual(
            sum(p.volume() for p in model.layers), model.solid.volume(), places=4
        )
        with ZipFile(BytesIO(produce(job, "/bundle"))) as kit:
            self.assertIn("undercoat", kit.read("PRINT.txt").decode())
            self.assertTrue(json.loads(kit.read("checks.json"))["contours"])
        self.assertFalse(
            any(
                s.get("internal")
                for s in product(
                    design(product="magnet", undercoat=True)["settings"]
                ).steps
            )
        )

    def test_undercoat_stays_clear_of_edges_and_color_seams(self):
        job = design(undercoat=True)
        model = product(job["settings"])
        lining = model.layers[-1].slice(3.8)
        self.assertEqual(len(lining.decompose()), 2)
        for component in lining.decompose():
            # An expanded patch must still fit in a single non-backing fill.
            expanded = component.offset(0.8, quality=24)
            self.assertTrue(
                any(
                    (expanded - face.slice(4.3)).area() < 1e-5
                    for face in model.layers[1:-2]
                )
            )
        fine = design(undercoat=True)
        fine["settings"]["source"]["contours"]["fills"] = [
            {"color": "#ffffff", "rings": [[[1, 1], [1.2, 1], [1.2, 5], [1, 5]]]}
        ]
        with self.assertRaisesRegex(ValueError, "wider filled regions"):
            product(fine["settings"])

    def test_scale_paint_and_invalid_geometry(self):
        for span in (28, 65, 105):
            params = design(product="badge", size=span, paints=["#ff0011"])["settings"]
            s = product(params)
            self.assertAlmostEqual(s.layers[1].bounding_box()[3], span / 2)
            self.assertEqual(s.steps[1]["color"], "#ff0011")
        src = params["source"]["contours"]
        src["fills"][1]["rings"] = src["fills"][0]["rings"]
        with self.assertRaisesRegex(ValueError, "overlap"):
            outlines(src, 65)
        src["outline"] = [[[1, 0], [float("nan"), 1], [0, 1]]]
        with self.assertRaisesRegex(ValueError, "coordinates"):
            outlines(src, 65)

    def test_ams_profile_opt_in_and_speed_caps(self):
        profile = {
            "filament_colour": ["#ffffff"] * 4,
            "filament_type": ["PLA"] * 4,
            "printable_area": ["0x0", "256x0", "256x256", "0x256"],
            "wall_generator": "classic",
            "top_surface_speed": ["20", "85"],
            "gap_infill_speed": ["250"],
            "outer_wall_speed": ["50"],
        }
        with (
            TemporaryDirectory() as temp,
            patch("forge.ams.PROFILE", Path(temp) / "profile.json") as local,
        ):
            local.write_text(json.dumps(profile))
            for fine in (True, False):
                with ZipFile(
                    BytesIO(produce(design(fineWalls=fine, undercoat=True), "/ams"))
                ) as kit:
                    result = json.loads(kit.read("Metadata/project_settings.config"))
                    self.assertEqual(
                        result["wall_generator"], "arachne" if fine else "classic"
                    )
                    self.assertEqual(
                        result["top_surface_speed"], ["20", "40" if fine else "85"]
                    )
                    self.assertEqual(
                        result["gap_infill_speed"], ["50" if fine else "250"]
                    )
            self.assertEqual(json.loads(local.read_text()), profile)
