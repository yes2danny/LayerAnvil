"""STL geometry for LayerAnvil. Keep Trimesh as the optional extension's reference."""

import os
from io import BytesIO
from typing import NamedTuple

import numpy as np
import trimesh

try:
    from ._layeranvil_mesh import check_mesh, mesh_volume, read_stl, write_stl
except ImportError:  # Also supports the original, 3MF-only binary.
    check_mesh = mesh_volume = read_stl = write_stl = None


class Checks(NamedTuple):
    is_watertight: bool
    is_winding_consistent: bool
    volume: float
    is_volume: bool


def native():
    mode = os.getenv("LAYERANVIL_STL", "auto")
    if mode == "rust" and read_stl is None:
        raise RuntimeError("Build the STL extension with python -m tools.build_native")
    return mode != "python" and read_stl is not None


def _buffers(mesh):
    vertices = np.asarray(mesh.vertices, dtype="<f8")
    faces = np.asarray(mesh.faces, dtype="<i8")
    if vertices.shape[1:] != (3,) or faces.shape[1:] != (3,):
        raise ValueError("Expected XYZ vertices and triangular faces")
    return vertices.tobytes(), faces.tobytes()


def load(blob):
    # Binary headers can also start with "solid". Use the record length, as
    # Trimesh does, and keep its ASCII parser for text and multi-solid files.
    binary = len(blob) >= 84 and len(blob) == 84 + 50 * int.from_bytes(
        blob[80:84], "little"
    )
    if not binary and b"\0" in blob:
        raise ValueError("Invalid binary STL length or triangle count")
    if binary and native():
        vertices, faces = read_stl(blob)
        return trimesh.Trimesh(
            np.frombuffer(vertices, dtype="<f8").reshape(-1, 3).copy(),
            np.frombuffer(faces, dtype="<i8").reshape(-1, 3).copy(),
            process=False,
        )
    return trimesh.load_mesh(BytesIO(blob), file_type="stl")


def dump(mesh):
    if native():
        # Trimesh primitives and combined meshes can carry explicit normals.
        # Preserve their exact bits, including signed zeros, when present.
        normals = None
        if "face_normals" in getattr(mesh, "_cache", ()):
            normals = np.asarray(mesh.face_normals, dtype="<f4").tobytes()
        return write_stl(*_buffers(mesh), normals)
    return mesh.export(file_type="stl")


def volume(mesh):
    if native():
        return mesh_volume(*_buffers(mesh))
    return float(mesh.volume)


def check(mesh):
    if native():
        return Checks(*check_mesh(*_buffers(mesh)))
    return Checks(
        bool(mesh.is_watertight),
        bool(mesh.is_winding_consistent),
        float(mesh.volume),
        bool(mesh.is_volume),
    )
