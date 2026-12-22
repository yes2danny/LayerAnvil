# OpenForge • 08a / v0.8.0

- **What changed** — Added precision color editing and review (`forge/precision.py`, `products.py`), cutting and base trimming (`cuts.py`), and local draft recovery (`recovery.py`). Updated the studio routes, shared project builder, web tools, README and tests.
- **Why** — Fix a single color spot, prepare solids for the bed and recover edits after closing the app.
- **How** — Identify connected faces before grouping by filament. The SVG editor and exported layers use the same boundaries. Image imports sample existing colors without mixing neighboring pixels. The cut tool tests placements, reloads the exported STLs and checks bed contact. Recovery alternates between two local files per tool.
- **Tuning knobs** — Review areas under 1 mm² or unable to contain a 0.4 mm circle. Allow five filaments including the backing. Cut controls step by 0.01 mm. Color drafts save after 450 ms of inactivity.
- **Known follow-ups** — Inspect fine details, cut-face fit and supports on physical prints. Cutting exports solid geometry only. Keep permanent project copies separately.
