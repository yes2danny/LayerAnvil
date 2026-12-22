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


def validate_route(path, rows):
    """Normalize a user-drawn simple path before attempting to fill branches."""
    if not isinstance(path, (list, tuple)) or not 2 <= len(path) <= COLS * rows:
        raise ValueError("Draw a complete route from the start to the exit.")
    cells = []
    for point in path:
        if (
            not isinstance(point, (list, tuple))
            or len(point) != 2
            or any(type(i) is not int for i in point)
        ):
            raise ValueError("Route points need two integer coordinates.")
        x, y = point
        if not (0 <= x < COLS and 0 <= y < rows):
            raise ValueError("Route outside the maze.")
        if (x, y) in cells:
            raise ValueError("A route cannot revisit a cell.")
        if cells and abs(cells[-1][0] - x) + abs(cells[-1][1] - y) != 1:
            raise ValueError("Move one cell horizontally or vertically.")
        cells.append((x, y))
    if cells[:2] != [(0, 0), (1, 0)] or cells[-2:] != [(1, rows - 1), (0, rows - 1)]:
        raise ValueError(
            "Leave the start to the right and enter the exit from the right."
        )
    return cells


def generate(seed=847291, level="classic", route=None):
    rows, low, high, drops = LEVELS[level]
    forced = validate_route(route, rows) if route is not None else []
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

        # Contract the entire requested path before adding random branches.
        # Kruskal will then reject any edge that would make a shortcut.
        edges = []
        for a, b in pairwise(forced):
            parent[b] = forced[0]
            edges.append(tuple(sorted((a, b))))
        for a, b in candidates:
            u, v = root(a), root(b)
            if u != v:
                edges.append((a, b))
                parent[u] = v
        path = solution(edges, goal)
        if forced:
            if path != forced:
                raise RuntimeError("Generated tree failed the route check.")
            return Maze(rows, sorted(edges), path)
        moves = runs(path)
        if low <= len(moves) <= high and sum(n for x, y, n in moves if y < 0) >= drops:
            return Maze(rows, sorted(edges), path)
    raise RuntimeError("Could not meet difficulty target. Pick another seed.")


def coupon():
    path = [(1, 0), (0, 0)]
    return Maze(1, [((0, 0), (1, 0))], path)
