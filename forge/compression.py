"""Accelerate large, in-memory geometry members while zipfile owns the archive."""

import os
import sys
import time
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipInfo

try:
    from ._layeranvil_mesh import deflate_bytes
except ImportError:
    deflate_bytes = None

MIN_BYTES = 64 * 1024


class _OneWrite:
    """Adapter for a single complete raw DEFLATE stream, never a streaming API."""

    def __init__(self, payload, compressed):
        self.payload = payload
        self.compressed = compressed

    def compress(self, data):
        if data is not self.payload:
            raise ValueError("Unexpected ZIP write")
        self.payload = None
        return self.compressed

    def flush(self):
        return b""


def write_member(archive, name, data):
    """Use this only for complete members. Never change the global ZIP codec."""
    mode = os.getenv("LAYERANVIL_COMPRESSION", "auto")
    if (
        mode == "python"
        or not isinstance(data, bytes)
        or len(data) < MIN_BYTES
        or not name.endswith((".model", ".stl", ".3mf"))
        or archive.compression != ZIP_DEFLATED
    ):
        return archive.writestr(name, data)
    if deflate_bytes is None or sys.implementation.name != "cpython":
        if mode == "rust":
            raise RuntimeError(
                "Build the compression extension with python -m tools.build_native"
            )
        return archive.writestr(name, data)
    if name.endswith(".3mf"):
        # A 3MF is already a ZIP. This only affects its enclosing print kit.
        return archive.writestr(name, data, compress_type=ZIP_STORED)

    # Complete compression before writing a header, so failure can be retried
    # without leaving a partial entry. Never catch archive or disk errors.
    try:
        packed = deflate_bytes(data, 5)
    except (ValueError, RuntimeError, MemoryError):
        if mode == "rust":
            raise
        return archive.writestr(name, data)

    info = ZipInfo(name, time.localtime()[:6])
    info.compress_type = ZIP_DEFLATED
    info.file_size = len(data)
    with archive.open(info, "w") as entry:
        # CPython has no public precompressed-member API. Use only the local
        # write handle; zipfile still handles CRC, offsets, sizes and ZIP64.
        if getattr(entry, "_compressor", None) is not None:
            entry._compressor = _OneWrite(data, packed)
        elif mode == "rust":
            raise RuntimeError("Unsupported ZIP writer")
        entry.write(data)
