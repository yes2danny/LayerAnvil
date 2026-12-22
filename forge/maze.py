"""A perfect maze on half a cylinder. The second half repeats for the other pin."""

from collections import deque
from dataclasses import dataclass
from itertools import groupby, pairwise
from random import Random

COLS = 10
ANGLE = 180 // COLS
PITCH = 9
# rows, minimum & maximum number of straight runs, minimum downward steps
LEVELS = {"mini": (4, 5, 9, 0), "classic": (5, 11, 16, 1), "expert": (7, 19, 27, 3)}
Cell = tuple[int, int]
Edge = tuple[Cell, Cell]


def grid_edges(rows):
    for y in range(rows):
        for x in range(COLS):
            if x + 1 < COLS:
                yield (x, y), (x + 1, y)
            if y + 1 < rows:
                yield (x, y), (x, y + 1)


def runs(path):
    directions = ((b[0] - a[0], b[1] - a[1]) for a, b in pairwise(path))
    return [(dx, dy, len(list(group))) for (dx, dy), group in groupby(directions)]


def solution(edges, goal):
    graph = {}
    for a, b in edges:
        graph.setdefault(a, []).append(b)
        graph.setdefault(b, []).append(a)
    q = deque([[(0, 0)]])
    seen = {(0, 0)}
    while q:
        path = q.popleft()
        if path[-1] == goal:
            return path
        for b in graph[path[-1]]:
            if b not in seen:
                seen.add(b)
                q.append(path + [b])
    raise ValueError("No path to the exit")


@dataclass
class Maze:
    rows: int
    edges: list[Edge]
    path: list[Cell]


def generate(seed=847291, level="classic"):
    rows, low, high, drops = LEVELS[level]
    rng = Random(seed)
    goal = (0, rows - 1)
    # Both terminal cells must be approached from the side. A pull alone
    # cannot open the vault and the lid has a definite insertion stop.
    candidates = [
        (a, b)
        for a, b in grid_edges(rows)
        if a[0] != b[0] or (a != (0, 0) and b != goal)
    ]
    for _ in range(2000):
        rng.shuffle(candidates)
        parent = {}

        def root(a, parent=parent):
            while a in parent:
                a = parent[a]
            return a

        edges = []
        for a, b in candidates:
            u, v = root(a), root(b)
            if u != v:
                edges.append((a, b))
                parent[u] = v
        path = solution(edges, goal)
        moves = runs(path)
        if low <= len(moves) <= high and sum(n for x, y, n in moves if y < 0) >= drops:
            return Maze(rows, sorted(edges), path)
    raise RuntimeError("Could not meet difficulty target. Pick another seed.")


def coupon():
    path = [(1, 0), (0, 0)]
    return Maze(1, [((0, 0), (1, 0))], path)
