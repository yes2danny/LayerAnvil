# LayerAnvil • 08J / v0.8.9

- **What changed** — Added adaptive 3MF tree settings in `forge/supports.py` and `workshop.py`. Updated Studio, the workshop viewer, kit notes, tests, benchmarks, README and Windows/Rust versions. Shape editor inherits a creature's choice. Other shape projects opt in.
- **Why** — Keep the 72 mm reference trees, including small details. Reinforce higher or longer projections without changing the model.
- **How** — Scan the exported triangle winding. Exclude flat bed faces. Compare the underside and bed footprints in 16 directions. The orange preview shows all downward faces above the bed. Bambu Studio creates the final trees using per-object options. No saved preset changes.
- **Tuning knobs** — At 60 mm underside height, 6 mm beyond the footprint or no flat bed contact, request 3 mm branches and 0.25 mm interface spacing. Long reach also requests 40°. These first-pass values target X2D PLA. Check overrides against custom presets.
- **Known follow-ups** — Inspect the 55 mm print for branch stability, sag, cleanup marks and preserved detail. Only the physical print can establish finish and removal effort. A footprint estimate cannot identify every internal span.

## Checks

Bambu Studio 02.09.02.65 sliced 51 unchanged creatures at both 0.16 mm Standard with Generic PLA and 0.20 mm Standard with Bambu PLA Basic on X2D 0.4 mm. All 102 slices had support and interface extrusion with no slicing warnings. The reference matched 08I for every support segment in both presets, allowing for visit order. The third-party 3MF import notice still appears. Check Objects → Support for the applied settings.

The 55 mm long nose had extrusion in all five sampled sections, including the tip. With 0.16 mm layers, the offline comparison estimated 0.94 g and 2 min 49 s extra over standard trees. The actual Studio job estimate was 12.83 g and 57 min 7 s. These are separate slices.

Run `python -m tools.check_creature` and `python -m tools.support_sample` with the two trusted ZIPs, `--slicer`, `--x2d` pointing to fully resolved local profile JSONs and `--preset 0.16` or `--preset 0.20`. Both checks are offline. 86 unit tests passed, the packaged browser checks passed and 114 responses matched in the plain-geometry comparison.
