"""Check the ideal two-degree-of-freedom mechanism against the generated CAD."""

from .cad import Design, M
from .maze import ANGLE, COLS, PITCH


def validate(d: Design, core: M):
    edges = set(d.maze.edges)
    rows = d.maze.rows
    checked = blocked = 0

    def check(pins, permitted, label):
        nonlocal checked, blocked
        interference = (pins ^ core).volume()
        if permitted and interference > 1e-5:
            raise ValueError(f"Pin fouls {label}: {interference} mm³")
        if not permitted and interference < 1:
            raise ValueError(f"Insufficient stop at {label}: {interference} mm³")
        checked += 1
        blocked += int(not permitted)

    # Sweep both pins over each complete legal motion. Probe the midpoint
    # of each missing connection, including the seam between half-cylinders.
    for y in range(rows):
        for x in range(COLS):
            if d.sample and (x, y) not in d.maze.path:
                continue
            for dx, dy in ((1, 0), (0, 1)):
                edge = ((x, y), (x + dx, y + dy))
                angle, z = x * ANGLE, y * PITCH
                if edge in edges:
                    check(d.pins(angle, dx * ANGLE, z, dy * PITCH), True, edge)
                elif dy and y == rows - 1:
                    if x == 0:
                        check(d.pins(lift=z, travel=13), True, "exit")
                    else:
                        check(d.pins(angle, lift=z + 4.5), False, ("rim", x))
                else:
                    check(
                        d.pins(angle + dx * ANGLE / 2, lift=z + dy * PITCH / 2),
                        False,
                        edge,
                    )
    if not d.sample and checked - blocked != len(edges) + 1:
        raise ValueError("Missing track coverage")
    return {"clear_sweeps": checked - blocked, "blocked_probes": blocked}
