import json
import unittest
from unittest.mock import call, patch

from tools import iphone_simulator as launcher


def device(udid, *, name=launcher.MODEL, available=True, state="Shutdown"):
    return {"name": name, "udid": udid, "state": state, "isAvailable": available}


DEVICES = {
    "com.apple.CoreSimulator.SimRuntime.iOS-26-9": [device("older", state="Booted")],
    "com.apple.CoreSimulator.SimRuntime.iOS-26-10": [
        device("newest"),
        device("running", state="Booted"),
        device("different", name="iPhone SE"),
    ],
    "com.apple.CoreSimulator.SimRuntime.iOS-27-0": [
        device("unavailable", available=False)
    ],
    "com.apple.CoreSimulator.SimRuntime.tvOS-27-0": [device("tv")],
}


class SimulatorTests(unittest.TestCase):
    def test_latest_available_ios_prefers_booted_on_same_runtime(self):
        self.assertEqual(launcher.select_device(DEVICES), "running")
        self.assertEqual(launcher.select_device(DEVICES, "different"), "different")
        for invalid in ("tv", "unavailable", "absent"):
            with self.assertRaises(ValueError):
                launcher.select_device(DEVICES, invalid)
        with self.assertRaises(ValueError):
            launcher.select_device({})

    def test_launch_uses_selected_device_and_local_origin(self):
        from forge import studio

        with (
            patch.object(launcher.sys, "platform", "darwin"),
            patch.object(launcher.sys, "argv", ["iphone_simulator", "--udid", "older"]),
            patch.object(
                launcher.subprocess,
                "check_output",
                return_value=json.dumps({"devices": DEVICES}),
            ),
            patch.object(launcher.subprocess, "run") as run,
            patch.object(
                studio,
                "main",
                side_effect=lambda open_url: open_url("http://127.0.0.1:8123"),
            ),
        ):
            launcher.main()
        self.assertEqual(
            run.call_args_list,
            [
                call(["xcrun", "simctl", "bootstatus", "older", "-b"], check=True),
                call(["open", "-a", "Simulator"], check=True),
                call(
                    [
                        "xcrun",
                        "simctl",
                        "openurl",
                        "older",
                        "http://127.0.0.1:8123/make#creature",
                    ],
                    check=True,
                ),
            ],
        )
