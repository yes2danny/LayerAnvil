"""Local crash recovery. Keep two independent, checksummed drafts per tool."""

import json
import os
import time
from hashlib import sha256
from pathlib import Path
from tempfile import NamedTemporaryFile
from threading import Lock
from uuid import UUID

from .project import Project

TITLES = {
    "product": "Generator",
    "builder": "Shape editor",
    "keychain": "Keychain",
    "relief": "Image relief",
    "creature": "Creature studio",
    "orbit": "Orbit",
    "color": "Precision color editor",
}
MAX_BYTES = 12_000_000
_lock = Lock()


def _folder():
    override = os.environ.get("LAYERANVIL_RECOVERY_DIR") or os.environ.get(
        "OPENFORGE_RECOVERY_DIR"
    )
    if override:
        return Path(override)
    if os.name == "nt":
        state = os.environ.get("LOCALAPPDATA") or Path.home() / "AppData/Local"
    else:
        state = os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state"
    # Existing installations can run side by side. Keep one draft history
    # without copying, moving or replacing any of the user's previous drafts.
    current = Path(state) / "LayerAnvil" / "Recovery"
    legacy = Path(state) / "OpenForge" / "Recovery"
    if not current.exists() and legacy.is_dir():
        return legacy
    return current


def _json(value):
    return json.dumps(
        value, allow_nan=False, ensure_ascii=False, separators=(",", ":")
    ).encode()


def _session(value):
    if not isinstance(value, str) or str(UUID(value)) != value.lower():
        raise ValueError("Invalid recovery session.")
    return value.lower()


def _name(slot, project):
    # A draft may have unfinished settings. Validate its format without
    # generating geometry or opening anything referenced by the project.
    if slot == "orbit":
        Project.load(project)
    elif (
        not isinstance(project, dict)
        or project.get("kind") != ("product" if slot == "color" else slot)
        or type(project.get("version")) is not int
        or project["version"] != 1
        or not isinstance(project.get("settings"), dict)
    ):
        raise ValueError("Choose a project for this tool.")
    if slot in ("product", "color"):
        name = project.get("name", "")
        if not isinstance(name, str):
            raise ValueError("Invalid project name.")
        if name.strip():
            return " ".join(name.split())[:64]
    return TITLES[slot]


def _read(path, slot):
    if path.is_symlink() or not path.is_file():
        return None
    try:
        with path.open("rb") as f:
            digest = f.readline(65)
            body = f.read(MAX_BYTES + 1)
        if len(body) > MAX_BYTES or sha256(body).hexdigest().encode() + b"\n" != digest:
            return None
        item = json.loads(body)
        if item["slot"] != slot or type(item["updated"]) is not int:
            return None
        _session(item["session"])
        item["name"] = _name(slot, item["project"])
        return item
    except (FileNotFoundError, ValueError, TypeError, KeyError, RecursionError):
        return None


def _drafts(folder, slot):
    # Only fixed names reach the filesystem. A project's title is display text.
    for generation in (0, 1):
        path = folder / f"{slot}.{generation}.draft"
        yield path, _read(path, slot)


def _save(path, item):
    body = _json(item)
    if len(body) > MAX_BYTES:
        raise ValueError("Recovery draft exceeds 12 MB.")
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    if path.is_symlink():
        raise ValueError("Unsafe recovery file.")
    pending = None
    try:
        with NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
            pending = Path(tmp.name)
            tmp.write(sha256(body).hexdigest().encode() + b"\n")
            tmp.write(body)
            tmp.flush()
            os.fsync(tmp.fileno())
        os.replace(pending, path)
    finally:
        if pending:
            pending.unlink(missing_ok=True)


def _request(data):
    folder = _folder()
    if folder.is_symlink() or (hasattr(folder, "is_junction") and folder.is_junction()):
        raise ValueError("Unsafe recovery directory.")
    action = data.get("action")
    if action == "list":
        result = []
        for slot in TITLES:
            items = [item for _, item in _drafts(folder, slot) if item]
            if items:
                latest = max(items, key=lambda r: r["updated"])
                result.append({k: latest[k] for k in ("slot", "name", "updated")})
        return sorted(result, key=lambda r: r["updated"], reverse=True)
    slot = data.get("slot")
    if not isinstance(slot, str) or slot not in TITLES:
        raise ValueError("Unknown recovery tool.")
    drafts = sorted(
        _drafts(folder, slot), key=lambda pair: (pair[1] or {}).get("updated", 0)
    )
    latest = drafts[-1][1]
    if action == "open":
        if not latest:
            raise ValueError("No recoverable draft for this tool.")
        return latest["project"]
    if action == "discard":
        session = _session(data["session"]) if "session" in data else None
        for path, item in drafts:
            matches = session is None or (item and item["session"] == session)
            if matches and not path.is_symlink():
                path.unlink(missing_ok=True)
        return {}
    session = _session(data.get("session"))
    project = data.get("project")
    _name(slot, project)
    updated = time.time_ns() // 1_000_000
    if latest:
        updated = max(updated, latest["updated"] + 1)
    # Replace the older or broken copy, preserving the newest good one even
    # if the process exits between writing the temporary file and the rename.
    _save(
        drafts[0][0],
        {"slot": slot, "updated": updated, "session": session, "project": project},
    )
    return {}


def recovery(data):
    if not isinstance(data, dict) or data.get("action") not in (
        "save",
        "open",
        "discard",
        "list",
    ):
        raise ValueError("Invalid recovery request.")
    try:
        with _lock:
            return _json(_request(data))
    except OSError as exc:
        raise ValueError(
            "Could not access local recovery files. Save a project copy."
        ) from exc
    except (TypeError, RecursionError, OverflowError) as exc:
        raise ValueError("Invalid recovery draft.") from exc
