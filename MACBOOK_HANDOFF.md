# LayerAnvil 08P on Mac and iPhone

The Rust desktop branch is [codex/rust-studio](https://github.com/yes2danny/LayerAnvil/tree/codex/rust-studio). The previous Safari version and host setup are preserved at [08O](https://github.com/yes2danny/LayerAnvil/tree/bba5d599afbfe65fbbf64c0716bb3f6842ffb106) with its [Simulator instructions](https://github.com/yes2danny/LayerAnvil/blob/bba5d599afbfe65fbbf64c0716bb3f6842ffb106/MACBOOK_HANDOFF.md). Use a separate checkout for each. Keep device details, libraries, profiles and signing keys local.

## Mac desktop

Install the Xcode command line tools, CMake, Git and stable Rust. In the Rust checkout, run `cargo test --release --locked` and `cargo run --release --locked -- --project examples/Sprout.forge.json`. Record the compiler versions and hardware when reporting results. Exact golden STL bytes are pinned to Windows x64. Also run the ignored test on a Mac with `cargo test --release --locked printed_geometry_08o -- --ignored` and investigate differences in geometry, winding, dimensions, layer assignments and file formats before changing any reference data.

## iPhone

08P is a native desktop application. The old local HTTP server and Safari UI are on 08O. Windows testing covers neither a signed iOS app nor Safari on a physical device.

For an offline iPhone app, start by validating the Manifold 4.0.0 C++ dependency on arm64 iOS and Simulator. Keep the Rust project types, support policy and export validation. Adapt window creation, touch input, platform file dialogs and document storage for iOS. Keep Docker management on the host. The desktop layout currently assumes a large window. Verify portrait and landscape editing, pinch, rotation, region picking, file imports and Share Sheet export on the iPhone 17 Pro Max simulator and a physical device. Confirm the same saved projects and check the output in a slicer before claiming parity.

Keep the [small overhang policy](docs/build_08j.md). The printer and the optional local companion remain independent of the desktop app. Never store credentials in fixtures or screenshots.
