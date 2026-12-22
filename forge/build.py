"""Generate and verify a print kit. See python -m forge --help."""

import json
import shutil
from collections import Counter
from pathlib import Path

from . import maze, stl
from .cad import Design, mesh
from .card import card
from .plate import plate
from .project import Project
from .verify import validate


def moves(path):
    result = []
    for dx, dy, count in maze.runs(path):
        if dx:
            verb = "Counterclockwise" if dx > 0 else "Clockwise"
            result.append(
                f"{verb} {maze.ANGLE * count} degrees ({count} tick{'s' if count != 1 else ''})"
            )
        else:
            verb = "Lift" if dy > 0 else "Lower"
            result.append(f"{verb} {maze.PITCH * count} mm")
    return result


def guide(d, label):
    path = d.maze.path

    def section(cells):
        lines = []
        pos = 0
        for i, (step, (_, _, n)) in enumerate(zip(moves(cells), maze.runs(cells)), 1):
            pos += n
            x, y = cells[pos]
            lines.append(
                f"{i:2}. {step:36} {x:2}           {y * maze.PITCH + 0.6:4.1f} mm"
            )
        return "\n".join(lines)

    return f"""LAYERANVIL   /   {label}   /   SPOILERS
Hold the base fixed. Look DOWN onto the decorated top. Move the LID.
Count base ticks counterclockwise from the wide groove (tick 0).
Gap = distance from top of base flange to bottom of lid, approximately.
Use light pressure. Clearance gives a little play at each stop.
A turn can end at a junction before a hard stop. Aim for the tick.

ASSEMBLE AND LOCK
Line up the two wide grooves. Lower straight to the first stop
(about {(d.maze.rows - 1) * maze.PITCH + 0.6:.1f} mm gap). Then follow the list.

    Motion                               End tick     Gap
{section(path[::-1])}

OPEN
Start with the lid seated, marks aligned.

    Motion                               End tick     Gap
{section(path)}
    Lift straight off.
"""


def build(folder, seed=847291, level="classic", gap=0.35):
    return build_project(folder, Project(seed, level, gap))


def build_project(folder, project):
    seed, level, gap = project.seed, project.level, project.gap
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    label = f"Orbit {level} {seed} / {gap:.2f} mm"
    label += f" / {project.diameter} mm / {project.code}"
    d = Design(project.maze(), gap, project.diameter, project.finish, project.initials)
    report = {
        "seed": seed,
        "level": level,
        "radial_clearance_mm": gap,
        "code": project.code,
        "diameter_mm": project.diameter,
        "custom_route": project.route is not None,
        "grid_steps": len(d.maze.path) - 1,
        "drops": sum(n for _, dy, n in maze.runs(d.maze.path) if dy < 0),
        "dead_ends": sum(
            c == 1
            for c in Counter(cell for edge in d.maze.edges for cell in edge).values()
        )
        - 2,
        "height_mm": round(d.top, 2),
        "cavity_diameter_mm": 2 * d.bore,
        "cavity_depth_mm": round(d.height - 2.6, 2),
        "moves": len(maze.runs(d.maze.path)),
        "plates": {},
    }
    for name, design in (
        ("01-fit", Design(maze.coupon(), gap, project.diameter)),
        ("02-orbit", d),
    ):
        solids = design.printable()
        test = validate(design, solids["core"])
        parts = {}
        for key, solid in solids.items():
            part = name + "-" + key
            file = folder / (part + ".stl")
            parts[part] = mesh(solid)
            file.write_bytes(stl.dump(parts[part]))
            readback = stl.load(file.read_bytes())
            check = stl.check(readback)
            if not check.is_volume or abs(check.volume - solid.volume()) > 0.05:
                raise ValueError(f"STL validation failed on {part}")
            test[key] = {
                "triangles": len(readback.faces),
                "solid_cm3": round(check.volume / 1000, 2),
            }
        plate(parts, folder / (name + ".3mf"))
        report["plates"][name] = test
    (folder / "design.orbit.json").write_text(project.json(), encoding="utf8")
    (folder / "SPOILER.html").write_text(card(project, d.maze), encoding="utf8")
    (folder / "SPOILER.txt").write_text(guide(d, label), encoding="utf8")
    (folder / "checks.json").write_text(json.dumps(report, indent=2), encoding="utf8")
    root = Path(__file__).resolve().parent.parent
    for f in (
        root / "LICENSE",
        root / "docs" / "PRINT.md",
        root / "LICENSES" / "CC-BY-NC-SA-4.0.txt",
    ):
        if f.resolve() != (folder / f.name).resolve():
            shutil.copyfile(f, folder / f.name)
    return report
