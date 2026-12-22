# OpenForge

Draw a maze or pick a seed, play it in 3D, then print a prototype. **Orbit** is a cylindrical vault with two internal pins. Twist, lift and occasionally backtrack to guide both pins through a hidden maze. No fasteners, magnets, glue, AI model or account required.

![CAD render of the two Orbit parts and two fit rings](docs/orbit.png)

**v0.2.0 · Physical testing pending.** The render shows the exported geometry. One filament is enough.

[Download the portable Windows x64 studio](https://github.com/yes2danny/OpenForge/releases/download/v0.2.0/OpenForge-Windows-x64.zip) · [Get the smaller Solar print kit](https://github.com/yes2danny/OpenForge/releases/download/v0.2.0/Orbit-Solar-54.zip)

Extract the entire Windows ZIP and run **OpenForge.exe**. Keep the console open while using the local browser app. The portable build is unsigned and includes its own Python runtime. Source installation instructions are below.

![Orbit's editable model and generated dimensions](docs/studio.png)

## Design and test

1. **Generate.** Pick a seed, level count, diameter (54, 66 or 84 mm), finish and clearance. Optionally engrave up to three letters or digits. Diameter changes the bore while preserving wall and track depth. The fit rings update too.
2. **Draw route.** Trace an opening path from S to E with the mouse, touch or arrow keys. Backtrack to erase. Finish completes the shortest legal continuation. Use current copies the displayed solution for editing. After building, Shuffle preserves the drawn route and regenerates the branches. Use random releases the route and enables difficulty selection again.
3. **Play.** Move one tick at a time. Looking down, right turns counterclockwise and left turns clockwise. Up lifts and down lowers. Try Hint from any dead end, Undo a move or show the track. X-ray follows a pin through the translucent cover.
4. **Guide.** Play the opening or assembly sequence or inspect a single position. Print card downloads a self-contained HTML map and motion tables. Steps count individual grid edges and final removal. Moves group consecutive edges and exclude removal.
5. **Keep a design.** Save project downloads a small .orbit.json file that you can reopen in the studio. Export print kit includes it with the printable parts, checks and spoilers. Export individual 3MF plates from the same menu.

The play controls follow the maze graph. The generated CAD undergoes separate geometry checks. Neither measures physical fit.

## Print the first box

[Download the complete print kit](https://github.com/yes2danny/OpenForge/releases/download/v0.2.0/Orbit-Classic-847291.zip) or use the [sample files](examples/Orbit). Start with [the print guide](docs/PRINT.md).

| Plate | Contents | X2D PLA estimate |
| --- | --- | --- |
| [01 · Fit](examples/Orbit/01-fit.3mf) | Two rings with the same pin and track profile | 19.7 g · 52 min |
| [02 · Orbit](examples/Orbit/02-orbit.3mf) | Hollow core and fluted lid | 85.2 g · 4 h |

Seed 847291, Classic, 0.35 mm radial clearance. Closed size Ø66 × 59.4 mm. The cavity has a 48 mm bore, 53.4 mm deep with a small chamfer at the floor. The solution has 15 straight moves plus removal. A move can cross multiple ticks.

The estimates come from slicing the same parts in a local Bambu Studio X2D project with a 0.4 mm nozzle, Generic PLA, 0.20 mm layers, 3 walls and 15% gyroid. Both plates sliced without warnings. The downloadable 3MF files contain geometry only. Choose your own machine and material in your slicer.

The alternate 54 mm Solar example uses Mini, seed 847291, OF initials and 0.35 mm clearance. It has a 36 mm bore and five moves. The same X2D slicing setup estimated 15.7 g / 44 minutes for its test rings and 56.4 g / 2 h 57 min for its box.

## Run from source

On Windows, extract the full repository, install Python 3.12 (including the Python launcher) or uv, and double-click **OpenForge.cmd**. The first start needs internet access to install dependencies. A local browser window opens. Close the terminal to stop the server.

For other platforms or manual installation, use Python 3.12 from the repository root.

```sh
python -m venv .venv
# Linux / macOS
source .venv/bin/activate
# Windows PowerShell instead uses .\.venv\Scripts\Activate.ps1
python -m pip install -r requirements.txt
python -m forge.studio
```

The studio serves only on loopback. It keeps the four most recent builds in memory during the session. Save before closing. Set OPENFORGE_NO_BROWSER=1 to launch without opening a tab.

For a scriptable build, run the generator directly.

```sh
python -m forge --seed 847291 --level classic --gap 0.35
python -m forge --level mini --diameter 54 --finish solar --initials OF
python -m unittest discover -s tests -v
```

Rebuild a saved design with `python -m forge --project design.orbit.json`. Outputs go under `output/`. Use `--out` to supply a dedicated destination. A repeat build replaces the files of the same name. Each kit contains print-oriented STLs, two 3MF plates, checks.json, a guide and separate SPOILER.html and SPOILER.txt files with assembly and opening steps.

| Level | Rows | Straight moves | Required downward steps during opening |
| --- | ---: | ---: | ---: |
| mini | 4 | 5–9 | 0 minimum |
| classic | 5 | 11–16 | 1 minimum |
| expert | 7 | 19–27 | 3 minimum |

A hand-drawn path overrides the move target for its level count. The generator contracts the drawn path before adding branches and verifies that no shortcut has replaced it.

## Development

The core tests need only requirements.txt. To exercise a complete browser session, install Playwright in a separate test environment with the project dependencies and Chrome available. Run `python -m tools.browser_smoke`. To build the portable package, run `python tools/windows.py` in a clean Windows x64 Python 3.12 environment with requirements.txt and PyInstaller 6.22.3. Test the extracted build with `python -m tools.browser_smoke output/OpenForge-Windows-x64.zip` from the test environment.

## Mechanism and validation

- [Maze](forge/maze.py) uses randomized Kruskal spanning trees on ten angular columns. Breadth-first search finds the unique simple route. Rejection sampling selects for move count and backtracking. One cell spans 18° or 9 mm. A seam separates the two identical half-cylinder tracks.
- [CAD](forge/cad.py) revolves sloped channel profiles and subtracts them from the cup. Mirrored-position pins project from the sleeve wall. The lid flips for printing to grow the pins inward at 45°. The fit rings preserve the mating diameters.
- [Checks](forge/verify.py) intersect solid sweeps of both pins with the core along every allowed edge and the exit. Midpoint probes test omitted edges, the seam and closed rim positions. The [builder](forge/build.py) checks closed, positive-volume STL meshes after writing them.
- The model assumes rigid parts on a common axis. Checks do not rule out shortcuts from tilting, flex or manufacturing error. Friction, seam quality, wear and layer adhesion need print testing. Difficulty describes the generated path, not solve time.

For feedback, include your seed, clearance and slicer settings along with the first step that binds. Keep spoilers out of issue titles.

## Use and licensing

**Source-available for noncommercial use.** The software uses [PolyForm Noncommercial 1.0.0](LICENSES/PolyForm-Noncommercial-1.0.0.txt). Original designs, models, images and documentation use [CC BY-NC-SA 4.0](LICENSES/CC-BY-NC-SA-4.0.txt). See [LICENSE](LICENSE) for scope, attribution and commercial inquiries.
