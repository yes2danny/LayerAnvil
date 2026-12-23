# 0.8.15 • build 08P • Native desktop preview

**What changed.** The desktop studio, including its UI, now runs in one Rust executable. `studio/src/ui` handles the gallery, generator, editor, drawing, preview, precision colors and Orbit controls. Geometry, slicing preparation, local recovery, Discover, profile handling and exports live in `studio/src`. The previous [08O checkout](https://github.com/yes2danny/LayerAnvil/tree/bba5d599afbfe65fbbf64c0716bb3f6842ffb106) retains the old web app and test harness.

**Why.** Remove the Python runtime and browser UI from the desktop app while preserving printable detail, saved designs and local files. Keep the proven Manifold 4.0.0 native C++ dependency. Rust owns the application and calls it through pinned bindings. Bambu Studio still generates support paths and G-code.

**How.** The app checks the actual exported STL for closed edges, consistent winding, positive volume and agreement with CAD. It reuses those checked bytes and triangle order for export and support highlighting. The release tests include 24 synthetic designs and operations from 08O, stored as compressed JSON with STL hashes, measurements and region identifiers in [the reference fixture](../studio/tests/08o.json.gz). The cases come from 08O's `tools.quality_check` suite. No real profiles are in the fixture.

## Verification on Windows x64

- 46 Rust tests passed, including the 300-seed maze check, interactive editing, recovery, archive checks, all eight products and support rules. All 100 reference STLs were closed positive volumes and byte-identical to their 08O counterparts, including color parts, cuts and Orbit.
- The extracted executable passed comparisons across 85 archives including nested 3MFs, the four- and five-filament AMS cases and fine walls. All 194 XML files matched after normalizing XML and numeric transform formatting. All 49 JSON files matched as parsed values. The horned creature's four uncompressed 3MF entries matched byte for byte. Private AMS files stayed on the test PC.
- Bambu Studio sliced the horn and three leaf-eared creatures (35, 65, 135 mm) with both X2D Standard presets (0.16 mm Generic PLA and 0.20 mm Bambu PLA Basic), with support and interface extrusions and zero reported warnings. For the horn, both versions gave 5,920 support and 102 interface moves at 0.16 mm (22.73 g), and 5,107 and 126 at 0.20 mm (22.14 g). Repeated slices of the same 08O file varied in total motion commands, so these checks do not establish identical G-code.
- The native app rendered the gallery, editor, relief, artwork, keychain, Orbit and Discover on Windows. Precision edits now apply immediately with undo and redo. Orbit rebuilds on setting changes. No job was sent to the printer.

## Benchmark

Median milliseconds to build and export an in-memory 3MF, or the complete Orbit kit. Each cell covers ten timed runs in two blocks of five with the order reversed for the second block. Both releases run on the same Ryzen 7 7700X. The old baseline is 08O with its Rust acceleration enabled and Python 3.12. The new build is optimized Rust. Each block starts with one untimed run. File reads, application startup, UI drawing, network, disk writes and slicer time are excluded. Both versions rebuild the model each time.

| Project | Fresh 08O | Fresh 08P | Trace reuse 08O | Trace reuse 08P |
| --- | ---: | ---: | ---: | ---: |
| Keychain | 10.84 | 9.11 | 10.02 | 9.42 |
| Horned creature | 107.49 | 103.04 | 104.43 | 99.37 |
| Image relief | 103.91 | 76.62 | 104.14 | 85.52 |
| Color badge | 110.12 | 50.84 | 51.41 | 27.71 |
| Fine detail | 14.00 | 7.05 | 15.66 | 7.43 |
| Standee | 47.02 | 45.91 | 24.51 | 26.92 |
| Artwork figure | 267.80 | 208.52 | 311.03 | 200.89 |
| Sprout keychain | 103.08 | 97.64 | 20.75 | 25.37 |
| Orbit kit | 495.87 | 218.57 | 516.39 | 223.43 |

The fresh run clears the old `tracing.trace` cache and disables Rust trace caching. The reuse run keeps traced contours available. Both runs clear old `workshop.generate`, `supports.survey` and `studio.compile_project` results. Some models use no tracing, so differences across those columns reflect timing variability. Repeat standee and Sprout builds took 2.41 and 4.62 ms longer respectively. Small differences can vary with background load. Raw geometry checks are independent of timing.

To repeat a case, decompress the fixture, save the chosen entry's `project` value as JSON, then run `cargo run --release --locked -- --project case.json --format plate --benchmark 10`. Use `--format kit` for Orbit. On 08O, time `forge.workshop.produce(project, "/plate")` or `forge.studio.render_request(project, "/kit")` after the same cache resets. These are export times, with no estimate of physical print speed.

**Tuning.** The private pool defaults to half the available logical processors on larger CPUs and caps at 16. `LAYERANVIL_THREADS` overrides that pool. `LAYERANVIL_TRACE_CACHE=0` disables the eight-entry trace cache. Reinforcement thresholds remain 60 mm high or 6 mm beyond the footprint. Small overhangs remain included.

**Follow-ups.** Check a physical print, fresh photo imports on different platforms, the two slower repeat cases and live companion setup. The native desktop build has no Safari host or signed iPhone build. See [Mac handoff](../MACBOOK_HANDOFF.md).
