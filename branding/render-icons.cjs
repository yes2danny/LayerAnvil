// Optional asset export. Run with Node, Playwright and Chrome when the logo changes.
// The studio and Windows packager use the checked-in assets directly.
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright");

const web = path.join(__dirname, "..", "forge", "web");
const read = (file, type) =>
  "data:image/" + type + ";base64," + fs.readFileSync(file).toString("base64");
const copper = read(path.join(__dirname, "LayerAnvil.png"), "png");
const small = read(path.join(web, "anvil.svg"), "svg+xml");

async function exportIcons() {
  const browser = await chromium.launch({ channel: "chrome" });
  try {
    const page = await browser.newPage({ deviceScaleFactor: 1 });
    async function icon(size, touch = false) {
      const mark = size <= 32 ? small : copper;
      const width = touch ? 152 : size;
      await page.setViewportSize({ width: size, height: size });
      await page.setContent(
        '<body style="margin:0;display:grid;place-items:center;height:100vh;background:' +
          (touch ? "#10272e" : "transparent") +
          '"><img alt="" width="' +
          width +
          '" height="' +
          width +
          '" src="' +
          mark +
          '"></body>',
      );
      await page.locator("img").evaluate((img) => img.decode());
      return page.screenshot({ omitBackground: !touch });
    }
    fs.writeFileSync(path.join(web, "anvil.png"), await icon(192));
    fs.writeFileSync(
      path.join(web, "apple-touch-icon.png"),
      await icon(180, true),
    );

    // An ICO directory followed by independently selectable PNG frames.
    const sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    const header = Buffer.alloc(6 + 16 * sizes.length);
    header.writeUInt16LE(1, 2);
    header.writeUInt16LE(sizes.length, 4);
    let offset = header.length;
    const frames = [];
    for (const [index, size] of sizes.entries()) {
      const png = await icon(size);
      const entry = 6 + 16 * index;
      header[entry] = header[entry + 1] = size === 256 ? 0 : size;
      header.writeUInt16LE(1, entry + 4);
      header.writeUInt16LE(32, entry + 6);
      header.writeUInt32LE(png.length, entry + 8);
      header.writeUInt32LE(offset, entry + 12);
      frames.push(png);
      offset += png.length;
    }
    fs.writeFileSync(
      path.join(__dirname, "LayerAnvil.ico"),
      Buffer.concat([header, ...frames]),
    );
  } finally {
    await browser.close();
  }
}
exportIcons().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
