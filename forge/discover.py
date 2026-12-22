"""Local MakerWorld project review. No account, printer or job submission."""

import http.client
import json
import os
import re
import zlib
from io import BytesIO
from pathlib import Path
from urllib.parse import unquote, urlsplit
from xml.etree import ElementTree as ET
from zipfile import ZIP_DEFLATED, ZIP_STORED, BadZipFile, ZipFile

MAX_PROJECT = 64 * 1024 * 1024
MAX_METADATA = 1024 * 1024
SETTINGS = "Metadata/project_settings.config"
OBJECTS = "Metadata/model_settings.config"
SUPPORT_FLAGS = (
    "enable_support",
    "support_remove_small_overhang",
    "support_critical_regions_only",
    "support_on_build_plate_only",
    "bridge_no_support",
)
SUPPORT_FIELDS = (
    *SUPPORT_FLAGS,
    "support_type",
    "tree_support_branch_diameter",
    "support_interface_spacing",
    "support_threshold_angle",
)
MACHINE = "Bambu Lab X2D 0.4 nozzle"
PROCESSES = ("0.16mm Standard @BBL X2D", "0.20mm Standard @BBL X2D")


def companion_ready():
    # One fixed loopback address, no redirect, no proxy and no browser credentials.
    conn = http.client.HTTPConnection("127.0.0.1", 18483, timeout=1)
    try:
        conn.request("GET", "/health")
        response = conn.getresponse()
        return (
            response.status == 200 and response.getheader("X-LayerAnvil-Handoff") == "1"
        )
    except (OSError, http.client.HTTPException):
        return False
    finally:
        conn.close()


def installed_presets(root=None):
    """Only report packaged system profiles. Never scan accounts or saved printers."""
    if root is None:
        base = os.getenv("ProgramFiles")
        if not base:
            return []
        root = Path(base) / "Bambu Studio" / "resources" / "profiles" / "BBL"
    return [
        name
        for section, name in [
            ("machine", MACHINE),
            *(("process", p) for p in PROCESSES),
        ]
        if (root / section / (name + ".json")).is_file()
    ]


def selection(link):
    """Reduce a shared web URL to decimal IDs. Drop tracking data and titles."""
    if not isinstance(link, str) or not 0 < len(link) <= 4096:
        raise ValueError("Paste a MakerWorld model link.")
    source = link.strip()
    if any(ord(c) < 32 for c in source) or "\\" in source:
        raise ValueError("Invalid model link.")
    if source.lower().startswith(("makerworld.com/", "www.makerworld.com/")):
        source = "https://" + source
    url = urlsplit(source)
    if url.scheme != "https" or url.netloc.lower() not in (
        "makerworld.com",
        "www.makerworld.com",
    ):
        raise ValueError("Use a full https://makerworld.com model link.")
    pattern = r"([1-9]\d{0,14})"
    model = re.fullmatch(
        r"/(?:[a-zA-Z]{2}(?:-[a-zA-Z]{2,4})?/)?models/" + pattern + r"(?:-[^/]*)?/?",
        url.path,
        re.ASCII,
    )
    if not model:
        raise ValueError("Open a model on MakerWorld and copy its full /models/ link.")
    profile = re.fullmatch(r"profileId[-=]" + pattern, url.fragment, re.ASCII)
    if url.fragment and not profile:
        raise ValueError(
            "Unknown selection. Copy the original MakerWorld profile link."
        )
    # A link copied through another app may have an encoded fragment in
    # the title or query. Never silently drop it and choose the first profile.
    if "profileid" in unquote(url.query).lower() or "#" in unquote(url.path):
        raise ValueError(
            "Use the full link with #profileId- followed by the profile number."
        )
    return {"model": model[1], "profile": profile[1] if profile else None}


def member_data(project, name):
    meta = project.getinfo(name)
    if (
        meta.file_size > MAX_METADATA
        or meta.compress_size > MAX_METADATA
        or meta.compress_type not in (ZIP_STORED, ZIP_DEFLATED)
        or meta.flag_bits & 1
    ):
        raise ValueError("Unsupported or oversized project settings.")
    with project.open(meta) as member:
        return member.read(MAX_METADATA + 1).decode("utf-8-sig")


def _value(key, value):
    """Keep false distinct from a missing value for project and object flags."""
    if not isinstance(value, (str, int, float)):
        return None
    text = str(value).strip()
    if key in SUPPORT_FLAGS:
        if text.lower() in ("1", "true"):
            return "1"
        if text.lower() in ("0", "false"):
            return "0"
    return text[:100] or None


def support_overrides(source):
    # Only plain, bounded UTF-8 metadata. Do not load DTDs or custom entities.
    if "<!DOCTYPE" in source or "\x00" in source:
        raise ValueError("Unsupported XML in object settings.")
    result = []

    def collect(node, object_id, part_id=None):
        settings = {}
        for tag in node.iterfind("metadata"):
            key = tag.get("key")
            if key not in SUPPORT_FIELDS:
                continue
            value = _value(key, tag.get("value"))
            if value is None or (key in settings and settings[key] != value):
                raise ValueError("Missing or conflicting object support settings.")
            settings[key] = value
        if settings:
            if len(result) >= 100:
                raise ValueError(
                    "More than 100 support overrides. Review this project in the slicer."
                )
            row = {"object": object_id, "values": settings}
            if part_id is not None:
                row["part"] = part_id
            result.append(row)

    # Keep the scopes separate. An object can contain multiple parts with
    # different overrides, so flattening the hierarchy can reverse a setting.
    root = ET.fromstring(source)
    for index, obj in enumerate(root.iterfind("object"), 1):
        object_id = obj.get("id", str(index))[:24]
        collect(obj, object_id)
        for part_index, part in enumerate(obj.iterfind("part"), 1):
            collect(part, object_id, part.get("id", str(part_index))[:24])
    return result


def _settings_files(project):
    # Traverse the central directory once. Ignore unrelated entries, avoid
    # opening any geometry and reject ambiguous case variants.
    wanted = {name.lower(): name for name in (OBJECTS, SETTINGS)}
    files = {}
    model = False
    for member in project.infolist():
        name = member.filename.lower()
        if name.endswith((".gcode", ".bgcode")):
            raise ValueError("Already sliced. Choose the original project 3MF.")
        if name.startswith("3d/") and name.endswith(".model"):
            model = True
        canonical = wanted.get(name)
        if canonical is not None:
            if canonical in files:
                raise ValueError(
                    "Expected exactly one copy of each project settings file."
                )
            files[canonical] = member.filename
    if not model:
        raise ValueError("This archive has no 3MF model.")
    return files


def _unique_settings(pairs):
    # JSON normally keeps only the last occurrence. A duplicate could hide
    # a different nozzle or support value from the person reviewing the file.
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(
                "Duplicate field in project settings. Check the file in the slicer."
            )
        result[key] = value
    return result


def review(data):
    """Inspect bytes or a caller-owned seekable upload without copying its models."""
    source = BytesIO(data) if isinstance(data, (bytes, bytearray, memoryview)) else data
    try:
        if not 0 < source.seek(0, os.SEEK_END) <= MAX_PROJECT:
            raise ValueError("Choose a 3MF up to 64 MiB.")
        with ZipFile(source) as project:
            files = _settings_files(project)
            overrides = (
                support_overrides(member_data(project, files[OBJECTS]))
                if OBJECTS in files
                else []
            )
            if SETTINGS not in files and not overrides:
                raise ValueError("No Bambu settings found. Choose a print profile 3MF.")
            profile = (
                json.loads(
                    member_data(project, files[SETTINGS]),
                    object_pairs_hook=_unique_settings,
                )
                if SETTINGS in files
                else {}
            )
    except (
        BadZipFile,
        ET.ParseError,
        OSError,
        UnicodeError,
        json.JSONDecodeError,
        RuntimeError,
        zlib.error,
        EOFError,
    ) as exc:
        raise ValueError("Could not read these 3MF project settings.") from exc
    if not isinstance(profile, dict):
        raise TypeError("Expected Bambu project settings.")

    def display(key):
        value = profile.get(key)
        if not isinstance(value, list):
            return _value(key, value)
        # Keep nozzle and filament slots aligned, even when a slot is empty.
        values = [_value(key, item) or "?" for item in value[:32]]
        if len(value) > len(values):
            values.append(f"(+{len(value) - len(values)} more)")
        return ", ".join(values) or None

    result = {
        key: display(key)
        for key in (
            "printer_settings_id",
            "nozzle_diameter",
            "curr_bed_type",
            "filament_type",
            "layer_height",
            "wall_loops",
            "sparse_infill_density",
            *SUPPORT_FIELDS,
        )
    }
    result["objects"] = overrides
    return result
