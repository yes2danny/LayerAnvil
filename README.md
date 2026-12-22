# OpenForge

Make a two-piece puzzle box from a number. **Orbit** is a cylindrical vault with two internal pins. Twist, lift and occasionally backtrack to guide both pins through a hidden maze. No fasteners, magnets, glue, AI model or account required.

![CAD render of the two Orbit parts and two fit rings](docs/orbit.png)

**Prototype 0.1.0 · Physical testing pending.** The image shows a render of the exported geometry. Colors distinguish parts. One filament is enough.

## Print the first box

[Download the complete print kit](https://github.com/yes2danny/OpenForge/releases/download/v0.1.0/Orbit-Classic-847291.zip) or use the [sample files](examples/Orbit). Start with [the print guide](docs/PRINT.md).

| Plate | Contents | X2D PLA estimate |
| --- | --- | --- |
| [01 · Fit](examples/Orbit/01-fit.3mf) | Two rings with the same pin and track profile | 19.7 g · 52 min |
| [02 · Orbit](examples/Orbit/02-orbit.3mf) | Hollow core and fluted lid | 85.2 g · 4 h |

Seed 847291, Classic, 0.35 mm radial clearance. Closed size Ø66 × 59.4 mm. The cavity has a 48 mm bore, 53.4 mm deep with a small chamfer at the floor. The solution has 15 straight moves plus removal. A move can cross multiple ticks.

The estimates come from slicing the same parts in a local Bambu Studio X2D project with a 0.4 mm nozzle, Generic PLA, 0.20 mm layers, 3 walls and 15% gyroid. Both plates sliced without warnings. The downloadable 3MF files contain geometry only. Choose your own machine and material in your slicer.

## Generate another puzzle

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

Change the seed, difficulty or clearance, then generate a kit. Drag to inspect the actual STL meshes. Use **Solution** to step through the opening path one grid edge at a time. Download the ZIP to keep your design. The studio runs on loopback and discards temporary builds.

For a scriptable build, run the generator directly.

```sh
python -m forge --seed 847291 --level classic --gap 0.35
python -m unittest discover -s tests -v
```

Outputs go under `output/`. Use `--out` to supply a dedicated destination. A repeat build replaces the files of the same name. Each kit contains print-oriented STLs, two 3MF plates, checks.json, a guide and a separate SPOILER.txt with assembly and opening steps.

| Level | Rows | Straight moves | Required downward steps during opening |
| --- | ---: | ---: | ---: |
| mini | 4 | 5–9 | 0 minimum |
| classic | 5 | 11–16 | 1 minimum |
| expert | 7 | 19–27 | 3 minimum |

## Mechanism and validation

- [Maze](forge/maze.py) uses randomized Kruskal spanning trees on ten angular columns. Breadth-first search finds the unique simple route. Rejection sampling selects for move count and backtracking. One cell spans 18° or 9 mm. A seam separates the two identical half-cylinder tracks.
- [CAD](forge/cad.py) revolves sloped channel profiles and subtracts them from the cup. Mirrored-position pins project from the sleeve wall. The lid flips for printing to grow the pins inward at 45°. The fit rings preserve the mating diameters.
- [Checks](forge/verify.py) intersect solid sweeps of both pins with the core along every allowed edge and the exit. Midpoint probes test omitted edges, the seam and closed rim positions. The [builder](forge/build.py) checks closed, positive-volume STL meshes after writing them.
- The model assumes rigid parts on a common axis. Checks do not rule out shortcuts from tilting, flex or manufacturing error. Friction, seam quality, wear and layer adhesion need print testing. Difficulty describes the generated path, not solve time.

For feedback, include your seed, clearance and slicer settings along with the first step that binds. Keep spoilers out of issue titles.

## Use and licensing

**Source-available for noncommercial use.** The software uses [PolyForm Noncommercial 1.0.0](LICENSES/PolyForm-Noncommercial-1.0.0.txt). Original designs, models, images and documentation use [CC BY-NC-SA 4.0](LICENSES/CC-BY-NC-SA-4.0.txt). See [LICENSE](LICENSE) for scope, attribution and commercial inquiries.
