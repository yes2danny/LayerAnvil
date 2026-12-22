"""Millimetres. Model in assembled coordinates, then invert the lid for FDM."""

from dataclasses import dataclass

import manifold3d as m
import numpy as np
import trimesh

from . import stl
from .lettering import GLYPHS, engrave
from .maze import ANGLE, COLS, PITCH, Maze
from .project import FINISHES, SIZES

DEPTH = 3.0
ROOF = 3.4
HALF = 6.0  # degrees
M = m.Manifold


def sector(profile, start=0, sweep=360):
    section = m.CrossSection(np.array(profile, dtype=float))
    return M.revolve(section, 360, sweep).rotate((0, 0, start))


def band(r, outer, low, high, start, width):
    return sector([(r, low), (outer, low), (outer, high), (r, high)], start, width)


def cut(body, tools):
    return M.batch_boolean([body, *tools], m.OpType.Subtract).simplify(0.00001)


def twin(shape):
    return shape + shape.rotate((0, 0, 180))


@dataclass(frozen=True)
class Design:
    maze: Maze
    gap: float = 0.35

    diameter: int = 66
    finish: str = "orbit"
    initials: str = ""

    def __post_init__(self):
        if self.diameter not in SIZES or self.finish not in FINISHES:
            raise ValueError("Invalid diameter or finish")
        if len(self.initials) > 3 or any(c not in GLYPHS for c in self.initials):
            raise ValueError("Invalid mark")
        if not 0.25 <= self.gap <= 0.55:
            raise ValueError("Choose radial clearance from 0.25 to 0.55 mm")

    @property
    def outer(self):
        return self.diameter / 2

    @property
    def radius(self):
        return self.outer - 3.5

    @property
    def bore(self):
        return self.radius - 5.5

    @property
    def sample(self):
        return self.maze.rows == 1

    @property
    def base(self):
        return 3.2 if self.sample else 7.2

    @property
    def zero(self):
        return self.base + 4.4

    @property
    def height(self):
        return self.zero + (self.maze.rows - 1) * PITCH + 8.4

    @property
    def top(self):
        return self.zero + 6 if self.sample else self.height + 3.4

    def groove(self, a, b):
        # Slope the ceiling up toward the surface. The horizontal run and
        # vertical shaft have identical end profiles, even at a T junction.
        R = self.radius
        x, y = a
        u, v = b
        floor = self.zero + y * PITCH - 1.4 - self.gap - 0.1
        roof = self.zero + v * PITCH + ROOF + self.gap + 0.3
        return sector(
            [
                (R - DEPTH, floor),
                (R + 1, floor),
                (R + 1, roof + 1),
                (R - DEPTH, roof - DEPTH),
            ],
            x * ANGLE - HALF,
            (u - x) * ANGLE + 2 * HALF,
        )

    def core(self):
        OUT, R, BORE = self.outer, self.radius, self.bore
        inner = BORE if self.sample else 0
        base = self.base
        h = self.height
        profile = [
            (inner, 0),
            (OUT - 0.6, 0),
            (OUT, 0.6),
            (OUT, base - 0.5),
            (OUT - 0.5, base),
            (R, base),
            (R, h - 0.55),
            (R - 0.55, h),
            (BORE + 0.6, h),
            (BORE, h - 0.6),
        ]
        if not self.sample:
            profile.extend([(BORE, 3.6), (BORE - 1, 2.6), (0, 2.6)])
        body = sector(profile)
        tracks = [self.groove(a, b) for a, b in self.maze.edges]
        tracks.append(self.groove((0, self.maze.rows - 1), (0, self.maze.rows)))
        tracks = twin(M.batch_boolean(tracks, m.OpType.Add))
        # Wide home keyway with fine 18-degree reference graduations.
        ticks = [band(OUT - 1.1, OUT + 1, -1, base + 1, -2.6, 5.2)]
        for i in range(1, 2 * COLS):
            ticks.append(
                band(OUT - 0.65, OUT + 1, base - 2, base + 1, i * ANGLE - 1, 2)
            )
        return cut(body, [tracks, *ticks])

    def pins(self, start=0, sweep=0, lift=0, travel=0):
        # The cover prints upside down. The 45 degree pin face grows
        # inward from the shell and nests under the groove ceiling.
        R = self.radius
        z = self.zero + lift
        tip = R - DEPTH + self.gap + 0.35
        width = HALF - (self.gap + 0.16) * 2.1 * (26.5 / (R - DEPTH))
        return twin(
            sector(
                [
                    (tip, z - 1.4),
                    (R + 1, z - 1.4),
                    (R + 1, z + ROOF + 1 + travel),
                    (tip, z + ROOF + tip - R + travel),
                ],
                start - width,
                2 * width + sweep,
            )
        )

    def lid(self):
        OUT, R = self.outer, self.radius
        lo, hi, r = self.base + 0.6, self.top, R + self.gap
        profile = [
            (r + 0.45, lo),
            (OUT - 0.5, lo),
            (OUT, lo + 0.5),
            (OUT, hi - 0.65),
            (OUT - 0.65, hi),
        ]
        if self.sample:
            profile += [(r + 0.5, hi), (r, hi - 0.5)]
        else:
            profile += [(0, hi), (0, hi - 2.6), (r, hi - 2.6)]
        profile += [(r, lo + 0.45)]
        shell = sector(profile) + self.pins()
        cuts = [band(OUT - 1.1, OUT + 1, lo - 1, lo + 4, -2.6, 5.2)]
        if not self.sample:
            # Chamfered, recessed grip facets around the barrel.
            if self.finish == "plain":
                for z in (lo + 7, hi - 6):
                    cuts.append(
                        sector(
                            [
                                (OUT - 0.6, z),
                                (OUT + 0.6, z - 1.2),
                                (OUT + 0.6, z + 2.4),
                                (OUT - 0.6, z + 1.2),
                            ]
                        )
                    )
            count = {"orbit": 20, "solar": 30, "plain": 0}[self.finish]
            for i in range(count):
                cuts.append(
                    sector(
                        [
                            (OUT - 0.85, lo + 6),
                            (OUT + 1, lo + 4.15),
                            (OUT + 1, hi - 2.15),
                            (OUT - 0.85, hi - 4),
                        ],
                        (i + 1 / 6) * 360 / count,
                        240 / count,
                    )
                )
            # Preserve the printable wall and channel depths across sizes.
            # Artwork lives only in the first three layers of the cap.
            if self.initials:
                cuts.append(engrave(self.initials, hi))
            if self.finish == "orbit":
                for i, radius in enumerate(range(5, int(OUT - 3), 5)):
                    if self.initials and radius < 15:
                        continue
                    for phase in (0, 180):
                        cuts.append(
                            band(
                                radius - 0.7,
                                radius + 0.7,
                                hi - 0.6,
                                hi + 1,
                                phase + 39 * i,
                                150,
                            )
                        )
            elif self.finish == "solar":
                cuts.append(band(13, 14.2, hi - 0.6, hi + 1, 0, 360))
                for i in range(36):
                    length = OUT - 19 - (i % 3) * 1.6
                    cuts.append(
                        M.cube((length, 1.2, 1.6), center=True)
                        .translate((16 + length / 2, 0, hi + 0.2))
                        .rotate((0, 0, i * 10))
                    )
        return cut(shell, cuts)

    def printable(self):
        return {
            "core": self.core(),
            "lid": self.lid().rotate((180, 0, 0)).translate((0, 0, self.top)),
        }


def mesh(solid):
    if solid.status() != m.Error.NoError or len(solid.decompose()) != 1:
        raise ValueError("Expected one valid solid per part")
    raw = solid.to_mesh()
    result = trimesh.Trimesh(raw.vert_properties[:, :3], raw.tri_verts, process=False)
    if not stl.check(result).is_volume or not np.isclose(result.bounds[0, 2], 0):
        raise ValueError("Invalid solid or build orientation")
    return result
