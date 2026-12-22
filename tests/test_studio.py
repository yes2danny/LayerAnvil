import json
import unittest
from io import BytesIO
from itertools import pairwise
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from forge.maze import COLS, LEVELS, generate, solution
from forge.project import Project
from forge.studio import render_request

ROUTE = [[0, 0], [1, 0], [2, 0], [2, 1], [1, 1], [1, 2], [1, 3], [0, 3]]


class TestProjects(unittest.TestCase):
    def test_custom_tree(self):
        for level, (rows, *_) in LEVELS.items():
            route = generate(121, level).path
            for seed in range(10):
                maze = generate(seed, level, route)
                self.assertEqual(len(set(maze.edges)), COLS * rows - 1)
                self.assertEqual(maze.path, route)
                self.assertEqual(solution(maze.edges, (0, rows - 1)), route)
                for a, b in pairwise(route):
                    self.assertIn(tuple(sorted((a, b))), maze.edges)
            self.assertNotEqual(
                generate(1, level, route).edges, generate(2, level, route).edges
            )

    def test_invalid_inputs(self):
        for prop in (
            {"seed": True},
            {"seed": -1},
            {"version": 3},
            {"gap": float("nan")},
            {"initials": "A/B"},
            {"initials": "LONG"},
            {"finish": "new"},
            {"diameter": 60},
            {"route": []},
            {"route": [[0, 0], [0, 1], [0, 2], [0, 3]]},
            {"route": ROUTE[:2] + ROUTE},
            {"route": ROUTE[:2] + ROUTE[5:]},
            {"route": ROUTE[:-1]},
            {"route": ROUTE + [[1, 3]]},
        ):
            with self.subTest(prop=prop), self.assertRaises(ValueError):
                Project(level="mini", **prop)
        with self.assertRaises(ValueError):
            Project.load(
                {"seed": 4, "gap": 0.3, "level": "classic", "directory": "outside"}
            )

    def test_reopen(self):
        project = Project(52, "mini", 0.35, 54, "solar", "OF", ROUTE)
        reopened = Project.load(json.loads(project.json()))
        self.assertEqual(reopened, project)
        self.assertEqual(reopened.code, project.code)
        self.assertEqual(reopened.maze().path, list(map(tuple, ROUTE)))

    def test_download_and_plate_spacing(self):
        for diameter, gap, finish in [(54, 0.55, "solar"), (84, 0.25, "plain")]:
            project = Project(1, "mini", gap, diameter, finish, "A2Z", ROUTE)
            payload = json.loads(project.json())
            preview = json.loads(render_request(payload))
            self.assertEqual(preview["path"], ROUTE)
            self.assertEqual(preview["report"]["code"], project.code)
            with ZipFile(BytesIO(render_request(payload, "/kit"))) as kit:
                self.assertIsNone(kit.testzip())
                self.assertEqual(json.loads(kit.read("design.orbit.json")), payload)
                self.assertEqual(
                    kit.read("SPOILER.html"), render_request(payload, "/card")
                )
                for kind, endpoint in (("01-fit", "/fit"), ("02-orbit", "/box")):
                    archive = kit.read(kind + ".3mf")
                    self.assertEqual(archive, render_request(payload, endpoint))
                    with ZipFile(BytesIO(archive)) as plate:
                        model = ET.fromstring(plate.read("3D/3dmodel.model"))
                        x1, x2 = [
                            float(item.get("transform").split()[9])
                            for item in model.findall(".//{*}item")
                        ]
                        self.assertGreaterEqual(x2 - x1, diameter + 10)
                        self.assertGreater(x1 - diameter / 2, 20.5)
                        self.assertLess(x2 + diameter / 2, 256)
