"""Local drop-in library. Each file contains the same design the studio can open."""

import json
import re
import sys
from pathlib import Path

from .figures import creature
from .products import defaults
from .shapes import assemble, shape
from .tracing import raster

LIBRARY = (
    Path(sys.executable).parent
    if getattr(sys, "frozen", False)
    else Path(__file__).resolve().parents[1]
) / "library"


def presets():
    for name, ears, face, accessory, coat in [
        ("Sprout", "round", "bright", "sprout", "#40aa8f"),
        ("Pebble", "flop", "resting", "tuft", "#9968cc"),
        ("Echo", "leaf", "curious", "horn", "#629fd6"),
    ]:
        items, _ = creature(
            {
                "height": 65,
                "ears": ears,
                "face": face,
                "accessory": accessory,
                "color": coat,
            }
        )
        yield name, {"kind": "builder", "version": 1, "settings": {"items": items}}
    items = [
        shape("Star", "star", [50, 50, 6], [0, 0, 25], "#ffa733", (90, 0, 0)),
        shape("Center", "cylinder", [16, 16, 3], [0, -3, 24], "#fff3bc", (90, 0, 0)),
    ]
    yield "Star", {"kind": "builder", "version": 1, "settings": {"items": items}}


def library(request):
    stock = dict(presets())
    custom = {}
    if LIBRARY.is_dir():
        for file in sorted(LIBRARY.glob("*.forge.json")):
            label = file.name[:-11]
            if (
                label
                and label not in stock
                and file.is_file()
                and not file.is_symlink()
                and file.stat().st_size <= 11500000
            ):
                custom[label] = file
    if request.get("previews") is True:
        thumbnails = read_index("previews.json", 8_000_000)
        return {
            label: value
            for label, value in thumbnails.items()
            if label in custom
            and isinstance(value, str)
            and len(value) <= 100000
            and value.startswith("iVBOR")
        }
    name = request.get("name")
    if name is None:
        names = [*custom, *stock]
        favorite = LIBRARY / "first.txt"
        if (
            favorite.is_file()
            and not favorite.is_symlink()
            and favorite.stat().st_size < 200
        ):
            first = favorite.read_text(encoding="utf-8-sig", errors="ignore").strip()
            if first in names:
                names.remove(first)
                names.insert(0, first)
        metadata = read_index("catalog.json", 500_000)
        items = []
        seen = set()
        for entry in (
            metadata.get("items", []) if isinstance(metadata.get("items"), list) else []
        ):
            if not isinstance(entry, dict):
                continue
            label = entry.get("name")
            number = entry.get("number")
            if (
                not isinstance(label, str)
                or label not in custom
                or type(number) != int
                or not 1 <= number <= 9999
                or number in seen
            ):
                continue
            seen.add(number)
            aliases = entry.get("aliases")
            items.append(
                {
                    "name": label,
                    "number": number,
                    "aliases": [v for v in aliases if isinstance(v, str)]
                    if isinstance(aliases, list)
                    else [],
                    "kind": entry.get("kind"),
                }
            )
        title = metadata.get("title")
        return {
            "names": names,
            "defaults": defaults(None),
            "items": items,
            "title": title if isinstance(title, str) else "Local library",
            "ams": (LIBRARY / "ams-profile.json").is_file(),
            "amsFive": (LIBRARY / "ams-profile-5.json").is_file(),
        }
    if name in stock:
        return stock[name]
    if name not in custom:
        raise ValueError("Unknown library model.")
    try:
        project = json.loads(custom[name].read_text(encoding="utf-8-sig"))
        if project.get("kind") == "art":
            raster(project)
            return project
        if (
            project.get("kind") in ("creature", "builder")
            and project.get("version") == 1
        ):
            return project
    except (ValueError, OSError, AttributeError):
        pass
    raise ValueError("Choose a saved figure or shape project for the library.")


def remember(request):
    """Write a user-named source beside the studio, never overwrite an existing file."""
    name = request["name"].strip()
    if not re.fullmatch(r"[\w][\w -]{0,39}", name) or re.fullmatch(
        r"(?i:CON|AUX|PRN|NUL|COM[0-9]|LPT[0-9])", name
    ):
        raise ValueError(
            "Use up to 40 letters, numbers, spaces, underscores or hyphens."
        )
    if name.casefold() in {n.casefold() for n in library({})["names"]}:
        raise ValueError("That name already exists. Choose a different name.")
    src = request["source"]
    if src.get("kind") == "art":
        raster(src)
    elif src.get("kind") == "builder" and src.get("version") == 1:
        assemble(src["settings"]["items"])
    else:
        raise ValueError("Choose an image or model.")
    text = json.dumps(src, allow_nan=False, separators=(",", ":"), ensure_ascii=False)
    if len(text.encode()) > 11500000:
        raise ValueError("Source exceeds 11.5 MB.")
    try:
        LIBRARY.mkdir(exist_ok=True)
        with (LIBRARY / (name + ".forge.json")).open("x", encoding="utf8") as file:
            file.write(text)
    except OSError as exc:
        raise ValueError(
            "Could not add to the library. Check the name and folder permissions."
        ) from exc
    return {"name": name}


def read_index(name, limit):
    file = LIBRARY / name
    try:
        if file.is_file() and not file.is_symlink() and file.stat().st_size <= limit:
            result = json.loads(file.read_text(encoding="utf-8-sig"))
            if isinstance(result, dict):
                return result
    except (ValueError, OSError):
        pass
    return {}
