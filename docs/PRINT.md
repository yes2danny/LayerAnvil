# Orbit • Print and assembly

Keep parts from the same kit together. The two plates use matching pin geometry. Print plate 1 first. Each 3MF contains both parts for one plate. Use the STLs instead if your slicer prefers individual parts. Units are millimetres.

## Slicer setup

- PLA, 0.4 mm nozzle, 0.20 mm layers, 3 walls, 4 bottom layers, 5 top layers, 15% gyroid. Start with a calibrated PLA profile. The reference slice used 0.15 mm elephant foot compensation.
- Keep 100% scale. Use the supplied orientations without supports, raft or brim. The core stands on its wide foot. The lid prints with its decorated face on the bed and the opening up.
- Keep the seam away from the pins and entry slots where possible. Check the first layer and the two small inward projections in the preview. Both parts use the same filament. Render colors distinguish the parts.
- On a Bambu machine, select the actual machine, build surface and loaded filament before printing. The portable files have geometry only.

## Plate 1 • Try the fit

1. Stand the tall ring on its wide flange. The two straight entry slots should face up.
2. Flip the short ring so its pins are nearest the bottom. Align the wide vertical groove on the short ring with the wide groove on the flange. Guide both pins into their slots.
3. Lower the ring gently to the stop. Looking down, turn the short ring **counterclockwise one tick (18°)**. It should resist lifting. Turn clockwise one tick and lift it off. Repeat several times.
4. A good fit slides under light finger pressure with little rocking. Remove strings or seam bumps. If both pins drag uniformly, try 0.40 or 0.45 mm clearance. For a rattly fit try 0.30. Change by 0.05 mm, regenerate and print the test again. Keep the same settings for plate 2.

## Plate 2 • Assemble the box

1. Keep it empty for the first few cycles. Check that both pins are intact. Clear any strings from the channels. Keep the core upright.
2. Flip the lid so the circular design is on top. Line up the wide grooves as before. Insert both pins and lower until the first stop. The lid will still sit high.
3. Follow **ASSEMBLE AND LOCK** in the matching SPOILER.txt, or open SPOILER.html in a browser for a printable map. To replay the steps, open design.orbit.json in LayerAnvil and select Guide then Assemble. Hold the foot still. Each tick is 18°, each vertical level is 9 mm. Measure the visible gap between the flange and the bottom of the lid. A folded strip of paper marked every 9 mm makes a useful gauge.
4. In the home position both marks align, the gap is roughly 0.6 mm and pulling straight up meets a stop. Use **OPEN** in the same file to check the return route. For a blind solve, have someone else assemble it first.

If it sticks, release pressure and back up a fraction. Check the tilt and both pins. Never force a turn. This is a puzzle with sliding parts, not secure storage. Keep valuables out until you have tested reliable reopening.

### Reporting a print

Include the design code from checks.json, seed, level, diameter, clearance, material, nozzle, layer height, and which turn or height caused trouble. A photo of the pins and entry slots helps. See the project LICENSE for use and attribution.
