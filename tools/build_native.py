"""Build the optional mesh extension for the Python running this command."""

import json
import os
import shutil
import subprocess
import sys
import sysconfig
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NATIVE = ROOT / "native"
MODULE = "_layeranvil_mesh"


def build():
    env = dict(os.environ, PYO3_PYTHON=sys.executable, PYO3_BUILD_EXTENSION_MODULE="1")
    args = [
        "cargo",
        "rustc",
        "--locked",
        "--release",
        "--message-format=json-render-diagnostics",
    ]
    if sys.platform == "darwin":
        args.extend(
            ["--", "-C", "link-arg=-undefined", "-C", "link-arg=dynamic_lookup"]
        )
    output = subprocess.check_output(args, cwd=NATIVE, env=env, text=True)
    artifact = next(
        Path(record["filenames"][0])
        for record in map(json.loads, output.splitlines())
        if record["reason"] == "compiler-artifact"
        and record["target"]["name"] == MODULE
    )
    dest = ROOT / "forge" / (MODULE + sysconfig.get_config_var("EXT_SUFFIX"))
    temp = dest.with_suffix(".tmp")
    shutil.copyfile(artifact, temp)
    temp.replace(dest)
    subprocess.run(
        [
            sys.executable,
            "-c",
            (
                f"from forge.{MODULE} import mesh_xml, read_stl, write_stl, check_mesh, mesh_volume, "
                "ink_mask, segment_rgb, contour_runs, smooth_ring, front_view, worker_limit, deflate_bytes"
            ),
        ],
        cwd=ROOT,
        check=True,
    )
    print(f"Installed {dest}")


def copy_notices(folder):
    """Include the locked dependencies' notices with the portable app."""
    info = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1"], cwd=NATIVE
    )
    for package in json.loads(info)["packages"]:
        if package["source"] is None:
            continue
        target = folder / (package["name"] + "-" + package["version"])
        target.mkdir(parents=True)
        for file in Path(package["manifest_path"]).parent.glob("LICENSE*"):
            shutil.copyfile(file, target / file.name)
    docs = Path(
        subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    )
    docs = docs / "share" / "doc" / "rust"
    shutil.copyfile(docs / "COPYRIGHT-library.html", folder / "COPYRIGHT-library.html")
    shutil.copytree(docs / "licenses", folder / "licenses")


if __name__ == "__main__":
    build()
