# LayerAnvil • 08C / v0.8.2

- **What changed** — Added an optional Rust mesh writer in `native/` and `forge/plate.py`, native build and benchmark tools, portable packaging, parity tests and updated studio footers.
- **Why** — Building a Python XML element for each vertex and triangle dominated 3MF exports.
- **How** — PyO3 passes packed coordinates and indices to Rust. Python keeps XML escaping, materials, transforms, validation and ZIP compression. The original writer remains available.
- **Tuning knobs** — `LAYERANVIL_3MF` defaults to `auto`. Use `python` or `rust` to force a writer. Build via `python -m tools.build_native`.
- **Known follow-ups** — Preview and STL generation are unchanged. Profile ZIP compression and STL reload separately before further migrations.

## Timings on Windows x64, Ryzen 7 7700X

Median milliseconds from `python -m tools.benchmark_3mf --rounds 10` on Python 3.12.8, Rust 1.97.1 release. One warmup per writer, then alternating order. Every uncompressed 3MF member matched. Export includes reloading the STL after preview. Writer time includes compression. Neither includes browser or disk time.

| Design | Triangles | Writer Python → Rust | Export Python → Rust | Export speedup |
| --- | ---: | ---: | ---: | ---: |
| Keychain | 1,688 | 10.48 → 2.37 | 12.96 → 4.19 | 3.09× |
| Creature | 15,970 | 113.71 → 27.27 | 134.54 → 42.03 | 3.20× |
| Seeded 160 × 160 relief | 51,390 | 361.11 → 80.13 | 419.97 → 134.42 | 3.12× |

The packaged Windows apps also returned identical 3MF contents over localhost. Six timed requests per version after warmup gave medians of 27.67 → 5.96 ms for the keychain, 140.53 → 51.17 ms for the creature and 419.27 → 149.05 ms for the relief. The short keychain requests had the most timing variation.
