"""Choose one CPU budget for all LayerAnvil geometry work at startup."""

import os
import sys


def _affinity():
    try:
        if sys.platform == "win32":
            import ctypes

            mask = ctypes.c_size_t()
            system = ctypes.c_size_t()
            if ctypes.windll.kernel32.GetProcessAffinityMask(
                ctypes.c_void_p(-1), ctypes.byref(mask), ctypes.byref(system)
            ):
                return mask.value.bit_count() or None
        elif hasattr(os, "sched_getaffinity"):
            return len(os.sched_getaffinity(0))
    except OSError:
        pass
    return None


try:
    from ._layeranvil_mesh import worker_limit
except ImportError:
    WORKERS = 1
else:
    WORKERS = worker_limit(_affinity())
