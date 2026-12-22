# LayerAnvil 0.8.14 · Build 08O

- **What changed** — All five studio pages use a dimensional copper anvil. Browser tabs have a compact vector mark, the iPhone Home Screen has its own icon, and the Windows executable includes ten icon sizes.
- **Why** — The flat original lost the depth of the horn, top plate and foot. Small icons need a clear silhouette even when the metal texture disappears.
- **How** — The original left-facing horn and raised layer remain. The new mark adds bevels, warm highlights and a teal seam. The studio serves a lightweight transparent PNG, a separate SVG and a dark touch icon locally. Printing and printer connections are unchanged.
- **Tuning knobs** — The desktop mark is 42 CSS pixels. Smaller screens use 24 to 34 pixels. The 192 px header image, 180 px touch icon and Windows ICO are already included. To regenerate them after artwork changes, run `node branding/render-icons.cjs` with Playwright and Chrome available.
- **Known follow-ups** — Check the Home Screen icon on a physical iPhone. Existing shortcuts may still show their cached artwork.

Use **Start LayerAnvil Discover.cmd** from the extracted Windows folder to open Discover with the optional companion. See [the Discover guide](build_08n.md) for details.
