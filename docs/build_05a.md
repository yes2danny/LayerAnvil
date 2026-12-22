# OpenForge • 05a / v0.5.0

- **What changed** — The generator offers flat color faces, aligned multicolor 3MFs, a local Bambu Studio export and a searchable, numbered design library.
- **Why** — Keep a drawing's silhouette and internal details at one height, and let the same name select a full 3D figure.
- **How** — `products.py` and `tracing.py` partition a face into regions. `workshop.py` checks their combined volume. `ams.py` maps shared colors to the same filament. `catalog.py`, `shelf.js`, `paired.py` and the viewer connect names to artwork and optional indexed meshes. `test_products.py` covers these exports.
- **Tuning knobs** — Set face depth, edge smoothing, rim, loop angle, hole and palette. The default backing is 4 mm and the face is 0.6 mm. Local Studio export accepts up to four colors and a 256 mm square four-PLA profile.
- **Known follow-ups** — Print and inspect narrow outlines and small tabs. Check flushing and spool assignments on the actual printer. Figure colors are for preview only.
