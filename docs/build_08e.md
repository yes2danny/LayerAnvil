# LayerAnvil • 08E / v0.8.4

- **What changed** — Added Rust artwork processing in `native/src/trace.rs` and `forge/tracing.py`, with PyO3 bindings, packaging, studio footers, parity tests and a benchmark.
- **Why** — Repeated screen-sized floods, palette clustering and per-ring smoothing added delay on multicolor previews.
- **How** — Rust fills edge-connected backgrounds, clusters RGB bins, selects representative inks, generates ordered contour rectangles, smooths sampled rings and rasterizes model views. NumPy retains palette tie ordering and curve sampling. Manifold still unions, offsets and simplifies polygons so saved detail IDs remain stable.
- **Tuning knobs** — `LAYERANVIL_TRACE` accepts `auto`, `python` or `rust`. The 256-pixel artwork limit, 9,500 runs, eight clustering iterations and eight smoothing passes are unchanged.
- **Known follow-ups** — Polygon operations still dominate full tracing. Existing vector drawings bypass raster tracing as before.

## Timings on Windows x64, Ryzen 7 7700X

Median milliseconds from `python -m tools.benchmark_trace --rounds 10` on Python 3.12.8 and Rust 1.97.1 release. Each pair shows Python → Rust. One warmup per backend preceded ten alternating trials. The test cleared trace and preview caches and held both mesh backends fixed. Timings exclude browser, disk and parity checks.

| Input | Background | Color segmentation | Contour runs | Silhouette with polygon processing | Full color trace | Uncached preview |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 × 64 icon | 0.289 → 0.022 | 0.295 → 0.046 | 0.078 → 0.017 | 1.867 → 1.798 | 10.92 → 10.23 | 25.41 → 25.38 |
| 160 × 128 inlay | 1.139 → 0.069 | 5.895 → 0.130 | 0.131 → 0.021 | 5.650 → 5.325 | 64.91 → 54.94 | 82.83 → 73.06 |
| 256 × 256 gradient | 3.385 → 0.191 | 18.879 → 0.655 | 0.248 → 0.037 | 8.997 → 8.746 | 108.42 → 83.98 | 126.15 → 101.45 |

The Sprout front view including model assembly took 78.99 → 43.61 ms. Masks, palette order, labels, polygon coordinates, preview responses and rendered pixels matched across the timed trials.

The initial six-request portable test gave a slower icon result (28.36 → 35.45 ms). A longer run of 30 alternating localhost previews per version gave 42.10 → 44.32 ms for the icon, 95.87 → 90.26 ms for the badge and 145.60 → 121.31 ms for the gradient. Small icon timings varied considerably. No speed gain was established for that preview. The two builds produced identical tested STL, unpacked 3MF and print-kit contents, including recoloring a highlight using an 08D detail ID.
