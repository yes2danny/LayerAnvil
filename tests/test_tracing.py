"""The artwork pipeline must preserve palette order and saved face IDs."""

import json
import os
import unittest
from unittest.mock import patch

import numpy as np

from forge import tracing as t
from forge.catalog import presets
from forge.workshop import produce
from tools.benchmark_3mf import members
from tools.benchmark_trace import clear, designs, paths, trace_args


def backend(mode):
    return patch.dict(os.environ, LAYERANVIL_TRACE=mode)


class TraceFallbackTests(unittest.TestCase):
    def test_older_extension(self):
        image = np.zeros((8, 8, 4), np.uint8)
        with patch.object(t, "ink_mask", None):
            with backend("auto"):
                self.assertFalse(t.ink(image, "auto", 10).any())
            with backend("rust"), self.assertRaisesRegex(RuntimeError, "build_native"):
                t.ink(image, "alpha", 0)
        with backend("python"), patch.object(t, "ink_mask", side_effect=AssertionError):
            self.assertFalse(t.ink(image, "alpha", 0).any())


@unittest.skipIf(t.ink_mask is None, "Optional Rust tracing extension not built")
class TraceTests(unittest.TestCase):
    def tearDown(self):
        clear()

    def compare(self, func, *args):
        with backend("python"):
            reference = func(*args)
        with backend("rust"):
            actual = func(*args)
        np.testing.assert_array_equal(actual, reference)
        return actual

    def test_background_and_enclosed_holes(self):
        pixels = np.full((24, 25, 4), 255, np.uint8)
        pixels[3:-3, 3:-3, :3] = 0
        pixels[4:-4, 4:-4, :3] = 255
        pixels[2, 2, :3] = 194
        pixels[0, 0, :3] = 217
        pixels[-1, 0, :3] = 226
        pixels[0, -1, :3] = 241
        pixels[9, 8:10, 3] = [100, 101]
        for mode in ["light", "dark", "auto", "alpha"]:
            for tolerance in [0, 21.5, 61]:
                self.compare(t.ink, pixels[::-1], mode, tolerance)
        keep = self.compare(t.ink, pixels, "light", 10)
        self.assertTrue(keep[10, 10])
        self.assertFalse(keep[9, 8])
        self.assertTrue(keep[9, 9])
        pixels[0, 4, 3] = 0
        self.assertFalse(self.compare(t.ink, pixels, "auto", 50)[0, 4])

    def test_palette_ties_and_gradients(self):
        rng = np.random.default_rng(153)
        tiles = np.array(
            [
                [0, 0, 0],
                [255, 255, 255],
                [240, 0, 0],
                [0, 240, 0],
                [0, 0, 240],
                [1, 1, 1],
            ],
            np.uint8,
        )
        for rgb in [
            np.repeat(tiles, 19, axis=0),
            rng.integers(0, 256, (2048, 3), dtype=np.uint8),
            rng.integers(0, 8, (75, 3), dtype=np.uint8),
        ]:
            for count in range(1, 7):
                for flat in (True, False):
                    with backend("python"):
                        ids, palette = t.reduce_colors(rgb, count, flat)
                    with backend("rust"):
                        new_ids, new_palette = t.reduce_colors(rgb, count, flat)
                    self.assertEqual(new_palette, palette)
                    np.testing.assert_array_equal(new_ids, ids)

    def test_run_order_holes_and_island_budget(self):
        mask = np.zeros((50, 47), dtype=bool)
        mask[1:-1, 1:-1] = True
        mask[5:-5, 5:-5] = False
        mask[10:-10, 10:-10] = True
        mask[0, 0] = True
        self.compare(t.rectangles, mask, 0.317)
        for mode in ("python", "rust"):
            with backend(mode):
                self.assertTrue(t.outline(np.zeros_like(mask), 1, 0).is_empty())
                self.assertEqual(len(t.outline(mask, 1, 0).to_polygons()), 4)
                with self.assertRaisesRegex(ValueError, "islands"):
                    t.outline(np.indices((256, 256)).sum(0) % 2 == 0, 1, 0)

    def test_trace_and_saved_edits(self):
        for name, job in designs():
            with self.subTest(name=name):
                with backend("python"):
                    clear()
                    rings = paths(t.trace(*trace_args(job)))
                    if job["settings"]["inlay"]:
                        regions = json.loads(produce(job))["precision"]["regions"]
                        glint = next(r for r in regions if r["color"] == "#ffffff")
                        job["settings"]["regionPaints"] = {glint["id"]: "#55DD99"}
                    preview = produce(job)
                    plate = members(produce(job, "/plate"))
                with backend("rust"):
                    clear()
                    self.assertTrue(paths(t.trace(*trace_args(job))) == rings)
                    self.assertTrue(produce(job) == preview)
                    self.assertTrue(members(produce(job, "/plate")) == plate)

    def test_front_view_depth_and_rotation(self):
        items = dict(presets())["Sprout"]["settings"]["items"]
        self.compare(t.render, items, -36, 180, 13)

    def test_invalid_native_inputs(self):
        with self.assertRaises(ValueError):
            t.ink_mask(b"", 256, 256, "auto", 4)
        with self.assertRaises(ValueError):
            t.segment_rgb(bytes(24), 7, False)
        with self.assertRaises(ValueError):
            t.contour_runs(bytes(8), 0, 8, 1)
        with self.assertRaises(ValueError):
            t.smooth_ring(bytes(15))
        with self.assertRaises(ValueError):
            t.front_view(b"", bytes(12), bytes(3), 8, 8)
