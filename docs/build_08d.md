# LayerAnvil • 08D / v0.8.3

- **What changed** — Added binary STL reading, writing and mesh checks in `native/src/stl.rs` and `forge/stl.py`. Integrated imports, previews, cuts, color kits and Orbit. Updated the build tools, footers and tests.
- **Why** — Reloading and validating STL triangles took much of the remaining preview and 3MF export time.
- **How** — Rust merges vertices in encounter order at 1e-8 mm precision, checks paired directed edges and integrates signed volume. The app still checks the serialized STL against the source solid. ASCII parsing stays in Trimesh.
- **Tuning knobs** — `LAYERANVIL_STL` accepts `auto`, `rust` or `python`, independently of `LAYERANVIL_3MF`. Existing tolerances and import limits remain in place.
- **Known follow-ups** — Geometry construction, browser rendering and ZIP compression remain unchanged. Digital checks cannot establish physical fit.

## Windows x64 • Ryzen 7 7700X

Median milliseconds from `python -m tools.benchmark_stl --rounds 10` with Python 3.12.8 and Rust 1.97.1 release. Each cell shows Python → Rust. Ten alternating trials followed one warmup per backend. The same native 3MF writer ran on both sides.

| Design | Binary write | Validation only | Read + validate | Uncached preview | 3MF after preview |
| --- | ---: | ---: | ---: | ---: | ---: |
| Keychain · 1,688 faces | 0.384 → 0.157 | 1.361 → 0.104 | 3.635 → 0.281 | 11.59 → 8.11 | 5.17 → 3.31 |
| Creature · 15,970 faces | 3.470 → 1.657 | 10.263 → 1.021 | 24.620 → 2.277 | 111.86 → 81.68 | 41.89 → 30.11 |
| Relief · 51,390 faces | 12.739 → 6.275 | 40.076 → 3.416 | 80.455 → 8.472 | 180.59 → 79.41 | 133.95 → 91.01 |

Timings exclude browser, disk writes and parity checks. Each trial checked its output against the Python reference. STL bytes, preview responses, vertex and face arrays and decompressed 3MF members matched. Volumes were compared with a relative tolerance of 1e-12 and an absolute tolerance of 1e-10 mm³.

In the portable Windows apps, six uncached localhost preview requests per design after warmup gave medians of 27.57 → 14.43 ms (keychain), 128.51 → 108.80 ms (creature) and 190.85 → 95.99 ms (relief) from 0.8.2 to 0.8.3. Compared STL, 3MF, cut, multicolor and Orbit kit contents matched after unpacking.
