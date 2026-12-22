import base64
import io
import json
import unittest
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import numpy as np
import trimesh

from forge.shapes import SHAPES, shape
from forge.workshop import produce


def make(kind, **settings):
    return {"kind": kind, "version": 1, "settings": settings}


class WorkshopTests(unittest.TestCase):
    def solid(self, project):
        result = json.loads(produce(project))
        self.assertFalse(result["report"]["issue"])
        export = produce(project, "/stl")
        self.assertEqual(export, base64.b64decode(result["model"]))
        obj = trimesh.load_mesh(io.BytesIO(export), file_type="stl")
        self.assertTrue(obj.is_volume)
        self.assertAlmostEqual(obj.bounds[0, 2], 0, places=4)
        self.assertEqual(len(obj.faces), result["colors"][-1][0])
        self.assertTrue(np.allclose(obj.bounds.mean(axis=0)[:2], 0, atol=0.001))
        return obj

    def test_keychains(self):
        for style in ("label", "outline", "capsule"):
            for detail in ("raised", "recessed"):
                with self.subTest(style=style, detail=detail):
                    p = make(
                        "keychain",
                        style=style,
                        text="A B09",
                        thickness=3,
                        letter=10,
                        hole=5,
                        detail=detail,
                        color="#4972f5",
                    )
                    tag = self.solid(p)
                    self.assertLessEqual(tag.euler_number, 0)
                    self.assertAlmostEqual(
                        tag.extents[2], 4 if detail == "raised" else 3, places=4
                    )

    def test_figure_conversion(self):
        for ears in ("round", "point", "flop", "leaf"):
            p = make(
                "creature",
                height=72,
                color="#906733",
                face="bright",
                accessory="horn",
                ears=ears,
            )
            model = json.loads(produce(p))
            self.assertEqual(model["report"]["dimensions"][2], 72)
            items = model["shapes"]
            converted = make("builder", items=items)
            self.assertAlmostEqual(
                self.solid(p).volume, self.solid(converted).volume, places=2
            )

    def test_creature_supports_preserve_geometry_and_kit(self):
        project = make(
            "creature",
            height=72,
            color="#906733",
            face="bright",
            accessory="horn",
            ears="round",
        )
        config = "Metadata/model_settings.config"

        def members(blob):
            with ZipFile(io.BytesIO(blob)) as archive:
                self.assertIsNone(archive.testzip())
                return {name: archive.read(name) for name in archive.namelist()}

        plain = make("creature", **project["settings"], treeSupports=False)
        original = members(produce(plain, "/plate"))
        self.assertEqual(
            set(original), {"[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"}
        )
        for job in [
            project,
            make("creature", **project["settings"], treeSupports=True),
            plain,
        ]:
            enabled = job["settings"].get("treeSupports", True)
            with self.subTest(enabled=enabled):
                plate = members(produce(job, "/plate"))
                kit = members(produce(job, "/bundle"))
                self.assertEqual(plate, members(kit["creature.3mf"]))
                self.assertEqual(kit["creature.stl"], produce(plain, "/stl"))
                self.assertEqual(json.loads(kit["design.forge.json"]), job)
                self.assertEqual(
                    plate["3D/3dmodel.model"], original["3D/3dmodel.model"]
                )
                self.assertEqual(plate["_rels/.rels"], original["_rels/.rels"])
                self.assertEqual(
                    b"automatic tree supports" in kit["PRINT.txt"], enabled
                )
                self.assertEqual(
                    set(plate), set(original) | ({config} if enabled else set())
                )
                types = ET.fromstring(plate["[Content_Types].xml"])
                self.assertEqual(
                    any(t.get("Extension") == "config" for t in types), enabled
                )
                if enabled:
                    obj = ET.fromstring(plate[config]).find("object")
                    model = ET.fromstring(plate["3D/3dmodel.model"])
                    self.assertEqual(
                        obj.get("id"), model.find(".//{*}item").get("objectid")
                    )
                    self.assertEqual(
                        {m.get("key"): m.get("value") for m in obj},
                        {
                            "name": "creature",
                            "enable_support": "1",
                            "support_type": "tree(auto)",
                            "support_remove_small_overhang": "0",
                            "support_on_build_plate_only": "0",
                            "support_critical_regions_only": "0",
                            "bridge_no_support": "0",
                            "wall_generator": "classic",
                        },
                    )
        sprout = make("creature", **{**project["settings"], "accessory": "sprout"})
        self.assertNotIn(b"wall_generator", members(produce(sprout, "/plate"))[config])
        other = make(
            "builder", items=json.loads(produce(project))["shapes"], treeSupports=True
        )
        self.assertNotIn(config, members(produce(other, "/plate")))

    def test_primitive_dimensions(self):
        for kind in set(SHAPES) - {"stl"}:
            with self.subTest(kind=kind):
                s = shape("Test", kind, [13, 9, 7], [8, 3, 2])
                if kind == "text":
                    s["data"] = "O"
                t = self.solid(make("builder", items=[s]))
                self.assertTrue(np.allclose(t.extents, [13, 9, 7], atol=0.01))

    def test_stl_remix_and_export(self):
        cube = shape("Base", "box", [50, 30, 5], [0, 0, 0])
        mesh = self.solid(make("builder", items=[cube]))
        block = shape("Mesh", "stl", [50, 30, 5], [0, 0, 0])
        block["data"] = base64.b64encode(mesh.export(file_type="stl")).decode()
        cut = shape("Hole", "cylinder", [10, 10, 9], [10, 0, 0], cut=True)
        obj = self.solid(make("builder", items=[block, cut]))
        self.assertLess(obj.volume, mesh.volume)
        self.assertEqual(obj.euler_number, 0)
        project = make("builder", items=[block, cut])
        with ZipFile(io.BytesIO(produce(project, "/bundle"))) as archive:
            self.assertIsNone(archive.testzip())
            self.assertEqual(json.loads(archive.read("design.forge.json")), project)
            with ZipFile(io.BytesIO(archive.read("builder.3mf"))) as plate:
                root = ET.fromstring(plate.read("3D/3dmodel.model"))
                self.assertEqual(
                    root.find(".//{*}item").get("transform").split()[9:],
                    ["128.0", "128", "0"],
                )
                self.assertEqual(len(root.findall(".//{*}triangle")), len(obj.faces))

    def test_relief(self):
        pixels = np.arange(256, dtype=np.uint8)
        for style in ("smooth", "steps", "stamp"):
            p = make(
                "relief",
                pixels=base64.b64encode(pixels).decode(),
                cols=16,
                rows=16,
                span=55,
                thickness=2,
                height=4,
                invert=False,
                threshold=50,
                tone=style,
                color="#555555",
            )
            obj = self.solid(p)
            self.assertTrue(np.allclose(obj.extents, [55, 55, 6]))
            self.assertAlmostEqual(obj.volume, 55 * 55 * 4, delta=2)

    def test_rejected_exports(self):
        cube = shape("First", "box", [6, 6, 6], [0, 0, 0])
        island = shape("Other", "box", [4, 4, 4], [18, 0, 0])
        project = make("builder", items=[cube, island])
        self.assertEqual(json.loads(produce(project))["report"]["shells"], 2)
        for endpoint in ("/stl", "/plate", "/bundle"):
            with self.assertRaises(ValueError):
                produce(project, endpoint)
        with self.assertRaises(ValueError):
            produce({"data": "0"}, "/inspect")
