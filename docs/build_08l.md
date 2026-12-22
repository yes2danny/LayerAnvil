# LayerAnvil • 08L / v0.8.11 preview

- **What changed** — Added Discover to the home screen, link checks and local 3MF inspection in `forge/discover.py`, three studio endpoints, companion checks, browser tests and the portable `--discover` flag.
- **Why** — Keep the profile chosen on MakerWorld when reviewing a model for an X2D. Leave existing printer connections and saved projects alone.
- **How** — Send only numeric IDs in a browser fragment to the [separate Bambuddy fork](https://github.com/yes2danny/bambuddy/blob/codex/layeranvil-handoff/LAYERANVIL.md). The fork waits for Resolve and blocks ambiguous matches. The local inspector reads selected fields from project_settings.config and per-object support changes from model_settings.config. It never extracts models or runs machine instructions.
- **Tuning knobs** — Companion on 127.0.0.1 port 18483, 1 second health check, 64 MiB project and 1 MiB settings limits. Check for the stock X2D 0.4 mm and 0.16 / 0.20 mm Standard presets under Windows Program Files.
- **Known follow-ups** — Check an authenticated download with the owner. Inspect part overrides, tool mapping and slicing before considering printer controls. Hardware, cloud import and iPhone access to the PC remain untested.
