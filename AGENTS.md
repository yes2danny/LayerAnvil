# LayerAnvil

For MacBook or iPhone work, read [MACBOOK_HANDOFF.md](MACBOOK_HANDOFF.md) first. It explains the current host dependency, the iPhone 17 Pro Max Simulator launcher and the device test plan.

Keep the existing project and print formats compatible. When changing the engine, compare printed geometry with the desktop baseline. Preserve the small-overhang policy. Keep local libraries, profiles and signing material private.

For each build, match the version and build ID in the studio footers, Rust package and Windows packaging. Write a short `docs/build_<id>.md` entry covering what changed, why, how, tuning knobs and known follow-ups. See [08K](docs/build_08k.md).
