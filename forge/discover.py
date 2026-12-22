"""Local MakerWorld project review. No account, printer or job submission."""

import http.client
import json
import os
import re
import zlib
from io import BytesIO
from pathlib import Path
from urllib.parse import urlsplit
from xml.etree import ElementTree as ET
from zipfile import ZIP_DEFLATED, ZIP_STORED, BadZipFile, ZipFile

MAX_PROJECT = 64 * 1024 * 1024
MAX_METADATA = 1024 * 1024
SETTINGS = "Metadata/project_settings.config"
OBJECTS = "Metadata/model_settings.config"
SUPPORT_FIELDS = (
    "enable_support",
    "support_type",
    "support_remove_small_overhang",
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
    if "profileid" in url.query.lower():
        raise ValueError(
            "Use the full link with #profileId- followed by the profile number."
        )
    return {"model": model[1], "profile": profile[1] if profile else None}


def member_data(project, name):
    if project.namelist().count(name) != 1:
        raise ValueError("Expected exactly one copy of each project settings file.")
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


def support_overrides(source):
    # Only plain, bounded UTF-8 metadata. Do not load DTDs or custom entities.
    if "<!DOCTYPE" in source or "\x00" in source:
        raise ValueError("Unsupported XML in object settings.")
    result = []
    for index, obj in enumerate(ET.fromstring(source).findall("object"), 1):
        settings = {
            tag.get("key"): tag.get("value", "")[:100]
            for tag in obj.findall("metadata")
            if tag.get("key") in SUPPORT_FIELDS
        }
        if settings:
            result.append(
                {"object": obj.get("id", str(index))[:24], "values": settings}
            )
            if len(result) > 100:
                raise ValueError(
                    "More than 100 object overrides. Review this project in the slicer."
                )
    return result


def review(data):
    """Read bounded project and object metadata, never extract or interpret machine code."""
    if not 0 < len(data) <= MAX_PROJECT:
        raise ValueError("Choose a 3MF up to 64 MiB.")
    try:
        with ZipFile(BytesIO(data)) as project:
            names = project.namelist()
            if any(n.lower().endswith((".gcode", ".bgcode")) for n in names):
                raise ValueError("Already sliced. Choose the original project 3MF.")
            if not any(
                n.lower().startswith("3d/") and n.lower().endswith(".model")
                for n in names
            ):
                raise ValueError("This archive has no 3MF model.")
            overrides = (
                support_overrides(member_data(project, OBJECTS))
                if OBJECTS in names
                else []
            )
            if SETTINGS not in names and not overrides:
                raise ValueError("No Bambu settings found. Choose a print profile 3MF.")
            profile = (
                json.loads(member_data(project, SETTINGS)) if SETTINGS in names else {}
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
        items = value[:8] if isinstance(value, list) else [value]
        return (
            ", ".join(str(v)[:100] for v in items if isinstance(v, (str, int, float)))
            or None
        )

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
