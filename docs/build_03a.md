# OpenForge • 03a / v0.3.0

- **What changed** — Added the gallery, keychains, reliefs, creature studio, shape editor and STL import. Orbit projects still open in the original puzzle workspace.
- **Why** — Let makers design outside the puzzle templates and refine individual parts.
- **How** — forge/shapes.py composes solids and cuts. forge/flat.py builds lettering and heightfields. forge/figures.py produces editable shape lists. forge/workshop.py shares mesh checks and exports across these tools.
- **Tuning knobs** — Sizes and positions in mm, rotations in degrees, 160 samples along the longest art dimension and 64 operations per model.
- **Follow-ups** — Physical print tests, multicolor slicing and mesh editing beyond solid operations. Colors are preview only.
