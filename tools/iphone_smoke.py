"""Phone-sized browser regression checks. Does not run iOS or measure iPhone speed."""

import argparse
import json
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

from tools.browser_smoke import studio
from tools.iphone_simulator import MODEL


def check_gestures(page):
    # Model two independent touches in the real viewer. Playwright tap tests
    # actual pointer capture separately. Synthetic IDs cannot be captured.
    result = page.evaluate("""async () => {
      const {Viewer} = await import('/viewer.js');
      const canvas = document.createElement('canvas');
      canvas.setPointerCapture = () => {};
      const v = new Viewer(canvas, []);
      let frames = 0, selected = 0;
      v.model = {report: {kind: 'builder'}};
      v.draw = () => frames++;
      v.onSelect = () => selected++;
      const event = (name, pointerId, clientX, clientY=90) =>
        canvas.dispatchEvent(new PointerEvent('pointer' + name,
          {pointerId, pointerType: 'touch', clientX, clientY}));
      const az = v.az;
      event('down',1,50);
      event('down',2,100);
      event('move',2,125);
      event('move',2,150);
      const pinched = v.zoom === 2 && v.az === az;
      event('up',2,150);
      event('move',1,70);
      event('up',1,70);
      const rotated = v.az !== az;
      event('down',3,50);
      event('cancel',3,50);
      const last = v.az;
      event('move',3,100);
      await new Promise(requestAnimationFrame);
      return {pinched, rotated, cancelled:v.az===last, selected, frames};
    }""")
    assert result == {
        "pinched": True,
        "rotated": True,
        "cancelled": True,
        "selected": 0,
        "frames": 1,
    }, result


def inspect_layout(page, landscape):
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert page.evaluate("""() => {
      const c = document.querySelector('canvas');
      return c.width > 0 && c.height > 0 && !!c.getContext('webgl') &&
        c.getBoundingClientRect().bottom <= innerHeight;
    }""")
    if landscape:
        assert page.evaluate("""() => {
          const view = document.querySelector('#viewport').getBoundingClientRect();
          const panel = document.querySelector('aside').getBoundingClientRect();
          return panel.left >= view.right && panel.top < innerHeight;
        }""")


def exercise(page, url, landscape):
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_default_timeout(20000)
    page.goto(url + "/make#creature")
    page.wait_for_selector("#export:enabled")
    inspect_layout(page, landscape)
    assert page.is_hidden("#status")
    assert page.is_checked("#field-treeSupports")
    check_gestures(page)
    page.tap("#undersides")
    assert page.is_visible("#mapKey")
    page.tap("#undersides")
    page.tap("#in")
    page.tap("#reset")
    with page.expect_download() as saved:
        page.tap("#save")
    project = json.loads(saved.value.path().read_bytes())
    assert project["kind"] == "creature"
    page.tap("#export")
    with page.expect_download() as exported:
        page.tap('[data-format="bundle"]')
    with ZipFile(exported.value.path()) as kit:
        assert kit.testzip() is None
        assert project == json.loads(kit.read("design.forge.json"))
        stl = kit.read("creature.stl")
        with ZipFile(BytesIO(kit.read("creature.3mf"))) as plate:
            assert b'support_remove_small_overhang" value="0"' in plate.read(
                "Metadata/model_settings.config"
            )
            model = plate.read("3D/3dmodel.model")
    page.tap("#close")
    page.tap("#expand")
    page.wait_for_selector("#field-adaptiveSupports:checked")
    page.wait_for_selector("#export:enabled")
    page.tap("#front")
    page.tap("canvas")
    assert page.input_value("#list") != "0"
    page.goto(url + "/generate")
    page.wait_for_selector("#bundle:enabled")
    inspect_layout(page, landscape)
    page.goto(url + "/orbit")
    page.wait_for_selector("#export:enabled")
    inspect_layout(page, landscape)
    assert not errors, errors
    return stl, model


def main():
    from playwright.sync_api import sync_playwright

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("portable", nargs="?", type=Path)
    parser.add_argument(
        "--engine", choices=["webkit", "chrome", "both"], default="webkit"
    )
    args = parser.parse_args()
    reference = None
    with studio(args.portable) as url, sync_playwright() as pw:
        for engine in ["webkit", "chrome"] if args.engine == "both" else [args.engine]:
            browser = (
                pw.webkit.launch()
                if engine == "webkit"
                else pw.chromium.launch(
                    channel="chrome", args=["--enable-unsafe-swiftshader"]
                )
            )
            try:
                for suffix in ("", " landscape"):
                    device = pw.devices[MODEL + suffix]
                    page = browser.new_page(**device)
                    actual = exercise(page, url, bool(suffix))
                    if reference is None:
                        reference = actual
                    assert reference == actual, "Export geometry differs"
                    print(
                        f"Passed {engine} / {MODEL}{suffix} / {device['viewport']}",
                        flush=True,
                    )
                    page.close()
            finally:
                browser.close()


if __name__ == "__main__":
    main()
