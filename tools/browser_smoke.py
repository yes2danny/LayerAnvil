"""Optional end-to-end test. Run python -m tools.browser_smoke with Playwright and Chrome."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path
from threading import Thread
from unittest.mock import patch
from zipfile import ZipFile


@contextmanager
def studio(portable=None, *, profiles=None):
    # Never read or replace real drafts during automated edits, including
    # the portable app test (the child inherits this environment variable).
    with (
        tempfile.TemporaryDirectory() as folder,
        patch.dict(os.environ, LAYERANVIL_RECOVERY_DIR=folder),
        _studio(portable, profiles) as url,
    ):
        yield url


@contextmanager
def _studio(portable, profiles):
    if portable is not None:
        # Use a separate directory, with no source or working Python on PATH.
        with tempfile.TemporaryDirectory() as root:
            with ZipFile(portable) as bundle:
                bundle.extractall(root)
            exe = Path(root) / "LayerAnvil" / "LayerAnvil.exe"
            if profiles is not None:
                library = exe.parent / "library"
                library.mkdir(exist_ok=True)
                for name in ("ams-profile.json", "ams-profile-5.json"):
                    shutil.copyfile(Path(profiles) / name, library / name)
            with subprocess.Popen(
                [str(exe)],
                cwd=root,
                env={
                    **os.environ,
                    "LAYERANVIL_NO_BROWSER": "1",
                    "PATH": os.environ["SystemRoot"] + "\\System32",
                },
                stdout=subprocess.PIPE,
                text=True,
                creationflags=subprocess.CREATE_NO_WINDOW,
            ) as process:
                try:
                    line = process.stdout.readline()
                    if not line.startswith("LayerAnvil at "):
                        raise RuntimeError("Portable app failed to start")
                    yield line.split()[2]
                finally:
                    process.terminate()
                    process.wait(timeout=10)
    else:
        from forge.studio import Handler, ThreadingHTTPServer

        with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
            server.url = f"http://127.0.0.1:{server.server_port}"
            Thread(target=server.serve_forever, daemon=True).start()
            try:
                yield server.url
            finally:
                server.shutdown()


def exercise(page, url):
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(url + "/orbit")
    page.wait_for_selector("#export:enabled")
    assert not page.is_visible("#status"), page.inner_text("#status")
    page.click("[data-mode=play]")
    page.keyboard.press("ArrowUp")
    assert "Blocked" in page.inner_text("#feedback")
    page.click("#hint")
    assert "Counterclockwise" in page.inner_text("#feedback")
    page.click("#reveal")
    assert page.is_visible("#playMap")
    page.click("#ghost")
    page.keyboard.press("ArrowRight")
    assert "Tick 1 " in page.inner_text("#position")
    page.click("#undo")
    assert "Tick 0 " in page.inner_text("#position")
    page.click("[data-mode=parts]")
    page.select_option("#level", "mini")
    page.select_option("#finish", "solar")
    page.select_option("#diameter", "54")
    page.fill("#initials", "OF")
    assert page.is_disabled("#export")
    page.click("#edit")
    bounds = page.locator("#grid").bounding_box()

    def drag(x, y):
        page.mouse.move(
            bounds["x"] + bounds["width"] * (30 + x * 48) / 492,
            bounds["y"] + bounds["height"] * (30 + (3 - y) * 48) / 204,
        )

    drag(0, 0)
    page.mouse.down()
    drag(1, 0)
    drag(1, 3)
    drag(2, 3)
    page.mouse.up()
    assert page.is_disabled("#finishPath")
    assert "No way" in page.inner_text("#drawHelp")
    page.click("#back")
    page.click("#finishPath")
    assert page.is_enabled("#apply")
    page.click("#apply")
    page.wait_for_selector("#export:enabled")
    assert page.inner_text("#moves") == "3 moves"
    code = page.inner_text("#code")

    with page.expect_download() as data:
        page.click("#save")
    project = data.value.path().read_bytes()
    assert len(json.loads(project)["route"]) == 6
    page.click("#export")
    with page.expect_download() as pack:
        page.click("[data-export=kit]")
    with ZipFile(pack.value.path()) as archive:
        assert not archive.testzip()
        assert json.loads(archive.read("design.orbit.json")) == json.loads(project)
        assert archive.read("SPOILER.html").startswith(b"<!doctype")
    page.keyboard.press("Escape")
    page.reload()
    page.wait_for_selector("#export:enabled")
    page.set_input_files(
        "#file",
        {"name": "saved.orbit.json", "mimeType": "application/json", "buffer": project},
    )
    page.wait_for_function(
        "code=>document.getElementById('code').textContent===code", arg=code
    )
    page.click("[data-mode=play]")
    for key in ("Right", "Up", "Up", "Up", "Left", "Up"):
        page.keyboard.press("Arrow" + key)
    assert "Solved in 6 steps" in page.inner_text("#feedback")
    page.click("[data-mode=guide]")
    page.click("#closing")
    page.click("#auto")
    page.get_by_text("Locked · Marks aligned").wait_for(timeout=10000)
    page.set_viewport_size({"width": 375, "height": 812})
    assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
    assert not errors, errors
    print(
        "Passed generation, map, stops, hints, undo, editor, ZIP, project round trip, solve, assembly and mobile width."
    )


def workshop(page, url):
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.set_default_timeout(12000)

    def ready():
        page.wait_for_selector("#export:enabled")
        assert page.is_hidden("#error")
        assert page.is_hidden("#status")

    def open_tool(kind):
        page.goto(url)
        page.click(f'a[href="/make#{kind}"]')

    open_tool("keychain")
    ready()
    page.fill("#field-text", "HELLO")
    page.select_option("#field-style", "outline")
    ready()
    with page.expect_download() as save:
        page.click("#save")
    with page.expect_download() as kit:
        page.click("#export")
        page.click('[data-format="bundle"]')
    with ZipFile(kit.value.path()) as archive:
        stl = archive.read("keychain.stl")
        assert json.loads(archive.read("design.forge.json")) == json.loads(
            save.value.path().read_bytes()
        )
    page.goto(url)
    page.set_input_files(
        "#file",
        {
            "name": "test.forge.json",
            "mimeType": "application/json",
            "buffer": save.value.path().read_bytes(),
        },
    )
    ready()
    assert page.input_value("#field-text") == "HELLO"
    open_tool("import")
    page.set_input_files(
        "#stl", {"name": "tag.stl", "mimeType": "model/stl", "buffer": stl}
    )
    ready()
    assert "tag.stl" in page.inner_text("#list")
    assert page.is_checked("#proportions")
    page.fill("#field-size2", "6")
    ready()
    assert page.inner_text("#height") == "6 mm"
    page.click("#undo")
    ready()
    assert page.inner_text("#height") == "4 mm"
    page.click("#redo")
    ready()
    assert page.inner_text("#height") == "6 mm"
    open_tool("creature")
    ready()
    assert "Reinforced trees" in page.inner_text("#supportDetail")
    page.click("#undersides")
    assert page.is_visible("#mapKey") and page.is_disabled("#mono")
    page.click("#undersides")
    assert page.is_hidden("#mapKey") and page.is_enabled("#mono")
    page.select_option("#field-ears", "round")
    ready()
    for supported in (True, False):
        if not supported:
            page.uncheck("#field-treeSupports")
            ready()
        assert page.is_checked("#field-treeSupports") == supported
        assert page.is_visible("#supportPlan") == supported
        page.click("#export")
        assert page.is_visible("#creatureNote") and page.is_hidden("#standardNote")
        assert ("automatic tree" in page.inner_text("#creatureNote")) == supported
        with page.expect_download() as file:
            page.click('[data-format="plate"]')
        with ZipFile(file.value.path()) as plate:
            assert ("Metadata/model_settings.config" in plate.namelist()) == supported
        page.click("#close")
    page.click("#undo")
    ready()
    assert page.is_checked("#field-treeSupports")
    page.click("#expand:enabled")
    ready()
    assert page.is_checked("#field-adaptiveSupports")
    assert "Small overhangs included" in page.inner_text("#supportDetail")
    page.click("#undersides")
    page.click("#front")
    page.locator("canvas").click()
    assert page.input_value("#list") != "0"
    page.click("#undo")
    ready()
    assert page.inner_text("#name") == "Creature studio"
    open_tool("builder")
    ready()
    assert not page.is_checked("#field-adaptiveSupports")
    assert page.is_hidden("#supportPlan")
    page.get_by_text("New blank").click()
    page.select_option("#primitive", "box")
    page.get_by_text("+ Add", exact=True).click()
    ready()
    page.select_option("#primitive", "cylinder")
    page.get_by_text("+ Add", exact=True).click()
    page.fill("#field-size0", "8")
    page.fill("#field-size1", "8")
    page.fill("#field-size2", "30")
    page.get_by_text("Cut", exact=True).click()
    ready()
    assert float(page.inner_text("#volume").split()[0]) < 9.68
    open_tool("relief")
    ready()
    page.set_input_files("#image", str(Path("forge/web/keychain.png").resolve()))
    page.select_option("#field-tone", "stamp")
    ready()
    page.set_viewport_size({"width": 375, "height": 812})
    assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
    assert not errors, errors
    print(
        "Passed editable keychain, project transfer, STL round trip, resize, undo, redo, face selection, cuts, image import and mobile checks."
    )


def generator(page, url):
    errors = []
    page.on("pageerror", lambda exc: errors.append(str(exc)))
    page.goto(url)
    assert (
        page.locator("header .repo").get_attribute("href")
        == "https://github.com/yes2danny/LayerAnvil"
    )
    assert page.locator("header .brand img").evaluate("el => el.naturalWidth > 0")
    page.fill("#prompt", '72mm Sprout keychain with a 6 mm hole "SAM"')
    page.click("#launch button.primary")

    def done():
        page.wait_for_selector("#bundle:enabled", timeout=10000)
        assert "Closed solid" in page.inner_text("#health")

    done()
    assert page.input_value("#size") == "72" and page.input_value("#hole") == "6"
    assert page.input_value("#label") == "SAM"
    page.click("#edit")
    page.wait_for_selector("#products:enabled")
    page.click("#products")
    done()
    assert page.input_value("#label") == "SAM"
    with page.expect_download() as save:
        page.click("#save")
    with page.expect_download() as pack:
        page.click("#bundle")
    with ZipFile(pack.value.path()) as z:
        assert not z.testzip()
        assert "layered.3mf" in z.namelist()
        assert json.loads(z.read("design.forge.json")) == json.loads(
            save.value.path().read_bytes()
        )
        stl = z.read("keychain.stl")
    page.goto(url)
    page.set_input_files(
        "#file",
        {
            "name": "my.forge.json",
            "mimeType": "application/json",
            "buffer": save.value.path().read_bytes(),
        },
    )
    done()
    assert page.input_value("#source") == "Sprout"
    page.click("[data-kind=magnet]")
    done()
    assert page.is_visible("#magnet")
    page.set_input_files(
        "#file", {"name": "remix.stl", "mimeType": "model/stl", "buffer": stl}
    )
    page.locator("#title", has_text="remix").wait_for()
    done()
    page.fill("#label", "")
    done()
    page.check("#inlay")
    done()
    page.click("#precision")
    assert page.locator("#pcDrawing [data-id]").count() >= 1
    page.click("#pcCancel")
    # An arbitrary PNG created locally, with real transparency and a dark feature.
    image = page.evaluate("""async () => {
        const canvas=document.createElement("canvas")
        canvas.width=canvas.height=96
        const g=canvas.getContext("2d")
        g.fillStyle="#ff8632"
        g.fillRect(12,10,72,76)
        g.fillStyle="#172320"
        g.fillRect(30,29,14,21)
        g.fillRect(56,29,14,21)
        return canvas.toDataURL().split(",")[1]
    }""")
    import base64

    page.set_input_files(
        "#file",
        {
            "name": "icon.png",
            "mimeType": "image/png",
            "buffer": base64.b64decode(image),
        },
    )
    page.locator("#title", has_text="icon").wait_for()
    done()
    page.click("[data-kind=figure]")
    done()
    assert page.is_visible("#puff")
    page.click("[data-kind=badge]")
    done()
    page.check("#inlay")
    done()
    page.click("#precision")
    twins = page.locator('#pcDrawing path[data-id][fill="#172320"]')
    assert twins.count() == 2
    # Click the two separate areas that share a material, then change only one.
    twins.first.click()
    first = page.inner_text("#pcDetail")
    twins.last.click()
    assert page.inner_text("#pcDetail") != first
    page.fill("#pcHex", "#3854ac")
    page.click("#pcUse")
    assert twins.count() == 1
    page.click("#pcApply")
    page.wait_for_selector("#colorStudio", state="hidden")
    for kind in ("necklace", "keychain", "magnet", "badge"):
        page.click(f'[data-kind="{kind}"]')
        done()
        assert "1 recolored" in page.inner_text("#editDetails")
        assert "3 COLORS" in page.inner_text("#bandTitle")
    with page.expect_download() as collection:
        page.click("#collection")
    with ZipFile(collection.value.path()) as z:
        index = json.loads(z.read("collection.json"))
        assert len(index) == 8 and not any("skipped" in r for r in index.values()), (
            index
        )
        for kind in ("keychain", "necklace", "badge", "magnet"):
            assert any(s["color"] == "#3854ac" for s in index[kind]["steps"])
    if len(sys.argv) == 2:
        # Only the disposable portable installation is written to.
        page.click("#remember")
        page.fill("#nickname", "My Drawing")
        page.click("#store button")
        page.locator("#title", has_text="My Drawing").wait_for()
        page.goto(url + "/generate?request=My+Drawing+stamp")
        done()
        assert page.input_value("#source") == "My Drawing"
        assert "Stamp" in page.inner_text("#title")
    page.set_viewport_size({"width": 375, "height": 812})
    assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
    assert not errors, errors
    print(
        "Passed generator prompt, shape editing, reload, color kit, drawing, STL, collection and mobile checks."
    )


def thin_details(page, url):
    from tests.test_precision import drawing

    page.goto(url + "/generate?request=Sprout+stamp")
    page.wait_for_selector("#bundle:enabled")
    assert page.is_hidden("#thinDetails")
    page.set_input_files(
        "#file",
        {
            "name": "Detail.forge.json",
            "mimeType": "application/json",
            "buffer": json.dumps(drawing()).encode(),
        },
    )
    page.wait_for_selector("#thinDetails")
    assert "1 thin detail " in page.inner_text("#thinNote")
    assert not page.is_checked("#fineWalls")
    page.set_viewport_size({"width": 375, "height": 812})
    assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
    if page.is_visible("#ams"):
        page.click("#reviewWalls")
        assert page.is_visible("#fineWalls") and not page.is_checked("#fineWalls")
        assert page.locator("#fineWalls:focus").count() == 1
        page.check("#fineWalls")
        page.wait_for_selector("#ams:enabled")
        assert page.is_hidden("#reviewWalls")
        assert "Fine walls enabled" in page.inner_text("#thinNote")
        with page.expect_download() as saved:
            page.click("#ams")
        with ZipFile(saved.value.path()) as z:
            config = json.loads(z.read("Metadata/project_settings.config"))
            assert config["wall_generator"] == "arachne"
    else:
        assert page.is_hidden("#reviewWalls")
        assert "variable-width" in page.inner_text("#thinNote")
    page.select_option("#source", "Sprout")
    page.wait_for_selector("#thinDetails", state="hidden")
    page.wait_for_selector("#bundle:enabled")
    assert "Sprout" in page.inner_text("#title")
    print("Passed thin detail warning, profile handling and mobile layout.")


def precision(page, url):
    errors = []
    page.on("pageerror", lambda exc: errors.append(str(exc)))
    page.goto(url + "/generate?request=flat+Sprout+keychain")
    page.click("#precision")
    assert page.locator("#pcDrawing path[data-id]").count() >= 2
    assert page.inner_text("#pcCount") == "4 / 5"
    page.click("#pcFocus")
    page.click("#pcFit")
    page.keyboard.press("ArrowRight")
    assert "Detail 2 " in page.inner_text("#pcDetail")
    page.fill("#pcHex", "A1B2C3")
    with page.expect_response(
        lambda r: (
            r.url.endswith("/recovery")
            and r.request.post_data_json.get("slot") == "color"
        )
    ) as draft:
        page.click("#pcUse")
    assert draft.value.ok
    assert page.inner_text("#pcCount") == "5 / 5"
    page.keyboard.press("Control+z")
    assert page.is_disabled("#pcApply")
    page.click("#pcRedo")
    page.click("#pcApply")
    page.wait_for_selector("#colorStudio", state="hidden")
    assert "5 COLORS" in page.inner_text("#bandTitle")
    with page.expect_download() as saved:
        page.click("#save")
    project = json.loads(saved.value.path().read_bytes())
    assert list(project["settings"]["regionPaints"].values()) == ["#a1b2c3"]
    with page.expect_download() as pack:
        page.click("#bundle")
    with ZipFile(pack.value.path()) as z:
        assert json.loads(z.read("design.forge.json")) == project
        assert any("a1b2c3" in n.lower() for n in z.namelist())
    page.goto(url)
    page.click("#recovery summary")
    page.locator("#draftList .row", has_text="Sprout").get_by_text("Resume").click()
    page.wait_for_selector("#precision:enabled")
    assert "5 COLORS" in page.inner_text("#bandTitle")
    page.set_viewport_size({"width": 375, "height": 812})
    page.click("#precision")
    assert page.evaluate(
        "document.querySelector('#colorStudio').scrollWidth<=innerWidth"
    )
    page.click("#pcNext")
    page.click("#pcCancel")
    page.click("#restore")
    page.wait_for_selector("#precision:enabled")
    assert "4 COLORS" in page.inner_text("#bandTitle")
    assert not errors, errors
    print(
        "Passed precision editing, fifth color, history, print kit, recovery and reset."
    )


if __name__ == "__main__":
    from playwright.sync_api import sync_playwright

    portable = sys.argv[1] if len(sys.argv) == 2 else None
    with studio(portable) as url, sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            channel="chrome", headless=True, args=["--enable-unsafe-swiftshader"]
        )
        exercise(
            browser.new_page(
                viewport={"width": 1360, "height": 850}, reduced_motion="reduce"
            ),
            url,
        )
        workshop(browser.new_page(viewport={"width": 1360, "height": 860}), url)
        generator(browser.new_page(viewport={"width": 1360, "height": 860}), url)
        precision(browser.new_page(viewport={"width": 1360, "height": 860}), url)
        thin_details(browser.new_page(), url)
        from tools.cut_smoke import exercise as exercise_cuts

        exercise_cuts(browser.new_page(viewport={"width": 1360, "height": 860}), url)
        browser.close()
