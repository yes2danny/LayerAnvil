import argparse
import json
from pathlib import Path

from .build import build_project
from .maze import LEVELS
from .project import FINISHES, SIZES, Project


def main():
    p = argparse.ArgumentParser(description="OpenForge • Orbit puzzle generator")
    p.add_argument("--seed", type=int, default=847291)
    p.add_argument("--level", choices=LEVELS, default="classic")
    p.add_argument(
        "--gap", type=float, default=0.35, help="radial clearance in mm, 0.25 to 0.55"
    )
    p.add_argument(
        "--out", help="destination folder (overwrites generated files of the same name)"
    )
    p.add_argument("--diameter", type=int, choices=SIZES, default=66)
    p.add_argument("--finish", choices=FINISHES, default="orbit")
    p.add_argument("--initials", default="")
    p.add_argument(
        "--project",
        type=Path,
        help="Load design.orbit.json instead of using design flags",
    )
    args = p.parse_args()
    try:
        project = (
            Project.load(json.loads(args.project.read_text(encoding="utf8")))
            if args.project
            else Project(
                args.seed,
                args.level,
                args.gap,
                args.diameter,
                args.finish,
                args.initials.upper(),
            )
        )
    except (OSError, ValueError) as e:
        p.error(str(e))
    out = args.out or f"output/orbit-{project.level}-{project.seed}-{project.code}"
    print(json.dumps(build_project(out, project), indent=2))
    print("Saved to", out)


if __name__ == "__main__":
    main()
