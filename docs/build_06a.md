# OpenForge • 06a / v0.6.0

- **What changed** — Added pre-separated vector artwork, a balanced keychain loop, a buried light undercoat and optional fine wall settings for AMS projects.
- **Why** — Preserve thin marks, reduce jagged color boundaries and help asymmetrical keychains hang upright.
- **How** — `contours.py` validates bounded rings and disjoint fills. `products.py` places a loop on the area centroid axis and subtracts the undercoat from the backing. `workshop.py`, `ams.py` and the generator UI preserve color assignments. `test_contours.py` checks geometry, exports and profile handling.
- **Tuning knobs** — 0.4 mm undercoat, 1.45 mm edge inset, 2.4 mm nominal loop wall and Arachne with top, outer wall and gap fill speed limits of 40, 45 and 50 mm/s.
- **Known follow-ups** — Measure physical color coverage, bore fit, loop strength and balance with a ring. Image imports still use sampled pixels. The vector option requires a source with prepared contours.
