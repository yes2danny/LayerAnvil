"""3MF Core plates with optional object settings. No printer or account data."""

import os
from io import BytesIO
from xml.etree import ElementTree as ET
from zipfile import ZIP_DEFLATED, ZipFile

import numpy as np

from .compression import write_member

try:
    from ._layeranvil_mesh import mesh_xml
except ImportError:
    mesh_xml = None


CORE = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02"
REL = "http://schemas.openxmlformats.org/package/2006/relationships"
TYPE = "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"
IDENTITY = "1 0 0 0 1 0 0 0 1 "
add = ET.SubElement


def xml(node):
    return ET.tostring(node, encoding="utf-8", xml_declaration=True)


def model_xml(model, meshes):
    backend = os.getenv("LAYERANVIL_3MF", "auto")
    if backend == "rust" and mesh_xml is None:
        raise RuntimeError("Build the Rust extension with python -m tools.build_native")
    if mesh_xml is not None and backend != "python":
        # ElementTree escapes user strings, so only empty mesh elements match.
        # Keep the existing serializer authoritative for all non-mesh content.
        chunks = xml(model).split(b"<mesh />")
        if len(chunks) == len(meshes) + 1:
            out = BytesIO()
            out.write(chunks[0])
            for (_, mesh), tail in zip(meshes, chunks[1:], strict=True):
                vertices = np.asarray(mesh.vertices, dtype="<f8")
                faces = np.asarray(mesh.faces, dtype="<i8")
                if vertices.shape[1:] != (3,) or faces.shape[1:] != (3,):
                    raise ValueError("Expected XYZ vertices and triangular faces")
                out.write(mesh_xml(vertices.tobytes(), faces.tobytes()))
                out.write(tail)
            return out.getvalue()
        if backend == "rust":
            raise RuntimeError("Unexpected 3MF mesh placeholders")
    for shape, mesh in meshes:
        vs, ts = add(shape, "vertices"), add(shape, "triangles")
        for x, y, z in mesh.vertices:
            add(vs, "vertex", x=f"{x:.7f}", y=f"{y:.7f}", z=f"{max(z, 0):.7f}")
        for a, b, c in mesh.faces:
            add(ts, "triangle", v1=str(a), v2=str(b), v3=str(c))
    return xml(model)


def _model_settings(name, settings):
    # Object 1 is the only model in this plate. Let the slicer generate
    # removable supports with the user's own printer and material profiles.
    config = ET.Element("config")
    obj = add(config, "object", id="1")
    add(obj, "metadata", key="name", value=name)
    for key, value in settings.items():
        add(obj, "metadata", key=key, value=value)
    return xml(config)


def plate(parts, file, *, colors=None, object_settings=None):
    if object_settings and (colors or len(parts) != 1):
        raise ValueError("Object settings require one unpainted object.")
    model = ET.Element("model", unit="millimeter", xmlns=CORE)
    meshes = []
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
        meshes.append((add(obj, "mesh"), mesh))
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
    if object_settings:
        add(
            types, "Default", Extension="config", ContentType="application/octet-stream"
        )
    rel = ET.Element("Relationships", xmlns=REL)
    add(rel, "Relationship", Id="rel0", Target="/3D/3dmodel.model", Type=TYPE)
    payload = model_xml(model, meshes)
    with ZipFile(file, "w", ZIP_DEFLATED) as archive:
        archive.writestr("[Content_Types].xml", xml(types))
        archive.writestr("_rels/.rels", xml(rel))
        write_member(archive, "3D/3dmodel.model", payload)
        if object_settings:
            archive.writestr(
                "Metadata/model_settings.config",
                _model_settings(next(iter(parts)), object_settings),
            )
