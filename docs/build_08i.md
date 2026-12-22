# LayerAnvil • 08I / v0.8.8

- **What changed** — Creature studio now requests removable tree supports in standalone and kit 3MFs. Updated `forge/plate.py`, `forge/workshop.py`, the workshop UI, release labels, Windows packaging, README, tests, benchmark and quality tools.
- **Why** — The belly, paws and cheeks can start above the previous layer. Bambu Studio flagged floating regions. Its generic Arachne setting also skipped layers near a floppy-eared creature's horn tip.
- **How** — Set Bambu Studio options on the creature object only. Include small overhangs and request Classic walls on horned creatures. No supports are fused to the mesh. The printer and filament profiles stay local.
- **Tuning knobs** — **Bambu Studio tree supports · 3MF** defaults on for new and existing creatures. Clear it to restore plain 3MF output. STL, converted shape projects and slicers that ignore object settings require manual support setup.
- **Known follow-ups** — Check contact marks and removal around facial details on a physical print. No print was started.

## Bambu Studio 02.09.02.65

The 72 mm round-eared creature has 15,970 triangles. The table uses the installed X2D 0.4 mm nozzle and Bambu PLA Basic presets, including inherited values. Time and material are slicer estimates.

| 3MF | Layers | Time | PLA | Result |
| --- | ---: | ---: | ---: | --- |
| 0.8.7 · 0.20 mm Standard | 357 | 39m 32s | 21.25 g | Floating regions |
| 0.8.8 · 0.20 mm Standard | 357 | 43m 02s | 22.14 g | Supports and interface, no warning |
| 0.8.8 · 0.12 mm High Quality | 594 | 1h 43m 35s | 21.30 g | Supports and interface, no warning |

Both Standard slices ended at 71.4 mm on the taper. The model remains 72 mm tall. The 35 and 135 mm sprout designs and the 72 mm floppy-eared horn also sliced without warnings on the X2D profile.

All 48 combinations of ears, expression and crown at 72 mm plus three sprout sizes (35, 65 and 135 mm) sliced with support paths, support interfaces and zero warnings. Preview bytes, STL and core 3MF model XML matched 0.8.7 in all 51 cases. All 114 compatibility comparisons passed against both 0.8.7 and 0.8.1 with plain creature export selected. All 80 native unit tests and the portable browser checks passed. Python mode passed 79 tests with one skipped.

## Reproduce on Windows

Use trusted ZIPs. The slicer test compares previews, STLs and 3MF model XML, verifies the kit and requires real support paths without warnings. It uses a 256 mm virtual build height because the generic CLI defaults to 100 mm. The compatibility test requests plain creature 3MFs to compare older releases.

```powershell
$old = "output/LayerAnvil-Windows-x64-Rust-0.8.7.zip"
$new = "output/LayerAnvil-Windows-x64-Rust-0.8.8.zip"
python -m tools.check_creature $old $new --slicer "C:\Program Files\Bambu Studio\bambu-studio.exe" --report output/creature-slices-08i.json
python -m tools.quality_check $old $new --plain-creature --profiles library --report output/quality-08i.json
```
