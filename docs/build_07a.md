# OpenForge • 07a / v0.7.0

- **What changed** — Added an optional five-color X2D export in `forge/ams.py`, profile detection in `forge/catalog.py`, spool guidance in the web generator and tests in `tests/test_products.py`.
- **Why** — Four slots can force a distinct feature such as a white eye into the body color.
- **How** — Five unique colors select the separate local `ams-profile-5.json`. The plate and project assign the first four to the main nozzle and the fifth to the auxiliary nozzle. Smaller palettes use the existing profile.
- **Tuning knobs** — Use two 0.4 mm nozzles and five PLA presets on a 256 mm square plate. The backing counts toward the limit.
- **Known follow-ups** — Test small highlights and nozzle registration on a physical print. The user still maps actual spools in Studio.
