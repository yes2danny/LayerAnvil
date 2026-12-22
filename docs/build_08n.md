# LayerAnvil 0.8.13 · Build 08N

- **What changed** — Refreshed Discover with an original 3D render, a more readable printer summary and clearer setup status. Drop a 3MF into the inspector on desktop or choose a file on any screen. Jump straight to project defaults in long reports.
- **Why** — The editor layout could squeeze Discover into a narrow column on a phone in landscape. The Studio link could also disappear on small screens.
- **How** — Discover now owns its styles. The header uses a static Blender render served by the local studio. Both file controls share the same local review path. Warnings use text, symbols and color. Keyboard and screen reader users get focus and status feedback.
- **Tuning knobs** — The columns stack at 760 CSS pixels. Narrow layouts use a full-width link button below 571 pixels. The inspector still accepts one project up to 64 MiB. Large files use temporary storage.
- **Known follow-ups** — Check on a physical iPhone. This build uses the existing [08M companion](build_08m.md) and makes no changes to printer connectivity, slicing or exports.

Open **Start LayerAnvil Discover.cmd** in the extracted Windows folder. Use **Back to studio** to return to the other tools. Press Ctrl+C in the console to stop the session. If you closed the console, **Stop Bambuddy.cmd** stops the companion.
