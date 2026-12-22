"""ZIP interoperability and parity checks for the geometry compressor."""

import os
import random
import unittest
import zlib
from io import BytesIO
from unittest.mock import patch
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile

from forge import compression
from forge.workshop import produce
from tools.benchmark_3mf import designs, members
from tools.benchmark_compression import unpack


def archive(data, mode="auto", name="3D/3dmodel.model"):
    stream = BytesIO()
    with (
        patch.dict(os.environ, LAYERANVIL_COMPRESSION=mode),
        ZipFile(stream, "w", ZIP_DEFLATED) as target,
    ):
        compression.write_member(target, name, data)
        target.writestr("tail.xml", b"<tail/>")
    with ZipFile(stream) as source:
        if (
            source.testzip()
            or source.read(name) != data
            or source.read("tail.xml") != b"<tail/>"
        ):
            raise ValueError("Damaged ZIP payload")
        return source.getinfo(name)


class CompressionFallbackTests(unittest.TestCase):
    def test_older_extension(self):
        payload = bytes(compression.MIN_BYTES)
        with patch.object(compression, "deflate_bytes", None):
            self.assertEqual(archive(payload).compress_type, ZIP_DEFLATED)
            with self.assertRaisesRegex(RuntimeError, "build_native"):
                archive(payload, "rust")

    def test_skip_small_or_disabled(self):
        with patch.object(compression, "deflate_bytes", side_effect=AssertionError):
            archive(bytes(compression.MIN_BYTES - 1))
            archive(bytes(compression.MIN_BYTES), "python")
            archive(bytes(compression.MIN_BYTES), name="checks.json")

    def test_encoder_failure_before_header(self):
        with patch.object(
            compression, "deflate_bytes", side_effect=ValueError("failed")
        ):
            payload = bytes(compression.MIN_BYTES)
            self.assertEqual(archive(payload).compress_type, ZIP_DEFLATED)
            with self.assertRaisesRegex(ValueError, "failed"):
                archive(payload, "rust")


@unittest.skipIf(compression.deflate_bytes is None, "Native compression not built")
class CompressionTests(unittest.TestCase):
    def test_boundaries_and_history(self):
        rand = random.Random(781)
        block = 128 * 1024
        seed = rand.randbytes(32000)
        for size in (
            0,
            1,
            block - 1,
            block,
            2 * block - 1,
            2 * block,
            2 * block + 1,
            5 * block + 321,
        ):
            for raw in (
                rand.randbytes(size),
                (seed * (size // len(seed) + 1))[:size],
                bytes(size),
            ):
                packed = compression.deflate_bytes(raw, 5)
                decoder = zlib.decompressobj(-15)
                self.assertTrue(decoder.decompress(packed) == raw)
                self.assertTrue(decoder.eof)
                self.assertFalse(decoder.unused_data or decoder.unconsumed_tail)
        with self.assertRaises(ValueError):
            compression.deflate_bytes(b"test", 10)

    def test_large_geometry_and_nested_files(self):
        payload = random.Random(31).randbytes(425800)
        with patch.object(
            compression, "deflate_bytes", wraps=compression.deflate_bytes
        ) as encode:
            for name in ("3D/3dmodel.model", "3D/Objects/print.model", "colors/01.stl"):
                info = archive(payload, "rust", name)
                self.assertEqual(info.compress_type, ZIP_DEFLATED)
                self.assertEqual(info.CRC, zlib.crc32(payload))
            self.assertEqual(
                archive(payload, "rust", "badge.3mf").compress_type, ZIP_STORED
            )
            self.assertEqual(encode.call_count, 3)

    def test_real_plate_and_print_kit(self):
        project = list(designs())[-1]
        with patch.dict(os.environ, LAYERANVIL_COMPRESSION="python"):
            plate = members(produce(project, "/plate"))
            kit = unpack(produce(project, "/bundle"))
        with patch.dict(os.environ, LAYERANVIL_COMPRESSION="rust"):
            self.assertTrue(members(produce(project, "/plate")) == plate)
            self.assertTrue(unpack(produce(project, "/bundle")) == kit)
