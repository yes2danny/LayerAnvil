"""Parity checks for the optional native binary STL and mesh paths."""

import base64
import os
import struct
import unittest
from unittest.mock import patch

import numpy as np
import trimesh

from forge import stl
from forge.shapes import decode_stl


def backend(mode):
    return patch.dict(os.environ, LAYERANVIL_STL=mode)


class FallbackTests(unittest.TestCase):
    def test_missing_extension_and_override(self):
        mesh = trimesh.creation.box()
        with patch.object(stl, "read_stl", None):
            with backend("auto"):
                self.assertTrue(stl.check(stl.load(stl.dump(mesh))).is_volume)
            with backend("rust"), self.assertRaisesRegex(RuntimeError, "build_native"):
                stl.dump(mesh)
        with (
            backend("python"),
            patch.object(stl, "write_stl", side_effect=AssertionError),
        ):
            self.assertTrue(stl.check(stl.load(stl.dump(mesh))).is_volume)

    def test_ascii_and_import_limits(self):
        text = trimesh.creation.box([2, 3, 4]).export(file_type="stl_ascii").encode()
        self.assertEqual(
            decode_stl(base64.b64encode(text).decode(), inspect=True), [2, 3, 4]
        )
        with self.assertRaises(ValueError):
            decode_stl("!" * 1000, inspect=True)
        with self.assertRaises(ValueError):
            decode_stl("A" * 11200001, inspect=True)


@unittest.skipIf(stl.read_stl is None, "Optional Rust STL extension not built")
class NativeStlTests(unittest.TestCase):
    def compare(self, mesh, valid):
        with backend("rust"):
            native_blob = stl.dump(mesh)
        with backend("python"):
            blob = stl.dump(mesh)
            original = stl.load(blob)
            with np.errstate(invalid="ignore", divide="ignore"):
                expected = stl.check(original)
        with backend("rust"):
            self.assertTrue(native_blob == blob)
            actual = stl.load(blob)
            checks = stl.check(actual)
            self.assertEqual(checks.is_volume, valid)
            self.assertEqual(checks.is_volume, expected.is_volume)
            self.assertEqual(checks.is_watertight, expected.is_watertight)
            self.assertEqual(
                checks.is_winding_consistent, expected.is_winding_consistent
            )
            np.testing.assert_allclose(
                [checks.volume, stl.volume(actual)],
                expected.volume,
                atol=1e-10,
                rtol=1e-12,
            )
            np.testing.assert_array_equal(actual.vertices, original.vertices)
            np.testing.assert_array_equal(actual.faces, original.faces)
            if not valid:
                with self.assertRaises(ValueError):
                    decode_stl(base64.b64encode(blob).decode(), inspect=True)

    def test_round_trip_solids(self):
        self.compare(trimesh.creation.icosphere(subdivisions=3), True)
        self.compare(
            trimesh.creation.box([30, 4, 2]).apply_translation([1e6, -2e5, 1e5]), True
        )
        self.compare(
            trimesh.util.concatenate(
                [
                    trimesh.creation.box(),
                    trimesh.creation.box().apply_translation([5, 0, 0]),
                ]
            ),
            True,
        )

    def test_topology_and_volume(self):
        box = trimesh.creation.box()
        faces = np.array(box.faces)
        flipped = faces.copy()
        flipped[0] = flipped[0, ::-1]
        for name, triangles in [
            ("hole", faces[1:]),
            ("flipped", flipped),
            ("inside-out", faces[:, ::-1]),
            ("duplicate", np.vstack((faces, faces[0]))),
            ("degenerate", np.vstack((faces, [0, 0, 0]))),
        ]:
            with self.subTest(name=name):
                self.compare(
                    trimesh.Trimesh(box.vertices, triangles, process=False), False
                )
        flat = np.array(box.vertices)
        flat[:, 2] = 0
        self.compare(trimesh.Trimesh(flat, faces, process=False), False)

    def test_binary_header_normals_and_weld_precision(self):
        blob = bytearray(
            trimesh.creation.box()
            .apply_translation([0.5, 0.5, 0.5])
            .export(file_type="stl")
        )
        blob[:5] = b"solid"
        blob[84:96] = bytes(12)
        blob[132:134] = b"\xff\xff"
        points = np.frombuffer(blob, dtype="<f4", count=9, offset=96)
        i = np.flatnonzero(points == 0)[0]
        for displacement in (4e-9, 6e-9):
            points[i] = displacement
            with backend("python"):
                original = stl.load(bytes(blob))
            with backend("rust"):
                actual = stl.load(bytes(blob))
                np.testing.assert_array_equal(actual.vertices, original.vertices)
                np.testing.assert_array_equal(actual.faces, original.faces)
                self.assertEqual(stl.check(actual).is_volume, original.is_volume)

    def test_invalid_records_and_indices(self):
        blob = trimesh.creation.box().export(file_type="stl")
        for bad in (
            b"",
            bytes(84),
            blob[:-1],
            blob + b"x",
            bytes(80) + b"\xff" * 4,
            blob[:96] + struct.pack("<f", float("nan")) + blob[100:],
        ):
            with self.assertRaises(ValueError):
                stl.read_stl(bad)
            with backend("rust"), self.assertRaises(ValueError):
                decode_stl(base64.b64encode(bad).decode(), inspect=True)
        for fun in (stl.check_mesh, stl.write_stl, stl.mesh_volume):
            for faces in (
                bytes(23),
                struct.pack("<qqq", 0, 1, -1),
                struct.pack("<qqq", 0, 1, 2),
            ):
                with self.assertRaises(ValueError):
                    fun(bytes(48), faces)
