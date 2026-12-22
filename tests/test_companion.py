import json
import unittest
from unittest.mock import call, patch

from forge import companion, studio


def inspect(state="running", identifier="abc", bindings=companion.BINDINGS):
    return (
        f"{identifier} {state} {companion.IMAGE} layeranvil-bridge review "
        f"layeranvil-bridge_default {json.dumps(bindings)}"
    )


class CompanionTests(unittest.TestCase):
    @patch("forge.companion.http.client.HTTPConnection")
    @patch("forge.discover.companion_ready")
    def test_status_does_not_confuse_first_visit_with_ready(self, ready, connection):
        ready.return_value = False
        self.assertEqual(companion.status(), "offline")
        connection.assert_not_called()
        ready.return_value = True
        conn = connection.return_value
        response = conn.getresponse.return_value
        response.status = 200
        for flag, expected in [
            (True, "setup"),
            (False, "configured"),
            ("false", "unknown"),
        ]:
            response.read.return_value = json.dumps({"requires_setup": flag}).encode()
            data = json.loads(studio.render_request({}, "/discover/status"))
            self.assertTrue(data["ready"])
            self.assertEqual(data["companion"], expected)
            conn.request.assert_called_with("GET", "/api/v1/auth/status")
        response.status = 302
        self.assertEqual(companion.status(), "unknown")
        conn.request.side_effect = TimeoutError()
        self.assertEqual(companion.status(), "unknown")
        self.assertEqual(conn.close.call_count, 5)

    @patch("forge.discover.companion_ready", return_value=True)
    @patch("forge.companion._docker")
    def test_only_the_companion_we_started_gets_stopped(self, docker, ready):
        docker.side_effect = [inspect("exited"), "abc", inspect(), "abc"]
        with self.assertRaisesRegex(RuntimeError, "studio exit"), companion.running():
            self.assertEqual(docker.call_args, call("start", "abc", timeout=60))
            raise RuntimeError("studio exit")
        self.assertEqual(
            docker.call_args, call("stop", "--time", "30", "abc", timeout=45)
        )
        docker.reset_mock()
        docker.side_effect = [inspect()]
        with companion.running():
            pass
        self.assertEqual(docker.call_count, 1)
        docker.side_effect = [inspect(identifier="new")]
        self.assertFalse(companion.stop("old"))
        self.assertEqual(docker.call_args.args[0], "inspect")

    @patch("forge.companion._docker")
    def test_do_not_start_or_stop_unexpected_deployments(self, docker):
        for result in (
            inspect("exited").replace("127.0.0.1", "0.0.0.0"),
            inspect().replace(companion.IMAGE, "other"),
            inspect("exited", bindings={}),
            inspect("exited").replace("bridge_default", "bridge_host"),
            inspect("exited").replace(" review ", " other "),
            "invalid",
        ):
            docker.reset_mock()
            docker.return_value = result
            with companion.running():
                pass
            self.assertFalse(companion.stop())
            self.assertEqual(
                [c.args[0] for c in docker.call_args_list], ["inspect"] * 2
            )

    @patch("forge.companion._docker", side_effect=OSError)
    def test_optional_when_docker_is_absent(self, docker):
        with companion.running():
            self.assertEqual(docker.call_count, 1)
