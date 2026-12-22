# LayerAnvil • 08K / v0.8.10

- **What changed** — Updated the shared WebGL viewer, touch layout, Orbit hints, studio launcher, release labels and Windows packaging. Added `tools/iphone_simulator.py`, `tools/iphone_smoke.py` and the [MacBook handoff](../MACBOOK_HANDOFF.md).
- **Why** — A second finger restarted the drag, and the landscape preview pushed the controls off screen.
- **How** — Track each pointer, rotate with one, zoom with two, suppress shape selection after a pinch and combine drag updates into one draw per frame. Pin the preview beside the controls on wide, short touch screens. The Mac launcher reuses the loopback studio and opens it in Simulator Safari.
- **Tuning knobs** — Use the iPhone 17 Pro Max preset, 44 px camera targets and a 740 px minimum width with 500 px maximum height for the split view. The zoom limits remain 0.45× to 3×. Camera changes leave print geometry untouched.
- **Known follow-ups** — WebKit and Chrome browser tests passed in both orientations on Windows. Run the launcher on macOS, then verify real gestures and performance on the phone. Native offline export and device signing remain open.
