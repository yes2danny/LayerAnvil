# <img src="forge/web/anvil.png" alt="" width="48" height="48" valign="middle"> LayerAnvil

Turn a drawing, logo or 3D model into a collection of printable objects. Type a short request, adjust the design in a live 3D preview and export the files for your slicer. The studio runs locally without an account, cloud service or trained model.

**[Discover preview · 08O](docs/build_08o.md)** — Open Discover from the studio home page. Browse MakerWorld in your browser, paste a full model or profile link, and check the selection locally. Choose a downloaded 3MF or drop it into the inspector to review it offline without a printer or account. This shows project defaults and selected object and part support settings. Verify part settings, nozzle, plate and AMS assignments in the slicer.

For link review, run the optional [Bambuddy companion](https://github.com/yes2danny/bambuddy/blob/codex/layeranvil-handoff/LAYERANVIL.md) on the same computer. After installing the companion, open **Start LayerAnvil Discover.cmd** in the Windows preview. Check a link and open the review. Finish local setup and sign in when prompted, then choose Resolve. Press Ctrl+C to exit. If you closed the console, use **Stop Bambuddy.cmd**. The companion has its own license, account setup and data. LayerAnvil receives no login or printer code. The website and Resolve need internet access. Printer controls and remote access are outside this preview.

**[MacBook and iPhone development starts here](MACBOOK_HANDOFF.md)** · [Build 08K](docs/build_08k.md) · [Support settings and tests](docs/build_08j.md)

[Download LayerAnvil 0.8.10 for Windows x64](https://github.com/yes2danny/LayerAnvil/releases/download/v0.8.10/LayerAnvil-Windows-x64-Rust-0.8.10.zip) · [Release notes, checksum and examples](https://github.com/yes2danny/LayerAnvil/releases/tag/v0.8.10)

**Phone status.** Touch rotation, pinch zoom and landscape editing are available in the web interface. The Python and Rust engine still runs on the host computer. Run `python -m tools.iphone_simulator` on a configured Mac to test in Simulator Safari. This release has no standalone iOS app.

Extract the full Windows ZIP and run **LayerAnvil.exe**. Keep the console open while using the studio. The portable build is unsigned and includes its own Python runtime. See [Run from source](#run-from-source) for other platforms.

**OpenForge is now LayerAnvil.** Your existing `.forge.json` and `.orbit.json` projects still open. The **GitHub** link in the app opens [the public repository](https://github.com/yes2danny/LayerAnvil).

**In the studio** — [Recolor one detail](#precision-color), check small features, [split models or flatten a base](#split-or-flatten-base), and [recover recent edits](#local-recovery). When upgrading, copy your existing `library` folder beside the new executable to keep your designs, previews and printer profiles.

![A layered Sprout keychain in the LayerAnvil generator](docs/generator.png)

## Make a collection

1. Try **65 mm Sprout keychain with a 5 mm hole**. Change the product to **Magnet** or **Figure** to reuse the source. The **All 8 products** button builds a ZIP with separate folders and a list of checks or skipped items in `collection.json`.
2. Drop in a PNG, JPG, WebP, closed STL or saved shape or creature project. For best results, use flat colors and a clear silhouette on transparent or even backgrounds. The longest sampled image dimension is 256 pixels. **Source & detail** controls background removal, smoothing and color reduction. For 3D inputs, change the view angle or tilt, or select **Edit shapes** to move individual parts.
3. Choose **Add to library** and give the source a name such as **Rocket**. Now try **Rocket 8x2 mm magnet** or **55 mm Rocket keychain "ALEX"**. The parser matches local names, products, dimensions, colors by count and quoted labels. New subjects need an image or model. The built-in names are Sprout, Pebble, Echo and Star.
4. Use **Save project** to preserve a specific product and its settings. **Print kit** includes the project, STL, 3MF, measurements and print notes. See [the Sprout collection](https://github.com/yes2danny/LayerAnvil/releases/download/v0.4.0/Sprout-Collection.zip) for a complete example.

**Sizing.** For flat products the requested size is the long side of the artwork before the rim, tabs and label. Read final dimensions below the preview. For figures the size controls height. Images produce a rounded silhouette with a relief face and inferred back. Use an actual model to preserve details on all sides. Fine features can disappear during tracing or slicing.

| Product | Geometry and printing |
| --- | --- |
| Keychain and necklace | One adjustable reinforced loop or two chain tabs. Size the holes to your rings. |
| Magnet and badge | A recessed pocket with 0.35 mm diameter and 0.2 mm depth clearance, or a plain back for a pin. Check bridging and fit. |
| Stamp and clay cutter | Mirrored contact face or stepped perimeter wall with a wide press flange. |
| Standee and figure | An upright relief on a foot or a volumetric model. Check base contact, balance and supports. |

**Flat color inlays.** Try **65 mm flat Sprout keychain** or enable **Flat color inlay** on a keychain, badge, magnet or necklace. The colors share a flush face on a continuous backing. Change the numbered swatches to match your available filaments. Try **Smooth color outlines** under **Source & detail** for small stair steps. Inspect the final strokes at nozzle scale. The default 0.6 mm face spans three 0.2 mm layers. Use **3MF** or the aligned parts in the kit for color. The single STL is the outer shape. Height changes alone cannot color an inlay.

**Keychain finish.** Select **Balance loop over center** or ask for **65 mm balanced flat Sprout keychain**. The loop follows the area centroid of the silhouette before adding the tab or a name. The calculation assumes uniform density. Actual tilt depends on the ring, infill, lettering and filament. Clear the checkbox for a tab on the outermost point.

Under **Source & detail**, flat inlays support these optional controls.

- **Use vector outlines** appears for artwork with pre-separated contours. This keeps clean curves and a fixed palette. Turn it off to resample the image and change the number of colors. For source authors, the optional `contours` field on an artwork source contains `extent` (longest side), `outline` (closed polygon rings), `edge` (hex color) and `fills` (one to five disjoint regions, each with `color` and `rings`). Use Y-up XY points, counterclockwise outlines and clockwise holes. See [the example and checks](tests/test_contours.py). Normal image imports still use pixels.
- **Light undercoat** adds a hidden 0.4 mm layer of the lightest available color inside the backing of a keychain, badge or necklace. Each patch sits inside a single color region, away from outlines and seams. Narrow details keep the backing color underneath. Check the material boundaries and added filament changes in the slicer. Physical opacity depends on filament and settings.
- **Thin detail check (0.8.7, build 08H)** warns beside the color controls if a region cannot fit a 0.4 mm circle. Check those details in your slicer. With a compatible profile, **Review Fine walls for AMS** takes you to the optional setting without changing it. [See the quality checks](docs/build_08h.md).
- **Fine walls for AMS export** selects Arachne walls and caps top, outer wall and gap fill speeds at 40, 45 and 50 mm/s respectively in compatible profiles. Slower existing values are preserved. Inspect the sliced toolpaths and check purge volumes for your specific materials.

**Raised color bands.** Turn off **Flat color inlay** for a backing plus nested layers of colored detail. Open `layered.3mf` as an assembly or import the files under `colors/` together as parts of one object, keeping the original coordinates. Assign the filaments in your slicer. For manual changes, use the regular one-piece model and follow the height table in `PRINT.txt`. Its layer numbers assume 0.20 mm including the first layer. Other products show preview colors only.

**Your library.** Sources stay under `library/` beside the executable or in the source checkout. Copy that folder when upgrading. You can also drop saved shape and creature projects into it as `Your Name.forge.json`. To pick the first design, put its name on one line in `library/first.txt`. Keep private designs out of shared archives. The folder is ignored by Git.

**Bambu Studio projects.** The **AMS project** button uses a local PLA profile for the selected color count. To set one up, save a trusted four-filament project for a 256 × 256 mm bed with the origin at the front left. Open the 3MF as a ZIP and copy its `Metadata/project_settings.config` file to `library/ams-profile.json`. Check the settings first. The project embeds the profile including custom G-code and updates the display colors. This profile covers up to four unique colors including the backing.

For **five colors on the X2D**, save a separate five-PLA Studio project with two 0.4 mm nozzles and the same bed size. Copy its checked settings file to `library/ams-profile-5.json`. LayerAnvil assigns project colors 1–4 to the main nozzle and 5 to the auxiliary nozzle. Load the first four in the AMS and the fifth on the external feed for the other nozzle. Verify your physical routing and match each spool in Studio. An unused slot never needs to be loaded for the design.

Open the resulting file as a project, check printer, plate, purge volumes and material, map spools, and slice in Studio. LayerAnvil does not send jobs or read your AMS. The portable download includes no printer profile or personal library.

**Numbered collections.** For thumbnail browsing, add a `library/catalog.json` beside your local sources. The name in each entry must match the file stem before `.forge.json`. The following entry registers a local design named Sun.

    {"title":"My collection","items":[{"name":"Sun","number":1,"aliases":["Sunny"]}]}

Use **#001 keychain** or **Sunny badge**. An optional `library/previews.json` maps source names to base64 PNG strings. Artwork sources can also carry a closed, colored mesh for figure mode. See [the surface decoder](forge/paired.py) and [the cube example](tests/test_products.py) for the indexed format. Figure STL exports contain a single solid with a base, with colors in the viewer only.

![The gallery with the generator and original design tools](docs/gallery.png)

## Precision color

Try **flat Sprout keychain** or use **Flat color inlay** on a keychain, badge, magnet or necklace. Artwork, pre-separated vector outlines and projections of 3D shapes all use the same editor.

1. Open **Precision color** below the preview. Click a detail or use the left and right arrow keys to step through areas from smallest to largest. Scroll to zoom, drag to pan or use **Zoom to detail**.
2. Choose **Review** to step through regions smaller than 1 mm² or too narrow to contain a 0.4 mm circle. These include intentional highlights. Check the slicer before changing them. The review flags never delete a detail.
3. Assign an existing swatch or enter a six-digit hex color. The editor counts up to five active filaments including the backing. Match a spot to the surrounding color to merge it. Use the main swatches for a whole color, the rim or a label.
4. Undo, redo or restore a detail, then **Apply changes** to rebuild the print. **Save project** keeps edits and the source together. Use **3MF** or **AMS project** for material boundaries. **Add to library** stores the original source.

Vector edits follow the artwork when resized. Retracing an image or model can change the outlines and requires resetting individual edits. Open edited projects with version 0.8.0 or newer.

![Changing just one eye highlight on Sprout](docs/precision.png)

## Split or flatten base

Choose **Split or flatten base** in the generator or a design tool with a closed model. Cut it in two or shave off the low side to create a flat base. Choose X, Y or Z and move the plane in millimetres. **Cut view** shows the seam. **Bed view** shows how the parts will sit.

The ZIP contains one or two geometry-only STLs, the measurements and print notes. Each STL is centered separately with the cut face down. Arrange the parts in your slicer. LayerAnvil checks for disconnected pieces, closed meshes and flat contact, but support and fit still need a test print. The source model stays intact.

![Two halves of Sprout with the cut highlighted](docs/cuts.png)

## Local recovery

After a successful edit or Orbit rebuild, the studio saves a recovery copy on this computer. Unapplied color edits have a separate draft after a short pause. Canceling the editor discards that session’s draft. Select **Recover recent work** on the home page to resume or discard the latest copy per tool. Two generations are kept so damage to the latest file can fall back to the previous one.

Recovery files contain project data, including imported artwork and meshes. Windows stores them under `%LOCALAPPDATA%\LayerAnvil\Recovery`. Other systems use `$XDG_STATE_HOME/LayerAnvil/Recovery` or `~/.local/state/LayerAnvil/Recovery`. Set `LAYERANVIL_RECOVERY_DIR` to choose another local folder. Upgrades continue to use the existing OpenForge recovery folder when present. The older `OPENFORGE_RECOVERY_DIR` and `OPENFORGE_NO_BROWSER` settings still work. Keep using **Save project** for permanent copies and separate versions.

## Start a project

| Tool | Try this |
| --- | --- |
| Keychains | Enter a name (1–14 uppercase Latin letters, digits or spaces). Choose a framed, capsule or contour tag, raised or recessed letters and a 3–7 mm hole. |
| Creature studio | Mix ear shapes, crowns and expressions. Choose a height from 35 to 135 mm. Select **Edit individual shapes** for independent control of every feature. Undo returns to the preset. |
| Image relief | Import a PNG, JPEG or WebP. The studio samples a grayscale height map up to 160 pixels on the long side. Dark areas rise by default. Pick continuous relief, stepped heights or a two-tone stamp. The back is flat. |
| Shape editor | Select a part on the model or in the list. Add, reorder, copy, resize, move or rotate shapes. Use text for an inscription. **Solid** adds material. **Cut** removes it from everything earlier in the list. |
| Remix a model | Import a closed STL (up to 8 MiB and 160,000 triangles). Units are mm. Models larger than 200 mm scale down on import. Link axes for proportional resizing. |
| Orbit puzzles | Generate a maze, draw a route, try to open the box and export the matching fit rings and solution. |

**Save project** preserves an editable .forge.json file (.orbit.json for puzzles). Use **Open project** on the gallery to resume. Save before leaving the editor. Art projects include sampled artwork, and imported shapes include their STL. Check the contents before sharing.

**Adaptive tree supports (0.8.9, build 08J)** are on by default in Creature studio. **Edit individual shapes** carries the choice and the Classic wall setting for horn tips into the Shape editor. Other Shape editor projects can opt in. Clear **Adaptive tree supports · 3MF** for plain geometry.

**Highlight overhangs** colors every downward face above the bed orange, including small details. The 3MF asks Bambu Studio to include small overhangs and allow support from the model. Tall or far-reaching features request thicker branches and closer interface lines. Long projections also request a 40° support threshold. These are object settings tuned against the X2D 0.4 mm Standard PLA profile. Review overrides if your own profile already uses stronger settings. Both the standalone 3MF and print kit use the same plan.

Keep the exported orientation and slice before printing. Inspect the actual trees under the nose, cheeks, ears and paws. Your slicer chooses the final contacts. Set supports manually for STL, cut parts and slicers that ignore object settings. [Settings and checks](docs/build_08j.md).

**Export model** saves STL, 3MF or a ZIP with both meshes, project, checks and print notes. The non-puzzle tools target one closed solid, up to 64 shape operations, 250,000 output triangles, 220 mm per axis and a 12 MB project. Each model is centered and placed on the bed. Preview colors distinguish faces. Choose materials in your slicer. Check overhangs and supports, especially under chins, arms and ears. Mesh checks cannot establish durability, bed adhesion or physical fit.

To rebuild a saved project from source run `python -m forge --project my-design.forge.json`. Use `--out` for a dedicated output folder.

## Orbit puzzle guide

**Orbit** is a cylindrical vault with two internal pins. Twist, lift and occasionally backtrack through the hidden maze. No glue or hardware required.

![Orbit's editable model and generated dimensions](docs/studio.png)

1. **Generate.** Pick a seed, level count, diameter (54, 66 or 84 mm), finish and clearance. Optionally engrave up to three letters or digits. Diameter changes the bore while preserving wall and track depth. The fit rings update too.
2. **Draw route.** Trace an opening path from S to E with the mouse, touch or arrow keys. Backtrack to erase. Finish completes the shortest legal continuation. Use current copies the displayed solution for editing. After building, Shuffle preserves the drawn route and regenerates the branches. Use random releases the route and enables difficulty selection again.
3. **Play.** Move one tick at a time. Looking down, right turns counterclockwise and left turns clockwise. Up lifts and down lowers. Try Hint from any dead end, Undo a move or show the track. X-ray follows a pin through the translucent cover.
4. **Guide.** Play the opening or assembly sequence or inspect a single position. Print card downloads a self-contained HTML map and motion tables. Steps count individual grid edges and final removal. Moves group consecutive edges and exclude removal.
5. **Keep a design.** Save project downloads a small .orbit.json file that you can reopen in the studio. Export print kit includes it with the printable parts, checks and spoilers. Export individual 3MF plates from the same menu.

The play controls follow the maze graph. The generated CAD undergoes separate geometry checks. Neither measures physical fit.

## Print the first box

[Download the complete print kit](https://github.com/yes2danny/LayerAnvil/releases/download/v0.2.0/Orbit-Classic-847291.zip) or use the [sample files](examples/Orbit). Start with [the print guide](docs/PRINT.md).

| Plate | Contents | X2D PLA estimate |
| --- | --- | --- |
| [01 · Fit](examples/Orbit/01-fit.3mf) | Two rings with the same pin and track profile | 19.7 g · 52 min |
| [02 · Orbit](examples/Orbit/02-orbit.3mf) | Hollow core and fluted lid | 85.2 g · 4 h |

Seed 847291, Classic, 0.35 mm radial clearance. Closed size Ø66 × 59.4 mm. The cavity has a 48 mm bore, 53.4 mm deep with a small chamfer at the floor. The solution has 15 straight moves plus removal. A move can cross multiple ticks.

The estimates come from slicing the same parts in a local Bambu Studio X2D project with a 0.4 mm nozzle, Generic PLA, 0.20 mm layers, 3 walls and 15% gyroid. Both plates sliced without warnings. The downloadable 3MF files contain geometry only. Choose your own machine and material in your slicer.

The alternate 54 mm Solar example uses Mini, seed 847291, OF initials and 0.35 mm clearance. It has a 36 mm bore and five moves. The same X2D slicing setup estimated 15.7 g / 44 minutes for its test rings and 56.4 g / 2 h 57 min for its box.

## Run from source

On Windows, extract the full repository, install Python 3.12 (including the Python launcher) or uv, and double-click **LayerAnvil.cmd**. The first start needs internet access to install dependencies. A local browser window opens. Close the terminal to stop the server.

For other platforms or manual installation, use Python 3.12 from the repository root.

```sh
python -m venv .venv
# Linux / macOS
source .venv/bin/activate
# Windows PowerShell instead uses .\.venv\Scripts\Activate.ps1
python -m pip install -r requirements.txt
python -m forge.studio
```

The studio serves only on loopback. It caches up to four Orbit builds and three other designs in memory during the session. Save before closing. Set LAYERANVIL_NO_BROWSER=1 to launch without opening a tab.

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

The core tests need only requirements.txt. To exercise a complete browser session, install Playwright in a separate test environment with the project dependencies and Chrome available. Run `python -m tools.browser_smoke`. To build the portable package, run `python tools/windows.py` in a clean Windows x64 Python 3.12 environment with requirements.txt and PyInstaller 6.22.3. Test the extracted build with `python -m tools.browser_smoke output/LayerAnvil-Windows-x64.zip` from the test environment.

### Faster 3MF compression (0.8.6, build 08G)

The native build uses standard ZIP DEFLATE for large model XML and print-kit STL files. Members of at least 256 KiB can share the existing CPU pool. Inside print kits, large 3MF files are stored directly because they are already compressed. Geometry, colors, settings and project files remain unchanged. Compressed file sizes can vary slightly. See [compression timings and sizes](docs/build_08g.md).

The default `LAYERANVIL_COMPRESSION=auto` uses the original Python compressor if the extension is missing or encoding fails. Set it to `python` before launch to force the previous behavior, or `rust` to require acceleration when testing eligible members. `LAYERANVIL_THREADS=1` retains native compression with one worker.

### Adaptive geometry processing (0.8.5, build 08F)

The native build picks a worker limit at startup using CPU availability and process affinity. It uses both CPUs on a two-thread machine and otherwise rounds half the available logical CPU count up, capped at 16. Small operations stay on the calling thread. Set `LAYERANVIL_THREADS=1` before launching to disable LayerAnvil parallel work, or use a positive integer to request a different limit within the CPU and 16-worker caps. This setting does not change other libraries' internal threading.

The Rust pool processes large batches of STL faces, mesh edges and 3MF rows. The generator can also start up to three local helper processes for independent color contours, subject to CPU and memory limits. They load in the background. The app stays serial for these contours until they are ready and reverts to local execution if the pool fails. Starting the studio alone does not create helpers. See [worker timings and thresholds](docs/build_08f.md).

### Optional Rust artwork and mesh processing

The native extension accelerates image masking, color segmentation, contour runs, ring smoothing and front-view rasterization. Manifold still performs polygon unions, offsets and simplification. Rust also handles binary STL geometry, mesh validation and 3MF mesh XML. ASCII STL input keeps the Trimesh parser. The 0.8.10 Windows download includes the Rust extension.

From the repository root, use the studio's Python environment with the regular requirements installed. Building the extension needs Rust 1.87+ with Cargo and a system linker (MSVC build tools on Windows). Close the local studio before replacing a loaded extension on Windows.

```sh
python -m tools.build_native
python -m unittest discover -s tests
python -m tools.benchmark_compression --rounds 10
python -m tools.benchmark_parallel --rounds 10
python -m tools.benchmark_trace --rounds 10
python -m tools.benchmark_stl --rounds 10
python -m tools.benchmark_3mf --rounds 10
```

Restart the studio after building. Without the extension the original Python paths remain available. Set `LAYERANVIL_TRACE=python` to disable native artwork processing, `LAYERANVIL_STL=python` before startup to disable native STL and validation, or `LAYERANVIL_3MF=python` for the original 3MF writer. Use `rust` instead of `python` to require that extension during tests. All benchmarks accept `--json results.json`. The parallel benchmark compares separate one-worker, two-worker and automatic processes, with output parity checks and warm pools. The artwork benchmark clears the trace and preview caches, fixes the mesh backends and compares masks, palette order, polygons and preview bytes after each trial.

For a portable native build use `python tools/windows.py --native` with the Rust documentation component installed for third-party notices. This writes `output/LayerAnvil-Windows-x64-Rust-0.8.10.zip`. Earlier ZIPs stay intact. Users of this package need neither Python nor Rust installed. See [artwork timings](docs/build_08e.md), [STL results](docs/build_08d.md) and [earlier 3MF results](docs/build_08c.md).

## Orbit mechanism and validation

- [Maze](forge/maze.py) uses randomized Kruskal spanning trees on ten angular columns. Breadth-first search finds the unique simple route. Rejection sampling selects for move count and backtracking. One cell spans 18° or 9 mm. A seam separates the two identical half-cylinder tracks.
- [CAD](forge/cad.py) revolves sloped channel profiles and subtracts them from the cup. Mirrored-position pins project from the sleeve wall. The lid flips for printing to grow the pins inward at 45°. The fit rings preserve the mating diameters.
- [Checks](forge/verify.py) intersect solid sweeps of both pins with the core along every allowed edge and the exit. Midpoint probes test omitted edges, the seam and closed rim positions. The [builder](forge/build.py) checks closed, positive-volume STL meshes after writing them.
- The model assumes rigid parts on a common axis. Checks do not rule out shortcuts from tilting, flex or manufacturing error. Friction, seam quality, wear and layer adhesion need print testing. Difficulty describes the generated path, not solve time.

For feedback, include your seed, clearance and slicer settings along with the first step that binds. Keep spoilers out of issue titles.

## Use and licensing

**Source-available for noncommercial use.** The software uses [PolyForm Noncommercial 1.0.0](LICENSES/PolyForm-Noncommercial-1.0.0.txt). Original designs, models, images and documentation use [CC BY-NC-SA 4.0](LICENSES/CC-BY-NC-SA-4.0.txt). See [LICENSE](LICENSE) for scope, attribution and commercial inquiries.
