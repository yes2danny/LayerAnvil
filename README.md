# <img src="studio/assets/anvil.png" alt="" width="44" valign="middle"> LayerAnvil

**Native desktop preview · 0.8.15 · build 08P**

Turn drawings, logos, shapes and STL models into printable objects. LayerAnvil's desktop UI, project logic, geometry operations, support planning, local library and export code are written in Rust. It uses egui for the interface and the existing Manifold 4.0.0 C++ geometry library through Rust bindings. The Windows app runs without Python, a web server, JavaScript or a browser engine.

[Print comparisons and benchmarks](docs/build_08p.md) · [Previous desktop and Safari version](https://github.com/yes2danny/LayerAnvil/tree/bba5d599afbfe65fbbf64c0716bb3f6842ffb106) · [Mac and iPhone status](MACBOOK_HANDOFF.md)

![Native LayerAnvil project gallery](docs/native-gallery.png)

## Start on Windows

Extract the entire portable ZIP and open **LayerAnvil.exe**. The preview is unsigned. Keep the previous release in its own directory. To use an existing library, set `LAYERANVIL_LIBRARY` to that folder, or copy your `library` directory beside the executable. The default source launcher uses the repository's ignored `library` folder. Artwork, STL data and printer profiles stay local. Check projects before sharing them, especially AMS files with embedded profile settings.

**Try a design.** Enter **65 mm Sprout keychain with a 5 mm hole** or choose a tool. Drag to orbit, scroll to zoom, Shift-drag to pan and double-click to fit. Open a saved `.forge.json` or `.orbit.json` design, or drop an image or STL onto the studio. Use **Save project** for an editable copy. **Print kit** includes the checked geometry, instructions, project and measurements.

## Make and check a print

- **Generator** builds a keychain, badge, necklace, magnet, stamp, clay cutter, standee or figure. The collection ZIP lists any skipped designs in `collection.json`. Use the final dimensions in the preview to account for loops and borders. The prompt parser uses local source names, catalog numbers, sizes, color counts and quoted labels.
- **Artwork** accepts PNG, JPEG and WebP. Draw directly or import an image. The color generator samples the longest side at 256 pixels with hard edges. Relief uses a separate 160-pixel grid and smooth filtering. Check narrow strokes at the intended nozzle width.
- **Precision color** lets you pick, zoom and recolor individual regions and review thin details. Changes apply live. Use undo and redo to compare versions. Use a layered 3MF or aligned color STLs for multiple filaments. A single STL contains the fused envelope. Leave the optional hidden undercoat in place. Four- and five-filament AMS exports use compatible local `ams-profile.json` and `ams-profile-5.json` files.
- **Shape editor** imports closed binary or ASCII STL files up to 8 MiB and 160,000 faces. Combine primitives and subtract holes, or convert a creature to editable shapes. **Split or flatten base** checks each exported cut face for bed contact and the part for a closed volume. Arrange the pieces separately.
- **Creature studio** requests automatic tree supports in Bambu 3MF object settings. Small overhangs stay eligible. Overhang highlighting shows candidate faces. The slicer chooses actual contact paths. Check the nose, paws, cheeks, ears and fine tips in sliced preview. STL has no support settings.
- **Orbit** generates a cylindrical maze with two internal pins. Draw a route, play through it or follow the guide. Seed, difficulty, clearance, diameter, engraving and finish update the preview. Start with the fit rings in the [sample kit](examples/Orbit) and follow the [print guide](docs/PRINT.md).

![A native creature preview with support recommendations](docs/native-sprout.png)

## Library, recovery and Discover

Use **My library** to find saved sources. Use **Recovery** to reopen the latest valid draft per tool. Two checksummed generations protect against interrupted saves. Windows uses `%LOCALAPPDATA%\LayerAnvil\Recovery` or the previous OpenForge directory when applicable. Set `LAYERANVIL_RECOVERY_DIR` for a separate history.

**Discover** opens MakerWorld in the system browser, preserves model and profile IDs and inspects downloaded 3MF settings locally. Check nozzle, filament, plate and per-part support overrides in your slicer. The optional [Bambuddy companion](https://github.com/yes2danny/bambuddy/blob/codex/layeranvil-handoff/LAYERANVIL.md) is an independent installation. Use the packaged Discover launcher or `--discover --companion` to request its preconfigured local container. Studio does not provision Docker or send a job to the printer.

## Build and test

Use stable Rust, Git, CMake and a C++ toolchain. On Windows install Visual Studio Build Tools with Desktop development with C++. The initial build downloads dependencies including the pinned Manifold source. On a configured Windows checkout double-click `LayerAnvil.cmd`, or run these commands at the repository root.

```sh
cargo build --release --locked
cargo test --release --locked
cargo run --release --locked -- --project examples/Sprout.forge.json
cargo run --release --locked -- --project examples/Nova.forge.json --format plate --out Nova.3mf
cargo run --release --locked -- --project examples/Orbit/design.orbit.json --format kit --benchmark 10
```

Run `tools/package.ps1` in PowerShell to build, test and package a Windows ZIP and SHA-256 checksum. The CLI also accepts `report`, `stl`, `bundle`, `collection`, `ams`, `fit`, `box` and `card`. The exact-byte regression suite targets Windows x64. Source and package checks cannot predict physical clearance, durability or surface quality on every machine.

## Use and licensing

Source-available for noncommercial use. The software uses [PolyForm Noncommercial 1.0.0](LICENSES/PolyForm-Noncommercial-1.0.0.txt). Original designs, models, images and documentation use [CC BY-NC-SA 4.0](LICENSES/CC-BY-NC-SA-4.0.txt). See [LICENSE](LICENSE) for scope and attribution.
