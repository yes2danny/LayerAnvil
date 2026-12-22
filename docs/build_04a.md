# OpenForge • 04a / v0.4.0

- **What changed** — Added a generator at the top of the gallery, a local source library, eight product types, adjustable color bands, print kits and collection ZIPs. The generator and shape editor pass projects back and forth.
- **Why** — Use one character, logo or 3D source to make a family of printable objects.
- **How** — `catalog.py` stores named designs. `tracing.py` projects CAD or segments artwork into nested outlines. `products.py` builds hardware and layers. `sculpt.py` inflates artwork. `plate.py` and `workshop.py` export and verify parts. Browser and mesh tests cover the round trip.
- **Tuning knobs** — 28–150 mm artwork or figure height, 1–6 art colors, 0.4–1.4 mm bands, 3–8 mm holes, custom magnet pockets, projection angles and silhouette fullness.
- **Known follow-ups** — Physical samples and fit tests. Inferred backs are stylized. Very fine strokes can disappear. Figure previews have color while their print meshes use a single solid.
