# LayerAnvil • 08G / v0.8.6

- **What changed** — Added `native/src/deflate.rs`, `forge/compression.py`, compression tests and a benchmark. Updated standard, color, AMS and Orbit exports, kit packaging, Windows build and studio footers.
- **Why** — Serial compression took 71 ms of an 85 ms relief export.
- **How** — Rust uses flate2 with zlib-rs. Each 128 KiB block sees the previous 32 KiB of input. Byte-aligned flushes and one final marker create one standard DEFLATE stream. CPython zipfile still calculates CRCs and writes headers and directories. Large nested 3MF archives are stored once.
- **Tuning knobs** — Level 5 from 64 KiB, parallel from 256 KiB. Use `LAYERANVIL_COMPRESSION=python` for the former writer. `LAYERANVIL_THREADS` controls the shared pool.
- **Known follow-ups** — CPython's per-entry compressor is private. Retest when changing Python versions. Missing hooks or native code default to the standard writer. Compressed bytes and sizes can change.

## Windows x64 • Ryzen 7 7700X

Median milliseconds over ten alternating trials per backend after warmup via `python -m tools.benchmark_compression --rounds 10`. Python 3.12.8, Rust release, eight workers, fixed native geometry. Each cell shows the previous Python compressor → native compression. Excludes preview generation, browser, disk and verification.

| Design | XML compression | Full 3MF after preview | Speedup | 3MF bytes | Print kit |
| --- | ---: | ---: | ---: | ---: | ---: |
| Keychain | 1.916 → 0.602 | 2.687 → 1.463 | 1.84× | 16,603 → 16,457 | 5.65 → 3.19 |
| Creature | 22.938 → 1.737 | 28.652 → 6.955 | 4.12× | 190,850 → 190,050 | 48.87 → 10.68 |
| Relief | 70.772 → 4.903 | 84.750 → 20.048 | 4.23× | 541,757 → 550,612 | 183.26 → 29.58 |

One-worker 3MF speedups were 1.83×, 2.21× and 1.98× respectively. All uncompressed members matched, including nested plates. Bambu Studio generated G-code for all three designs, a layered badge and an AMS badge. No physical prints were run.

The Windows 0.8.5 → 0.8.6 portable apps took 15.58 → 13.72 ms (keychain), 42.55 → 23.64 ms (creature) and 106.45 → 30.29 ms (relief) over ten alternating localhost export requests per app after warmup. The creature had the same Bambu Studio floating-region warning on both versions. The other four tested plates sliced without warnings.
