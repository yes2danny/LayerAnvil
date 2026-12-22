import os
import unittest
from io import BytesIO
from unittest.mock import patch
from xml.etree import ElementTree as ET
from zipfile import ZipFile

import numpy as np
import trimesh

from forge import plate


def export(parts, backend, colors=None):
    stream = BytesIO()
    with patch.dict(os.environ, LAYERANVIL_3MF=backend):
        plate.plate(parts, stream, colors=colors)
    with ZipFile(stream) as archive:
        return {name: archive.read(name) for name in archive.namelist()}


class PlateTests(unittest.TestCase):
    def test_missing_extension(self):
        parts = {"Box": trimesh.creation.box()}
        with patch.object(plate, "mesh_xml", None):
            self.assertEqual(export(parts, "auto"), export(parts, "python"))
            with self.assertRaisesRegex(RuntimeError, "build_native"):
                export(parts, "rust")

    def test_python_override(self):
        with patch.object(plate, "mesh_xml", side_effect=AssertionError):
            self.assertIn(
                "3D/3dmodel.model", export({"A": trimesh.creation.box()}, "python")
            )


@unittest.skipIf(plate.mesh_xml is None, "Optional Rust extension not built")
class NativePlateTests(unittest.TestCase):
    def test_complete_members_match(self):
        name = 'A <mesh /> & "B" \u2605'
        parts = {
            name: trimesh.creation.box([90, 8, 2]),
            "Detail": trimesh.creation.icosphere(subdivisions=3),
        }
        for colors in (None, ["#ff2020", "#0aa0fa"]):
            with self.subTest(colors=colors):
                expected = export(parts, "python", colors)
                with patch.object(plate, "mesh_xml", wraps=plate.mesh_xml) as native:
                    actual = export(parts, "rust", colors)
                    self.assertEqual(native.call_count, len(parts))
                self.assertEqual(actual.keys(), expected.keys())
                for key, payload in actual.items():
                    self.assertTrue(payload == expected[key], key)
                root = ET.fromstring(actual["3D/3dmodel.model"])
                self.assertEqual(root.find(".//{*}object").get("name"), name)

    def test_rounding_signed_zero_and_bed_clamp(self):
        # 1/256 and 3/256 are exact halfway cases at seven decimals.
        rng = np.random.default_rng(895)
        vertices = rng.uniform(-125, 125, (3000, 3))
        vertices[:2] = [[1 / 256, -3 / 256, -0.0], [-0.0, 0.00000005, -1.7]]
        mesh = trimesh.Trimesh(vertices, np.arange(3000).reshape(-1, 3), process=False)
        parts = {"Test": mesh}
        self.assertTrue(export(parts, "rust") == export(parts, "python"))

    def test_reject_partial_triples(self):
        for args in [(b"x", b""), (b"", bytes(23))]:
            with self.assertRaises(ValueError):
                plate.mesh_xml(*args)
