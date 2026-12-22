import unittest
from itertools import pairwise
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from forge import maze
from forge.build import build
from forge.cad import Design, mesh
from forge.verify import validate


class TestOrbit(unittest.TestCase):
    def test_graph(self):
        for level, (rows, low, high, drops) in maze.LEVELS.items():
            for seed in range(100):
                m = maze.generate(seed, level)
                edges = set(m.edges)
                self.assertEqual(len(edges), maze.COLS * rows - 1)
                self.assertTrue(edges <= set(maze.grid_edges(rows)))
                reached = {(0, 0)}
                while True:
                    old = len(reached)
                    for a, b in edges:
                        if a in reached or b in reached:
                            reached.update([a, b])
                    if old == len(reached):
                        break
                self.assertEqual(len(reached), maze.COLS * rows)
                self.assertEqual(m.path[0], (0, 0))
                self.assertEqual(m.path[-1], (0, rows - 1))
                for a, b in pairwise(m.path):
                    self.assertIn(tuple(sorted((a, b))), edges)
                runs = maze.runs(m.path)
                self.assertTrue(low <= len(runs) <= high)
                self.assertGreaterEqual(sum(n for _, y, n in runs if y < 0), drops)

    def test_seed(self):
        self.assertEqual(maze.generate(), maze.generate(847291))
        self.assertNotEqual(maze.generate(), maze.generate(847292))
        self.assertEqual(len(maze.runs(maze.generate().path)), 15)

    def test_real_solids(self):
        for seed, level, gap in [
            (2, "mini", 0.25),
            (847291, "classic", 0.35),
            (4, "expert", 0.55),
        ]:
            d = Design(maze.generate(seed, level), gap)
            core = d.core()
            lid = d.lid()
            result = validate(d, core)
            self.assertEqual(result["clear_sweeps"], maze.COLS * d.maze.rows)
            self.assertEqual(result["blocked_probes"], maze.COLS * d.maze.rows)
            self.assertTrue(mesh(core).is_volume)
            for x, y in d.maze.path:
                pose = lid.rotate((0, 0, x * maze.ANGLE)).translate(
                    (0, 0, y * maze.PITCH)
                )
                self.assertLess((pose ^ core).volume(), 1e-5)
            self.assertGreater((lid.translate((0, 0, 3)) ^ core).volume(), 1)

    def test_reject_bad_gap(self):
        for invalid in (0, 0.1, 0.56, float("nan")):
            with self.assertRaises(ValueError):
                Design(maze.coupon(), invalid)

    def test_kit(self):
        with TemporaryDirectory() as tmp:
            out = Path(tmp)
            report = build(out)
            self.assertEqual(len(list(out.glob("*.stl"))), 4)
            for key in report["plates"]:
                with ZipFile(out / (key + ".3mf")) as archive:
                    self.assertIsNone(archive.testzip())
                    doc = ET.fromstring(archive.read("3D/3dmodel.model"))
                    self.assertEqual(doc.get("unit"), "millimeter")
                    items = doc.findall(".//{*}item")
                    self.assertEqual(len(items), 2)
                    for obj in doc.findall(".//{*}object"):
                        part = obj.get("name").split("-")[-1]
                        self.assertEqual(
                            len(obj.findall(".//{*}triangle")),
                            report["plates"][key][part]["triangles"],
                        )
            self.assertIn(
                "ASSEMBLE AND LOCK", (out / "SPOILER.txt").read_text(encoding="utf8")
            )


if __name__ == "__main__":
    unittest.main()
