"""Worker budgets, serial recovery, ordered parallel output, and geometry checks."""

import json
import os
import subprocess
import sys
import unittest
from concurrent.futures import Future
from concurrent.futures.process import BrokenProcessPool
from unittest.mock import Mock, patch

import numpy as np
import trimesh

from forge import WORKERS, parallel, stl, tracing
from forge.workshop import produce
from tools.benchmark_3mf import members
from tools.benchmark_trace import clear, designs


class BudgetTests(unittest.TestCase):
    def test_memory_and_worker_caps(self):
        gib = 1 << 30
        self.assertEqual(parallel.helper_count(1, 20 * gib), 0)
        self.assertEqual(parallel.helper_count(2, 20 * gib), 1)
        self.assertEqual(parallel.helper_count(8, gib), 0)
        self.assertEqual(parallel.helper_count(8, 3 * gib), 2)
        self.assertEqual(parallel.helper_count(16, 32 * gib), 3)
        self.assertEqual(parallel.helper_count(4, None), 1)

    def test_explicit_single_worker(self):
        result = subprocess.check_output(
            [sys.executable, "-c", "from forge import WORKERS; print(WORKERS)"],
            env=dict(os.environ, LAYERANVIL_THREADS="1"),
            text=True,
        )
        self.assertEqual(result.strip(), "1")

    def test_failed_helper_recovers_without_reordering(self):
        future = Future()
        future.set_exception(BrokenProcessPool("unavailable"))
        pool = Mock()
        pool.submit.return_value = future
        with (
            patch.object(parallel, "_pool", pool),
            patch.object(parallel, "_ready", [Mock()]),
            patch.object(parallel, "_disabled", False),
            patch.object(parallel, "ready", return_value=True),
        ):
            self.assertEqual(
                list(parallel.ordered(abs, [(-5,), (-1,), (-8,)])), [5, 1, 8]
            )
            self.assertTrue(parallel._disabled)
            pool.shutdown.assert_called_once()

    def test_small_mask_stays_local(self):
        job = next(designs())[1]
        with patch.object(parallel, "ordered", side_effect=AssertionError):
            clear()
            self.assertFalse(json.loads(produce(job))["report"]["issue"])
            clear()


@unittest.skipUnless(WORKERS > 1, "Needs the multithreaded extension and multiple CPUs")
class ParallelTests(unittest.TestCase):
    def tearDown(self):
        parallel.stop()
        clear()

    def test_native_large_mesh(self):
        mesh = trimesh.creation.icosphere(subdivisions=5)
        with patch.dict(os.environ, LAYERANVIL_STL="rust"):
            binary = stl.dump(mesh)
            self.assertTrue(binary == mesh.export(file_type="stl"))
            check = stl.check(mesh)
            self.assertTrue(check.is_volume)
            self.assertAlmostEqual(check.volume, mesh.volume, places=10)
            faces = mesh.faces.copy()
            faces[-1] = faces[-1, ::-1]
            bad = trimesh.Trimesh(mesh.vertices, faces, process=False)
            self.assertFalse(stl.check(bad).is_volume)
            faces[-1, 0] = len(mesh.vertices)
            for function in (stl.write_stl, stl.check_mesh):
                with self.assertRaises(ValueError):
                    function(
                        np.asarray(mesh.vertices, dtype="<f8").tobytes(),
                        np.asarray(faces, dtype="<i8").tobytes(),
                    )

    def test_parallel_recolor_and_export(self):
        if not tracing.native() or not parallel.helper_count(
            WORKERS, parallel._available_bytes()
        ):
            self.skipTest("No contour helpers on this configuration")
        job = dict(designs())["badge"]
        clear()
        preview = json.loads(produce(job))
        glint = next(
            r for r in preview["precision"]["regions"] if r["color"] == "#ffffff"
        )
        job["settings"]["regionPaints"] = {glint["id"]: "#44bb99"}
        before = produce(job)
        plate = members(produce(job, "/plate"))
        clear()
        parallel.start()
        self.assertTrue(parallel.ready(wait=True))
        # Verify that the next job actually ran in a separate process.
        ids = list(parallel.ordered(os.getpid, [(), ()]))
        self.assertEqual(ids[0], os.getpid())
        self.assertNotEqual(ids[0], ids[1])
        with patch.object(parallel, "ordered", wraps=parallel.ordered) as ordered:
            self.assertTrue(before == produce(job))
            self.assertTrue(plate == members(produce(job, "/plate")))
            self.assertTrue(ordered.called)
