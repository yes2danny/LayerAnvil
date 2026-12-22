# LayerAnvil • 08F / v0.8.5

- **What changed** — Added a private Rayon pool for STL facet generation, mesh validation and 3MF rows, plus parallel generator contours. Updated the Windows launcher, studio, tests and benchmark tools.
- **Why** — Independent triangle and outline calculations can run concurrently. Small jobs often cost less than dispatching them.
- **How** — Respect CPU affinity. Keep volume accumulation, contour intersections, saved IDs and output ordering deterministic. Use independent processes for GIL-bound Manifold outlines and fall back locally if the helpers fail.
- **Tuning knobs** — `LAYERANVIL_THREADS=1` disables these workers. Auto uses half the available logical CPUs rounded up, both on a two-thread machine, maximum 16. Parallelize from 8,192 STL faces, 12,288 validation faces or 4,096 XML rows. Multicolor masks of 10,000+ cropped pixels can use up to three helpers, budgeting 1 GiB each plus 1 GiB headroom when memory is known.
- **Known follow-ups** — ZIP compression and some geometry operations remain serial. Test other physical CPUs before generalizing these timings.

## Windows x64 • Ryzen 7 7700X

Median milliseconds over 10 measured trials after warmup via `python -m tools.benchmark_parallel --rounds 10`. Separate processes alternated on the same 16-thread CPU. Auto selected 8 workers. All measured results matched between modes. Timings exclude pool startup, browser and disk writes.

| Operation | 1 worker | 2 workers | Auto | Speedup vs 1 |
| --- | ---: | ---: | ---: | ---: |
| Keychain preview | 7.22 | 7.21 | 7.45 | 0.97× |
| Creature preview | 85.29 | 84.36 | 84.80 | 1.01× |
| Relief STL write | 2.151 | 1.413 | 1.025 | 2.10× |
| Relief validation | 2.946 | 2.238 | 1.386 | 2.13× |
| Relief mesh XML | 7.097 | 4.228 | 2.269 | 3.13× |
| Relief 3MF after preview | 90.46 | 88.31 | 85.59 | 1.06× |
| Relief preview | 73.83 | 71.24 | 71.81 | 1.03× |
| Small icon preview | 23.52 | 23.41 | 23.24 | 1.01× |
| Inlay badge preview | 77.09 | 68.70 | 55.48 | 1.39× |
| Gradient trace | 89.00 | 70.54 | 52.78 | 1.69× |
| Gradient preview | 105.77 | 86.62 | 67.59 | 1.56× |

Windows affinity checks with 1, 2, 4, 8 and 16 allowed logical CPUs selected 1, 2, 2, 4 and 8 workers respectively. The relief STL matched at every setting. In the 0.8.4 and 0.8.5 portable apps, ten uncached localhost preview requests per design after warmup yielded medians of 45.85 → 45.38 ms for the icon, 102.87 → 62.13 ms for the badge and 131.92 → 90.31 ms for the gradient. Tested STL, unpacked 3MF and kit contents matched, including edited colors and Orbit.
