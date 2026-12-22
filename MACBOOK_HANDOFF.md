# LayerAnvil on iPhone • MacBook handoff

**Start here with an iPhone 17 Pro Max.** The first goal is to run the existing studio in Simulator Safari and exercise it with touch. The longer-term goal is standalone, offline editing and print export on the phone, with the same detail as desktop. Keep the Windows app working throughout.

## What is ready

- The 0.8.10 / 08K web interface supports drag, pinch, tap-to-select, touch-sized camera controls and side-by-side landscape editing. It was exercised on Windows using the Playwright iPhone 17 Pro Max preset in WebKit and Chrome.
- The desktop engine still runs on Python 3.12 with NumPy, Trimesh, Manifold and an optional Rust extension. The Xcode launcher below runs the engine **on the Mac**. There is no native iPhone target or IPA in this release. Real iOS compatibility, performance, signing and offline execution remain open.
- Read [08J](docs/build_08j.md) for the adaptive support contract and [08K](docs/build_08k.md) for the touch changes. Earlier benchmarks and parity checks are in [08C](docs/build_08c.md), [08D](docs/build_08d.md), [08E](docs/build_08e.md), [08F](docs/build_08f.md) and [08G](docs/build_08g.md).

## First run on the Mac

Use a clean checkout of [yes2danny/LayerAnvil](https://github.com/yes2danny/LayerAnvil) on `main`. The tag `v0.8.10` is the reproducible desktop baseline. If a checkout has local edits, preserve them. Use a separate worktree or branch for iPhone work.

```sh
git clone https://github.com/yes2danny/LayerAnvil.git
cd LayerAnvil
git switch -c codex/iphone-studio
git rev-parse HEAD
xcodebuild -version
xcrun simctl list devices available
python3.12 -m venv .venv
source .venv/bin/activate
python -m pip install -r requirements.txt
python -m unittest discover -s tests
python -m tools.iphone_simulator
```

Use the full Xcode installation with an installed iOS runtime and an iPhone 17 Pro Max simulator. The launcher boots an existing matching device and opens the creature editor. It prefers the most recent available runtime. Pass `--udid DEVICE_ID` to select a particular installed simulator. Keep the terminal open. If needed, type the printed loopback URL into Simulator Safari and choose Creature studio. Stop the server with Ctrl+C.

The server binds to 127.0.0.1 on a temporary port and checks request origins. A physical iPhone's loopback address points to the phone. Keep the desktop listener local. Running the studio on the phone itself requires a device build. Preserve local drafts and keep private artwork, printer profiles, credentials, signing files and device identifiers out of the public repository.

## Repeatable checks

Run these from the activated environment. Get a passing Python baseline before adding Rust. The Rust build needs Cargo, Rust 1.87 or later and a working macOS linker.

```sh
python -m pip install playwright
python -m playwright install webkit
python -m tools.iphone_smoke
python -m tools.build_native
python -m unittest discover -s tests
python -m tools.iphone_smoke
python -m tools.benchmark_3mf --rounds 5
python -m tools.iphone_simulator
```

The browser test needs a Playwright release with the iPhone 17 Pro Max preset. It compares STL and 3MF geometry across orientations. Use `--engine both` if Chrome is installed. The test uses a disposable recovery directory. Playwright uses a browser preset, and gesture checks include synthetic pointer events. Repeat with real touches on hardware.

## First engineering milestones

1. **Measure the current interface.** In Simulator Safari, test portrait and landscape with browser chrome visible, keyboard open and large text. Verify pinch, rotation, shape selection, undo, color editing, support highlighting and reopening a saved project. Record any hidden controls, WebGL context loss, download failures or incorrect taps. Fix shared UI defects under `forge/web/`.
2. **Prove one offline workflow.** A useful first device target is to open a local STL, inspect it in 3D, validate it and export a 3MF to Files with the Mac disconnected. Reuse the pure geometry code under `native/src/`. Separate Python bindings in `lib.rs` from portable functions before building an iOS library. Keep the PyO3 extension and Python reference implementations tested. The current Python extension cannot simply be loaded into Safari.
3. **Close the feature gaps.** Port the remaining geometry operations, image tracing, material bands, support analysis and project recovery in small steps. The browser calls `forge/studio.py`. Trace the routes into `workshop.py`, `products.py`, `tracing.py`, `shapes.py`, `stl.py`, `supports.py` and `plate.py`. Preserve existing project formats. Make unsupported operations explicit during the port.
4. **Profile a real device.** Run a signed release build on the paired phone. Measure cold launch, preview latency, main-thread stalls, peak memory, energy, sustained frame rate and export time after repeated edits. Compare one worker with adaptive scheduling. Desktop multiprocessing and worker limits need device measurements. Optimize preview redraws and working memory before changing algorithms. Keep final geometry, small overhangs and color boundaries intact. See Apple's [device testing guidance](https://developer.apple.com/documentation/xcode/running-your-app-on-simulated-or-physical-devices) and [performance guide](https://developer.apple.com/documentation/xcode/improving-your-app-s-performance).

## Print-quality acceptance

- Use the stock 72 mm creature and the editable [55 mm long-nose sample](https://github.com/yes2danny/LayerAnvil/releases/download/v0.8.10/LayerAnvil-Long-Nose-55mm-08j.forge.json). The sample projects about 12 mm beyond its base. Open the JSON from the studio home screen. A project with plain-geometry export selected must keep that choice.
- Compare model dimensions, triangle counts, winding, closed volume, 3MF model XML, support metadata and material regions with desktop. Compare unpacked content when ZIP timestamps or compression differ.
- Never trim a nose, skip small overhangs or reduce export detail to save filament or processing time. Check the underside of the nose, cheeks, paws and ears. The orange map shows candidate faces. Bambu Studio places the actual trees. The desktop slicing regression tools in `tools/check_creature.py` and `tools/support_sample.py` use the Windows CLI. They never start a printer.
- Record the commit, device class, OS, test inputs, timings, before/after geometry checks and remaining blockers in the next build log. Separate browser emulation, Simulator, physical-device measurements and physical print observations. A clean slice alone cannot establish support removal quality.
