import argparse
import json
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

from .build import build_project
from .maze import LEVELS
from .project import FINISHES, SIZES, Project
from .workshop import produce


def main():
    p = argparse.ArgumentParser(description="LayerAnvil • local design studio")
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
        help="Rebuild a .forge.json or .orbit.json project",
    )
    args = p.parse_args()
    try:
        data = (
            json.loads(args.project.read_text(encoding="utf8"))
            if args.project
            else None
        )
        if isinstance(data, dict) and "kind" in data:
            # Only entries emitted by our own exporter are written.
            with ZipFile(BytesIO(produce(data, "/bundle"))) as z:
                report = json.loads(z.read("checks.json"))
                out = Path(args.out or f"output/{report['kind']}-{report['code']}")
                out.mkdir(parents=True, exist_ok=True)
                for entry in z.namelist():
                    file = out / entry
                    file.parent.mkdir(parents=True, exist_ok=True)
                    file.write_bytes(z.read(entry))
            print(json.dumps(report, indent=2))
            print("Saved to", out)
            return
        project = (
            Project.load(data)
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
    except (OSError, ValueError, KeyError, TypeError, RuntimeError) as e:
        p.error(str(e))
    out = args.out or f"output/orbit-{project.level}-{project.seed}-{project.code}"
    print(json.dumps(build_project(out, project), indent=2))
    print("Saved to", out)


if __name__ == "__main__":
    main()
