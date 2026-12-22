"""End-to-end checks on actual exported meshes as read by a slicer."""

import base64
import json
import unittest
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import numpy as np
import trimesh

from forge.catalog import library, remember
from forge.products import PRODUCTS, defaults, product
from forge.tracing import ink, raster
from forge.workshop import produce


def artwork():
    # A yellow silhouette with an enclosed white highlight on opaque white.
    rows, cols = np.mgrid[:64, :64]
    pixels = np.full((64, 64, 4), 255, np.uint8)
    pixels[(rows - 31) ** 2 + (cols - 31) ** 2 < 27**2, :3] = [247, 189, 29]
    pixels[16:32, 16:29, :3] = [25, 22, 35]
    pixels[19:24, 20:25, :3] = 255
    pixels[31:39, 40:50, :3] = [234, 44, 22]
    return {
        "kind": "art",
        "cols": 64,
        "rows": 64,
        "rgba": base64.b64encode(pixels.tobytes()).decode(),
    }


def make(source, kind="keychain", **opts):
    return {
        "version": 1,
        "kind": "product",
        "settings": {**defaults(source, kind), **opts},
    }


def read(blob):
    return trimesh.load_mesh(BytesIO(blob), file_type="stl")


class ProductTests(unittest.TestCase):
    def test_inlay_covers_one_plane_and_shares_the_outline_filament(self):
        for soften in (False, True):
            design = make(artwork(), inlay=True, softEdges=soften)
            model = product(design["settings"])
            top = model.layers[1:]
            self.assertEqual(len(top), 4)
            self.assertAlmostEqual(
                sum(part.volume() for part in model.layers),
                model.solid.volume(),
                delta=0.001,
            )
            for i, part in enumerate(top):
                self.assertAlmostEqual(part.bounding_box()[2], 4)
                self.assertAlmostEqual(part.bounding_box()[5], 4.6)
                for other in top[:i]:
                    self.assertAlmostEqual((part ^ other).volume(), 0, delta=0.001)
            preview = json.loads(produce(design))
            self.assertTrue(preview["report"]["inlay"])
            self.assertEqual(len(preview["colors"]), 5)
            self.assertIn("inks", preview["report"]["steps"][-1])
            with ZipFile(BytesIO(produce(design, "/plate"))) as z:
                xml = ET.fromstring(z.read("3D/3dmodel.model"))
                self.assertEqual(len(xml.findall(".//{*}component")), 5)

    def test_local_ams_profile(self):
        design = make(artwork(), inlay=True)
        with (
            TemporaryDirectory() as temp,
            patch("forge.ams.PROFILE", Path(temp) / "profile.json") as profile,
        ):
            with self.assertRaisesRegex(ValueError, "No local"):
                produce(design, "/ams")
            profile.write_text(
                json.dumps(
                    {
                        "filament_colour": ["#FFFFFF"] * 4,
                        "filament_type": ["PLA"] * 4,
                        "printable_area": ["0x0", "256x0", "256x256", "0x256"],
                    }
                )
            )
            with ZipFile(BytesIO(produce(design, "/ams"))) as z:
                self.assertIsNone(z.testzip())
                parts = ET.fromstring(z.read("Metadata/model_settings.config")).findall(
                    ".//part"
                )
                self.assertEqual(
                    [x.find("metadata[@key='extruder']").get("value") for x in parts],
                    ["1", "2", "3", "4", "1"],
                )
                colors = json.loads(z.read("Metadata/project_settings.config"))[
                    "filament_colour"
                ]
                self.assertEqual(len(set(colors)), 4)
                mesh = ET.fromstring(z.read("3D/Objects/print.model"))
                self.assertEqual(len(mesh.findall(".//{*}mesh")), 5)
            with self.assertRaisesRegex(ValueError, "four unique"):
                produce(make(artwork(), inlay=True, border="#aa22aa"), "/ams")
            with self.assertRaisesRegex(ValueError, "flat color"):
                produce(make(artwork(), "cutter"), "/ams")

    def test_fifth_color_uses_auxiliary_nozzle(self):
        design = make(artwork(), inlay=True, border="#aa22aa")
        cfg = {
            "printer_model": "Bambu Lab X2D",
            "nozzle_diameter": ["0.4", "0.4"],
            "filament_colour": ["#ffffff"] * 5,
            "filament_settings_id": ["Generic PLA"] * 5,
            "filament_type": ["PLA"] * 5,
            "printable_area": ["0x0", "256x0", "256x256", "0x256"],
        }
        with (
            TemporaryDirectory() as temp,
            patch("forge.ams.PROFILE", Path(temp) / "ams-profile.json") as profile,
            patch("forge.catalog.LIBRARY", Path(temp)),
        ):
            path = profile.with_name("ams-profile-5.json")
            self.assertFalse(library({})["amsFive"])
            path.write_text(json.dumps(cfg))
            self.assertTrue(library({})["amsFive"])
            with ZipFile(BytesIO(produce(design, "/ams"))) as z:
                xml = ET.fromstring(z.read("Metadata/model_settings.config"))
                plate = {
                    v.get("key"): v.get("value") for v in xml.findall("plate/metadata")
                }
                parts = [
                    v.find("metadata[@key='extruder']").get("value")
                    for v in xml.findall(".//part")
                ]
                self.assertEqual(set(parts), set("12345"))
                self.assertEqual(plate["filament_maps"], "1 1 1 1 2")
                self.assertEqual(plate["filament_volume_maps"], "0 0 0 0 0")
                project = json.loads(z.read("Metadata/project_settings.config"))
                self.assertEqual(project["filament_map"], ["1"] * 4 + ["2"])
                self.assertEqual(project["filament_map_mode"], "Manual")
                self.assertEqual(len(set(project["filament_colour"])), 5)
                self.assertEqual(project["filament_colour"][0], "#AA22AA")
            self.assertEqual(json.loads(path.read_text()), cfg)
            for key, value in (
                ("printer_model", "Single nozzle"),
                ("nozzle_diameter", ["0.4", "0.6"]),
                ("filament_type", ["PLA"] * 4 + ["PETG"]),
                ("filament_settings_id", ["PLA"] * 4),
            ):
                path.write_text(json.dumps({**cfg, key: value}))
                with self.assertRaises(ValueError):
                    produce(design, "/ams")

    def test_paired_surface_and_invalid_index(self):
        def encode(array, kind):
            return base64.b64encode(np.asarray(array, dtype=kind).tobytes()).decode()

        cube = trimesh.creation.box([0.6, 0.6, 1])
        src = artwork()
        src["surface"] = {
            "points": encode(cube.vertices + [0, 0, 0.5], "<f4"),
            "triangles": encode(cube.faces, "<u4"),
            "rgb": encode([[235, 100, 79]] * len(cube.vertices), "u1"),
        }
        fig = make(src, "figure")
        preview = json.loads(produce(fig))
        self.assertIn("surface", preview)
        self.assertEqual(preview["report"]["dimensions"][2], 65)
        self.assertTrue(read(produce(fig, "/stl")).is_volume)
        src["surface"]["triangles"] = encode([[50, 1, 2]] * 5, "<u4")
        with self.assertRaisesRegex(ValueError, "Invalid indexed"):
            produce(fig)

    def test_numbered_library_and_thumbnails(self):
        with TemporaryDirectory() as temp, patch("forge.catalog.LIBRARY", Path(temp)):
            (Path(temp) / "Sun.forge.json").write_text(json.dumps(artwork()))
            entry = {"number": 1, "name": "Sun", "aliases": ["Sunny"]}
            (Path(temp) / "catalog.json").write_text(
                json.dumps({"items": [entry, entry, {"number": 2, "name": "Moon"}]})
            )
            self.assertEqual([i["name"] for i in library({})["items"]], ["Sun"])
            (Path(temp) / "previews.json").write_text(
                json.dumps({"Sun": "iVBORw0KGgo", "Moon": "iVBORw0KGgo"})
            )
            self.assertEqual(list(library({"previews": True})), ["Sun"])

    def test_trace_and_color_stack(self):
        src = artwork()
        mask = ink(raster(src), "auto", 25)
        self.assertTrue(mask[21, 21])
        self.assertFalse(mask[0, 0])
        design = make(src, hole=6, paints=["#aabbcc"], label="SAM")
        model = product(design["settings"])
        self.assertEqual(len(model.steps), 5)
        self.assertEqual(model.steps[1]["color"], "#aabbcc")
        for below, above in zip(model.layers, model.layers[1:]):
            x = below.slice(below.bounding_box()[2] + 0.1)
            y = above.slice(above.bounding_box()[2] + 0.1)
            self.assertLess((y - x).area(), 0.001)
        with ZipFile(BytesIO(produce(design, "/bundle"))) as z:
            combined = read(z.read("keychain.stl"))
            self.assertTrue(combined.is_volume)
            self.assertEqual(combined.euler_number, 0)
            self.assertEqual(json.loads(z.read("design.forge.json")), design)
            files = sorted(f for f in z.namelist() if f.startswith("colors/"))
            self.assertEqual(len(files), len(model.steps))
            meshes = [read(z.read(f)) for f in files]
            for part, band in zip(meshes, model.steps, strict=True):
                self.assertTrue(part.is_volume)
                self.assertAlmostEqual(part.bounds[0, 2], band["from_mm"], places=4)
                self.assertAlmostEqual(part.bounds[1, 2], band["to_mm"], places=4)
            self.assertAlmostEqual(
                sum(x.volume for x in meshes), combined.volume, delta=0.02
            )
            with ZipFile(BytesIO(z.read("layered.3mf"))) as doc:
                xml = ET.fromstring(doc.read("3D/3dmodel.model"))
                self.assertEqual(len(xml.findall(".//{*}item")), 1)
                self.assertEqual(len(xml.findall(".//{*}component")), 5)
                self.assertEqual(len(xml.findall(".//{*}base")), 5)
            self.assertIn("layer 21", z.read("PRINT.txt").decode())

    def test_all_variants_from_one_model(self):
        design = make(library({"name": "Sprout"}))
        with ZipFile(BytesIO(produce(design, "/collection"))) as z:
            self.assertIsNone(z.testzip())
            index = json.loads(z.read("collection.json"))
            self.assertEqual(set(index), set(PRODUCTS))
            for k, r in index.items():
                with self.subTest(k=k):
                    self.assertNotIn("skipped", r)
                    self.assertEqual(r["shells"], 1)
                    model = read(z.read(f"{k}/{k}.stl"))
                    self.assertTrue(model.is_volume)
                    self.assertAlmostEqual(model.bounds[0, 2], 0, places=4)
                    if k == "figure":
                        self.assertAlmostEqual(model.extents[2], 65, places=3)
                    if k == "necklace":
                        self.assertEqual(model.euler_number, -2)
                    if k == "cutter":
                        self.assertEqual(model.euler_number, 0)

    def test_inflate_drawing_and_change_depth(self):
        src = artwork()
        a, b = [
            read(produce(make(src, "figure", size=75, puff=x), "/stl"))
            for x in [22, 65]
        ]
        self.assertTrue(a.is_volume and b.is_volume)
        self.assertAlmostEqual(a.extents[2], 75, places=2)
        self.assertGreater(b.volume, a.volume * 1.4)
        self.assertGreater(b.extents[1], a.extents[1])

    def test_pocket_clearance(self):
        src = artwork()
        badge = read(produce(make(src, "badge"), "/stl"))
        magnet = read(produce(make(src, "magnet", magnet=10, depth=2), "/stl"))
        self.assertAlmostEqual(
            badge.volume - magnet.volume, np.pi * (10.35 / 2) ** 2 * 2.2, delta=0.4
        )
        with self.assertRaisesRegex(ValueError, "roof"):
            produce(make(src, "magnet", depth=4))

    def test_invalid_and_partial_collection(self):
        src = artwork()
        for settings in (
            {"size": 200},
            {"colors": 0},
            {"hole": -1},
            {"label": "!"},
            {"source": {**src, "rgba": "no"}},
        ):
            data = make(src)
            data["settings"].update(settings)
            with self.assertRaises(ValueError):
                produce(data)
        with ZipFile(BytesIO(produce(make(src, depth=5), "/collection"))) as z:
            index = json.loads(z.read("collection.json"))
            self.assertIn("roof", index["magnet"]["skipped"])
            self.assertIn("badge/badge.stl", z.namelist())

    def test_library_never_replaces_a_file(self):
        with TemporaryDirectory() as root, patch("forge.catalog.LIBRARY", Path(root)):
            src = artwork()
            remember({"name": "My art", "source": src})
            for bad in ["My art", "my art", "Sprout", "../outside", "CON", "X:data"]:
                with self.assertRaises(ValueError):
                    remember({"name": bad, "source": src})
            self.assertEqual(library({"name": "My art"}), src)
            self.assertIn("My art", library({})["names"])
            self.assertEqual(len(list(Path(root).iterdir())), 1)
