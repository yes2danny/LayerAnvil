import argparse
import json

from .build import build
from .maze import LEVELS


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
    args = p.parse_args()
    out = args.out or f"output/orbit-{args.level}-{args.seed}-{args.gap:g}"
    print(json.dumps(build(out, args.seed, args.level, args.gap), indent=2))
    print("Saved to", out)


if __name__ == "__main__":
    main()
