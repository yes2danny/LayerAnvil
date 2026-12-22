# LayerAnvil • 08H / v0.8.7

- **What changed** — Added a thin-detail warning to the generator HTML, CSS and JS. Updated browser tests, release labels, Windows packaging, Rust version and README. Added `tools/quality_check.py`.
- **Why** — A 0.30 mm white stroke survived export but disappeared from the sliced preview with the tested X2D profile.
- **How** — Show the existing precision editor's narrow-region count beside the color controls. With a matching profile, the shortcut opens the Fine walls checkbox. It leaves the choice to the user.
- **Tuning knobs** — The existing 0.4 mm circle test uses `NOZZLE_RADIUS_MM = 0.2` in `forge/precision.py`. It checks entire regions and can miss a thin tip on a wider shape.
- **Known follow-ups** — Inspect the sliced preview. A warning cannot predict every nozzle, filament or slicer. No physical print or fit test was performed.

## Windows export checks

Run from the source tree with two trusted portable ZIPs. Omit `--profiles library` to skip the three AMS comparisons if the two local profiles are unavailable.

```sh
python -m tools.quality_check output/LayerAnvil-Windows-x64.zip output/LayerAnvil-Windows-x64-Rust-0.8.7.zip --profiles library --report output/quality-08h.json
```

All 114 comparisons matched 0.8.1 with automatic threading and with one native worker. The same comparisons passed on 0.8.6. The 21 design cases cover lettering, a creature, a 51,390-triangle relief, four presets, all eight product types, raster and vector art, and three targeted recolors. The checks also cover splits, flat bases and Orbit. Raw STL, preview and inspection responses matched exactly. ZIP and 3MF comparisons read every member, including nested plates, ignoring compression and timestamps. Trimesh independently confirmed 100 closed, consistently wound, positive-volume kit STLs.

## Slicer checks

Bambu Studio 02.09.02.65 sliced seven sample plates. The five-color X2D test uses a 0.30 × 5 mm white stroke and a separately recolored 0.60 × 0.60 mm square. With the tested standard profile, the stroke had no white extrusion. With **Fine walls for AMS export** enabled, the white line appeared on all three face layers at 4.2, 4.4 and 4.6 mm. Both modes were available in the original release. The new warning helps identify when to try the setting. The slice estimate increased from 1 h 35 min 29 s to 1 h 42 min 14 s in this example.

All seven plates sliced successfully from 0.8.1, 0.8.6 and 0.8.7. Layer counts and warnings matched across versions. Four plates produced identical commands after stripping comments. The creature, relief and four-color AMS badge also varied between repeated slices of the same original file. The creature carried the same floating-region warning throughout. Check orientation and supports before printing.

The 79 native unit tests passed. Python mode passed 78 with one skipped. Browser tests covered profile availability, opt-in behavior, AMS export, mobile layout, recovery and cuts. Both releases rejected an STL missing a triangle. A synthetic vector-only inlay without raster pixels still returns a terse `'cols'` error when switched to Stamp. A complete raster stamp passed.
