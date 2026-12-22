# OpenForge • 07b / v0.7.1

- **What changed** — Updated the light undercoat in `forge/products.py`, its regression tests in `tests/test_contours.py`, the README and the web build labels.
- **Why** — A continuous light insert could show through small gaps in the dark outline or between colors.
- **How** — Inset each color fill separately, round the corners and clip the combined patches to the backing. Narrow details retain the backing color underneath.
- **Tuning knobs** — The 0.4 mm insert uses a 1.15 mm inset with 0.30 mm of expansion. It stays at least 1.45 mm inside the backing edge before simplification.
- **Known follow-ups** — Check opacity and nozzle alignment on a physical print.
