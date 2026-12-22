"""Optional, on-demand Windows launcher and local setup check for Discover."""

import http.client
import json
import os
import subprocess
import time
from contextlib import contextmanager
from pathlib import Path

from . import discover

CONTAINER = "layeranvil-bridge-review-1"
IMAGE = "layeranvil-bambuddy:08m"
BINDINGS = {"8000/tcp": [{"HostIp": "127.0.0.1", "HostPort": "18483"}]}


def status():
    """Report readiness without passing tokens, cookies or the user's browser state."""
    if not discover.companion_ready():
        return "offline"
    conn = http.client.HTTPConnection("127.0.0.1", 18483, timeout=1)
    try:
        conn.request("GET", "/api/v1/auth/status")
        response = conn.getresponse()
        if response.status == 200:
            data = json.loads(response.read(2048))
            if isinstance(data, dict):
                if data.get("requires_setup") is True:
                    return "setup"
                if data.get("requires_setup") is False:
                    return "configured"
    except (OSError, ValueError, http.client.HTTPException):
        pass
    finally:
        conn.close()
    return "unknown"


def _docker(*args, timeout=10):
    # Only the local Docker Desktop engine. Ignore remote contexts and user
    # aliases, and never ask Docker to install, pull or create a service.
    executable = (
        Path(os.environ.get("ProgramFiles", ""))
        / "Docker/Docker/resources/bin/docker.exe"
    )
    if not executable.is_absolute() or not executable.is_file():
        raise FileNotFoundError
    proc = subprocess.run(
        [
            str(executable),
            "--host",
            "npipe:////./pipe/dockerDesktopLinuxEngine",
            "container",
            *args,
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
        check=True,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    return proc.stdout.strip()


def _inspect():
    # Limit inspect output to non-secret deployment details.
    result = _docker(
        "inspect",
        "--format",
        "{{.Id}} {{.State.Status}} {{.Config.Image}} "
        '{{index .Config.Labels "com.docker.compose.project"}} '
        '{{index .Config.Labels "com.docker.compose.service"}} '
        "{{.HostConfig.NetworkMode}} {{json .HostConfig.PortBindings}}",
        CONTAINER,
    )
    identifier, state, image, project, service, network, ports = result.split(" ", 6)
    if (
        image != IMAGE
        or project != "layeranvil-bridge"
        or service != "review"
        or network != "layeranvil-bridge_default"
        or json.loads(ports) != BINDINGS
    ):
        raise ValueError("Unexpected companion configuration")
    return identifier, state


def stop(identifier=None):
    try:
        current, state = _inspect()
        if identifier is not None and identifier != current:
            return False
        if state == "running":
            _docker("stop", "--time", "30", current, timeout=45)
        return True
    except (OSError, ValueError, subprocess.SubprocessError):
        print("Could not stop the companion. Check Docker Desktop.", flush=True)
        return False


@contextmanager
def running():
    started = None
    try:
        try:
            identifier, state = _inspect()
            if state in {"created", "exited"}:
                print("Starting Bambuddy on this PC...", flush=True)
                _docker("start", identifier, timeout=60)
                started = identifier
            if state in {"running", "created", "exited"}:
                deadline = time.monotonic() + 40
                while not discover.companion_ready():
                    if time.monotonic() >= deadline:
                        raise TimeoutError
                    time.sleep(0.5)
        except (OSError, ValueError, subprocess.SubprocessError):
            print(
                "Opening Discover without a confirmed companion. Check Docker Desktop, then refresh.",
                flush=True,
            )
        yield
    finally:
        if started:
            stop(started)
