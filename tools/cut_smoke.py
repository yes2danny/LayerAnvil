"""Exercise the cut dialog against either a source or portable server."""

import json
from zipfile import ZipFile


def exercise(page, url):
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))

    def ready():
        page.wait_for_selector("#cutDownload:enabled", timeout=15000)
        assert not page.is_visible("#cutIssue")
        assert page.is_visible("#cutDialog canvas")

    def download():
        with page.expect_download() as event:
            page.click("#cutDownload")
        with ZipFile(event.value.path()) as kit:
            report = json.loads(kit.read("checks.json"))
            assert not kit.testzip() and not report["issue"]
            for part in report["parts"]:
                assert part["watertight"] and part["contact_mm2"] > 0
                assert len(kit.read(part["file"])) > 84
            return report

    page.goto(url + "/make#keychain")
    page.click("#openCuts:enabled")
    ready()
    page.click("#cutDialog [data-axis=z]")
    ready()
    page.fill("#cutMM", "0.1")
    assert page.is_disabled("#cutDownload") and page.is_visible("#cutIssue")
    page.fill("#cutMM", "1.25")
    ready()
    page.click("#cutDialog [data-view=bed]")
    ready()
    split = download()
    assert split["axis"] == "z" and len(split["parts"]) == 2
    assert split["parts"][0]["dimensions"][2] == 1.25
    page.keyboard.press("Escape")
    page.wait_for_selector("#cutDialog", state="hidden")

    page.goto(url + "/generate?request=65mm+Sprout+figure")
    page.click("#openCuts:enabled")
    ready()
    page.click("#cutDialog [data-mode=base]")
    ready()
    page.set_viewport_size({"width": 375, "height": 812})
    assert page.locator("#cutDialog").evaluate("d => d.scrollWidth<=d.clientWidth")
    page.focus("#cutRange")
    page.keyboard.press("ArrowRight")
    ready()
    base = download()
    assert base["mode"] == "base" and len(base["parts"]) == 1
    assert base["distance"] == 0.41 and base["parts"][0]["dimensions"][2] == 64.59
    page.click("#cutClose")
    assert page.input_value("#size") == "65"
    assert not errors, errors
    print(
        "Passed cut placement, STL export, invalid plane, flat base and mobile checks."
    )
