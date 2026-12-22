"""Export aligned material parts using local Studio profiles."""

import json
from io import BytesIO
from xml.etree import ElementTree as ET
from zipfile import ZIP_DEFLATED, ZipFile

from .catalog import LIBRARY
from .compression import write_member
from .plate import CORE, IDENTITY, REL, TYPE, add, xml

PROFILE = LIBRARY / "ams-profile.json"
PRODUCTION = "http://schemas.microsoft.com/3dmanufacturing/production/2015/06"


def meta(node, key, value):
    add(node, "metadata", key=key, value=str(value))


def bambu(p, report, files):
    colors = [band["color"].upper() for band in report["steps"]]
    unique = list(dict.fromkeys(colors))
    if not colors or len(unique) > 5:
        raise ValueError("Use up to five unique colors including the backing.")
    dual = len(unique) == 5
    profile = PROFILE.with_name("ams-profile-5.json") if dual else PROFILE
    if not profile.is_file() or profile.is_symlink():
        if dual:
            raise ValueError(
                "Use up to four unique colors or add an X2D ams-profile-5.json."
            )
        raise ValueError("No local four-filament Bambu Studio profile.")
    count = 5 if dual else 4
    if max(report["dimensions"][:2]) > 150:
        raise ValueError("Reduce the width and depth to 150 mm for tower clearance.")
    config = json.loads(profile.read_text(encoding="utf-8-sig"))
    if (
        not isinstance(config, dict)
        or not isinstance(config.get("filament_colour"), list)
        or len(config["filament_colour"]) != count
        or config.get("filament_type") != ["PLA"] * count
        or config.get("printable_area") != ["0x0", "256x0", "256x256", "0x256"]
    ):
        raise ValueError(f"Choose a {count}-PLA profile with a 256 mm square plate.")
    mapping = ["1"] * 4
    if dual:
        if (
            config.get("printer_model") != "Bambu Lab X2D"
            or config.get("nozzle_diameter") != ["0.4", "0.4"]
            or len(config.get("filament_settings_id") or []) != count
        ):
            raise ValueError("Choose an X2D five-PLA profile with two 0.4 mm nozzles.")
        # Use the auxiliary nozzle only for the external fifth spool.
        mapping.append("2")
        config.update(
            filament_map_mode="Manual",
            filament_map=mapping,
            filament_nozzle_map=mapping,
            filament_volume_map=["0"] * count,
        )
    if p.get("fineWalls") and p.get("inlay"):
        # Preserve user profile overrides below these limits, including any
        # slower nozzle/material variants. Purge and filament tuning stay local.
        config["wall_generator"] = "arachne"
        for key, limit in (
            ("gap_infill_speed", 50),
            ("top_surface_speed", 40),
            ("outer_wall_speed", 45),
        ):
            values = config.get(key)
            if isinstance(values, list):
                config[key] = [str(limit) if float(v) > limit else v for v in values]
    config["filament_colour"][: len(unique)] = unique
    config["filament_multi_colour"] = config["filament_colour"]
    name = "LayerAnvil " + p["product"]
    main = ET.Element(
        "model",
        unit="millimeter",
        xmlns=CORE,
        requiredextensions="p",
        attrib={"xmlns:p": PRODUCTION},
    )
    add(main, "metadata", name="Application").text = "BambuStudio-02.09.02.65"
    add(main, "metadata", name="BambuStudio:3mfVersion").text = "1"
    add(main, "metadata", name="Title").text = name
    components = add(
        add(add(main, "resources"), "object", id="1", type="model"), "components"
    )
    # Keep model coordinates bed-relative with all part transforms identical.
    transform = IDENTITY + "128 128 0"
    add(add(main, "build"), "item", objectid="1", printable="1", transform=transform)
    target = "3D/Objects/print.model"
    rel = ET.Element("Relationships", xmlns=REL)
    add(rel, "Relationship", Id="rel-1", Target="/" + target, Type=TYPE)
    opts = ET.Element("config")
    obj = add(opts, "object", id="1")
    meta(obj, "name", name)
    meta(obj, "extruder", 1)
    with ZipFile(BytesIO(files["layered.3mf"])) as src:
        rels = src.read("_rels/.rels")
        types = src.read("[Content_Types].xml").replace(
            b"</Types>",
            b'<Default Extension="config" ContentType="application/octet-stream"/></Types>',
        )
        core = ET.fromstring(src.read("3D/3dmodel.model"))
    geo = ET.Element("model", unit="millimeter", xmlns=CORE)
    res = add(geo, "resources")
    add(geo, "build")
    for i, (shape, tint) in enumerate(
        zip(core.findall(".//{*}mesh"), colors, strict=True), 2
    ):
        for child in shape.iter():
            child.tag = child.tag.split("}")[-1]
        add(res, "object", id=str(i), type="model").append(shape)
        add(
            components,
            "component",
            objectid=str(i),
            transform=IDENTITY + "0 0 0",
            attrib={"p:path": "/" + target},
        )
        part = add(obj, "part", id=str(i), subtype="normal_part")
        meta(part, "name", ("Backing" if i == 2 else f"Detail {i - 2}") + " " + tint)
        meta(part, "extruder", unique.index(tint) + 1)
        meta(part, "matrix", "1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1")
        add(
            part,
            "mesh_stat",
            face_count=str(len(shape.find("triangles"))),
            edges_fixed="0",
            degenerate_facets="0",
            facets_removed="0",
            facets_reversed="0",
            backwards_edges="0",
        )
    plate = add(opts, "plate")
    for key, value in [
        ("plater_id", 1),
        ("plater_name", name),
        ("locked", "false"),
        ("filament_map_mode", "Manual"),
        ("filament_maps", " ".join(mapping)),
        ("filament_volume_maps", " ".join(["0"] * count)),
    ]:
        meta(plate, key, value)
    inst = add(plate, "model_instance")
    for key, value in [("object_id", 1), ("instance_id", 0), ("identify_id", 1)]:
        meta(inst, key, value)
    add(
        add(opts, "assemble"),
        "assemble_item",
        object_id="1",
        instance_id="0",
        offset="0 0 0",
        transform=transform,
    )
    out = BytesIO()
    with ZipFile(out, "w", ZIP_DEFLATED) as z:
        z.writestr("_rels/.rels", rels)
        z.writestr("[Content_Types].xml", types)
        for path, node in [
            ("3D/3dmodel.model", main),
            (target, geo),
            ("3D/_rels/3dmodel.model.rels", rel),
            ("Metadata/model_settings.config", opts),
        ]:
            write_member(z, path, xml(node))
        z.writestr("Metadata/project_settings.config", json.dumps(config, indent=2))
    return out.getvalue()
