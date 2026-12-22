"""Launch the desktop studio in Simulator Safari. The Mac keeps running the engine."""

import argparse
import json
import re
import subprocess
import sys

MODEL = "iPhone 17 Pro Max"


def select_device(devices, requested=None):
    candidates = []
    for runtime, entries in devices.items():
        version = re.search(r"\.iOS-(\d+(?:-\d+)*)$", runtime)
        if not version:
            continue
        for item in entries:
            if not item.get("isAvailable", True):
                continue
            if requested:
                if item["udid"] != requested:
                    continue
            elif item["name"] != MODEL:
                continue
            rank = tuple(map(int, version[1].split("-")))
            candidates.append((rank, item.get("state") == "Booted", item["udid"]))
    if not candidates:
        raise ValueError(
            f"No available iOS simulator for {requested or MODEL}. "
            "Install an iOS runtime and create the device in Xcode, or pass "
            "--udid with an ID from 'xcrun simctl list devices available'."
        )
    return max(candidates)[-1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--udid", help="Use a specific installed iOS simulator")
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error(
            "This launcher needs macOS and Xcode. Use tools.iphone_smoke for browser tests."
        )
    from forge.studio import main as serve

    try:
        listing = subprocess.check_output(
            ["xcrun", "simctl", "list", "devices", "available", "--json"], text=True
        )
        udid = select_device(json.loads(listing)["devices"], args.udid)
        subprocess.run(["xcrun", "simctl", "bootstatus", udid, "-b"], check=True)
        subprocess.run(["open", "-a", "Simulator"], check=True)

        def open_preview(url):
            # The simulated browser talks to the Mac's loopback-only server.
            subprocess.run(
                ["xcrun", "simctl", "openurl", udid, url + "/make#creature"],
                check=True,
            )

        serve(open_url=open_preview)
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
