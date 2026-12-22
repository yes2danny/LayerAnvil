"""Minimal 3MF Core plates with independent objects. No printer or account data."""

from xml.etree import ElementTree as ET
from zipfile import ZIP_DEFLATED, ZipFile

CORE = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02"
REL = "http://schemas.openxmlformats.org/package/2006/relationships"
TYPE = "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"
IDENTITY = "1 0 0 0 1 0 0 0 1 "
add = ET.SubElement


def xml(node):
    return ET.tostring(node, encoding="utf-8", xml_declaration=True)


def plate(parts, file, *, colors=None):
    model = ET.Element("model", unit="millimeter", xmlns=CORE)
    spacing = max(76, max(part.extents[0] for part in parts.values()) + 10)
    res, build = add(model, "resources"), add(model, "build")
    if colors:
        # Core materials and a single component object keep the bands aligned
        # even in readers that ignore the optional material display colors.
        material_id = str(len(parts) + 2)
        materials = add(res, "basematerials", id=material_id)
        for name, tint in zip(parts, colors, strict=True):
            add(materials, "base", name=name, displaycolor=tint.upper())
    for index, (name, mesh) in enumerate(parts.items(), 1):
        obj = add(res, "object", id=str(index), type="model", name=name)
        if colors:
            obj.set("pid", material_id)
            obj.set("pindex", str(index - 1))
        shape = add(obj, "mesh")
        vs, ts = add(shape, "vertices"), add(shape, "triangles")
        for x, y, z in mesh.vertices:
            add(vs, "vertex", x=f"{x:.7f}", y=f"{y:.7f}", z=f"{max(z, 0):.7f}")
        for a, b, c in mesh.faces:
            add(ts, "triangle", v1=str(a), v2=str(b), v3=str(c))
        if colors:
            continue
        add(
            build,
            "item",
            objectid=str(index),
            transform=IDENTITY
            + f"{128 + spacing * (index - (len(parts) + 1) / 2)} 128 0",
        )
    if colors:
        object_id = str(len(parts) + 1)
        parent = add(res, "object", id=object_id, type="model", name="LayerAnvil")
        components = add(parent, "components")
        for index in range(1, len(parts) + 1):
            add(components, "component", objectid=str(index))
        add(build, "item", objectid=object_id, transform=IDENTITY + "128 128 0")
    types = ET.Element(
        "Types", xmlns="http://schemas.openxmlformats.org/package/2006/content-types"
    )
    add(
        types,
        "Default",
        Extension="model",
        ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml",
    )
    add(
        types,
        "Default",
        Extension="rels",
        ContentType="application/vnd.openxmlformats-package.relationships+xml",
    )
    rel = ET.Element("Relationships", xmlns=REL)
    add(rel, "Relationship", Id="rel0", Target="/3D/3dmodel.model", Type=TYPE)
    with ZipFile(file, "w", ZIP_DEFLATED) as archive:
        archive.writestr("[Content_Types].xml", xml(types))
        archive.writestr("_rels/.rels", xml(rel))
        archive.writestr("3D/3dmodel.model", xml(model))
