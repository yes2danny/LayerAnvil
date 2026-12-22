"""Run from a clean Windows Python 3.12 environment with PyInstaller installed."""

import argparse
import shutil
import subprocess
import sys
from importlib.metadata import distribution
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]


def bundle(native=False):
    if sys.platform != "win32":
        raise SystemExit("Run this script on Windows.")
    if native:
        if __package__:
            from . import build_native
        else:
            import build_native

        build_native.build()
    target = ROOT / "output"
    target.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=target) as temp:
        args = [
            sys.executable,
            "-m",
            "PyInstaller",
            "--name",
            "LayerAnvil",
            "--onedir",
            "--noupx",
            "--console",
            "--icon",
            str(ROOT / "branding" / "LayerAnvil.ico"),
            "--log-level",
            "WARN",
            "--distpath",
            temp,
            "--workpath",
            str(Path(temp) / "work"),
            "--specpath",
            temp,
            "--paths",
            str(ROOT),
            "--collect-data",
            "trimesh",
        ]
        if not native:
            args += ["--exclude-module", "forge._layeranvil_mesh"]
        for source, dest in [
            ("forge/web", "forge/web"),
            ("docs/PRINT.md", "docs"),
            ("LICENSE", "."),
            ("LICENSES", "LICENSES"),
        ]:
            args += ["--add-data", f"{ROOT / source};{dest}"]
        subprocess.run(
            [*args, str(ROOT / "tools" / "portable_entry.py")], cwd=ROOT, check=True
        )
        output = Path(temp) / "LayerAnvil"
        for file in ("LICENSE", "README.md", "MACBOOK_HANDOFF.md"):
            shutil.copyfile(ROOT / file, output / file)
        shutil.copytree(
            ROOT / "docs", output / "docs", ignore=shutil.ignore_patterns("*.tmp")
        )
        shutil.copytree(ROOT / "LICENSES", output / "LICENSES")
        licenses = output / "ThirdParty"
        licenses.mkdir()
        if native:
            if not list(output.rglob("_layeranvil_mesh*.pyd")):
                raise RuntimeError("Missing Rust extension in portable app")
            build_native.copy_notices(licenses / "Rust")
        shutil.copyfile(Path(sys.base_prefix) / "LICENSE.txt", licenses / "Python.txt")
        for name in (
            "manifold3d",
            "trimesh",
            "numpy",
            "packaging",
            "pyinstaller",
            "setuptools",
        ):
            dist = distribution(name)
            for f in dist.files or ():
                if "licenses" in f.parts:
                    file = (
                        licenses
                        / (name + "-" + dist.version)
                        / Path(*f.parts[f.parts.index("licenses") + 1 :])
                    )
                    file.parent.mkdir(exist_ok=True, parents=True)
                    shutil.copyfile(dist.locate_file(f), file)
        for script, flags in (
            ("Start LayerAnvil Discover.cmd", "--discover --companion"),
            ("Stop Bambuddy.cmd", "--stop-companion"),
        ):
            (output / script).write_bytes(
                (
                    '@echo off\r\nsetlocal\r\ncd /d "%~dp0" || exit /b 1\r\n'
                    f'"%~dp0LayerAnvil.exe" {flags}\r\n'
                    "if errorlevel 1 pause\r\n"
                ).encode("ascii")
            )
        (output / "START.txt").write_text(
            "Extract the entire folder and run LayerAnvil.exe. Keep the console open while using the studio in your browser. Press Ctrl+C in the console to stop.\n\nFor Discover, open Start LayerAnvil Discover.cmd. It can start the optional local Bambuddy 08M companion if already installed with Docker Desktop. Press Ctrl+C to stop both if the launcher started it. If you closed the console, run Stop Bambuddy.cmd to stop the companion. See docs/build_08n.md.\n\nNo separate Python install is needed. See LICENSE and ThirdParty for notices.",
            encoding="utf8",
        )
        name = "LayerAnvil-Windows-x64" + ("-Rust-0.8.14" if native else "")
        print(shutil.make_archive(str(target / name), "zip", temp, "LayerAnvil"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--native",
        action="store_true",
        help="Build with Rust mesh, artwork and compression support",
    )
    bundle(parser.parse_args().native)
