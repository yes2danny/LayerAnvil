"""Exercise Discover and the optional fork. Never import, slice or print a job."""

import argparse
import json
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

from tools.browser_smoke import studio


def sample():
    stream = BytesIO()
    with ZipFile(stream, "w") as project:
        project.writestr("3D/3dmodel.model", "<model/>")
        project.writestr(
            "Metadata/project_settings.config",
            json.dumps(
                {
                    "printer_settings_id": "Bambu Lab X2D 0.4 nozzle",
                    "wall_loops": 5,
                    "nozzle_diameter": ["0.4", "0.6"],
                    "bridge_no_support": False,
                    "support_remove_small_overhang": "0",
                    "filament_type": ["PLA", "Support PLA"],
                }
            ),
        )
        project.writestr(
            "Metadata/model_settings.config",
            '<config><object id="14"><metadata key="enable_support" value="1"/>'
            '<part id="3"><metadata key="support_critical_regions_only" value="1"/>'
            "</part></object></config>",
        )
    return {
        "name": "sample.3mf",
        "mimeType": "application/octet-stream",
        "buffer": stream.getvalue(),
    }


def check(page, url, bridge):
    page.set_default_timeout(12000)
    page.goto(url)
    page.click("#discover")
    page.wait_for_selector("#refresh:enabled")
    assert page.locator("#buddyStatus").evaluate(
        "e => getComputedStyle(e).position === 'static'"
    )
    page.fill("#link", "https://other.invalid/models/12")
    page.click("#linkForm button")
    page.wait_for_selector("#linkError:not(:empty)")
    assert page.is_hidden("#choice")
    page.fill(
        "#link",
        "https://makerworld.com/en/models/1400373-example?from=test#profileId-1452154",
    )
    page.click("#linkForm button")
    page.wait_for_selector("#choice")
    assert (
        page.get_attribute("#source", "href")
        == "https://makerworld.com/en/models/1400373#profileId-1452154"
    )
    page.set_input_files("#project", sample())
    page.wait_for_selector("#report")
    assert "Support PLA" in page.inner_text("#values")
    assert page.locator("#values dd").last.inner_text() == "No"
    assert "diameters differ" in page.inner_text("#reviewNote")
    assert "Object 14" in page.inner_text("#overrides")
    assert "Part 3" in page.inner_text("#overrides")
    assert page.locator("#overrides dt.warning").inner_text() == "Critical regions only"
    assert page.is_visible("#supportNote")
    assert "object or part" in page.inner_text("#supportNote")
    assert not page.locator("#values dt.warning").count()
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    if bridge:
        assert (
            page.get_attribute("#send", "href")
            == "http://127.0.0.1:18483/model-sources?tab=makerworld#layeranvil=1400373.1452154"
        )
        # No external browser traffic or requests to the print and import actions.
        with page.expect_popup() as new:
            page.click("#send")
        buddy = new.value
        try:
            buddy.get_by_text("LayerAnvil / X2D review", exact=True).wait_for(
                timeout=22000
            )
            assert (
                buddy.locator("input[readonly]").first.input_value()
                == "https://makerworld.com/models/1400373#profileId-1452154"
            )
        finally:
            buddy.close()
    else:
        if "offline" in page.inner_text("#buddyStatus"):
            assert page.is_hidden("#send")
            assert page.get_attribute("#send", "href") is None
    page.set_input_files("#project", {**sample(), "buffer": b"broken"})
    page.wait_for_selector("#fileError:not(:empty)")
    assert page.is_hidden("#report")
    page.fill("#link", "makerworld.com/models/123")
    assert page.is_hidden("#choice")
    page.click("#linkForm button")
    page.wait_for_selector("#choice")
    assert "no profile number" in page.inner_text("#explain")


def main():
    from playwright.sync_api import sync_playwright

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("portable", type=Path, nargs="?")
    parser.add_argument(
        "--bridge",
        action="store_true",
        help="Also check the running local Bambuddy fork",
    )
    args = parser.parse_args()
    with studio(args.portable) as url, sync_playwright() as pw:
        for engine in ("webkit", "chrome"):
            browser = (
                pw.webkit.launch()
                if engine == "webkit"
                else pw.chromium.launch(channel="chrome")
            )
            for width, height in ((1280, 850), (440, 763), (838, 390)):
                context = browser.new_context(
                    viewport={"width": width, "height": height}, service_workers="block"
                )
                requests = []

                def local(route, requests=requests):
                    target = route.request.url
                    if target.startswith(url + "/"):
                        return route.continue_()
                    if target.startswith("http://127.0.0.1:18483/"):
                        if (
                            "/makerworld/resolve" in target
                            or "/makerworld/import" in target
                            or "/print/" in target
                        ):
                            requests.append(target)
                            return route.abort()
                        return route.continue_()
                    return route.abort()

                context.route("**/*", local)
                check(context.new_page(), url, args.bridge)
                assert not requests, requests
                print(f"{engine} {width} x {height} passed")
                context.close()
            browser.close()


if __name__ == "__main__":
    main()
