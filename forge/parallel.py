"""Isolate GIL-bound Manifold outlines. Only the studio starts helper processes."""

import os
import sys
from concurrent.futures import ProcessPoolExecutor
from concurrent.futures.process import BrokenProcessPool
from multiprocessing import get_context
from threading import Lock

from . import WORKERS

_owner = Lock()
_pool = None
_ready = []
_disabled = False


def _available_bytes():
    try:
        if sys.platform == "win32":
            import ctypes

            class Status(ctypes.Structure):
                _fields_ = [
                    ("length", ctypes.c_uint32),
                    ("load", ctypes.c_uint32),
                    ("total", ctypes.c_uint64),
                    ("available", ctypes.c_uint64),
                    ("rest", ctypes.c_uint64 * 5),
                ]

            status = Status()
            status.length = ctypes.sizeof(status)
            if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
                return status.available
        elif hasattr(os, "sysconf"):
            return os.sysconf("SC_AVPHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
    except (OSError, ValueError):
        pass
    return None


def helper_count(workers, free):
    # The main process handles the first color. Reserve at least 1 GiB
    # and budget another GiB per helper, including worst-case intermediates.
    room = 1 if free is None else max(0, (free >> 30) - 1)
    return min(3, workers - 1, room)


def _initialize():
    # A portable app can be closed by closing the console. Do not leave
    # spawned workers waiting on the work queue if the parent disappears.
    from multiprocessing import parent_process
    from threading import Thread

    parent = parent_process()
    if parent is not None:

        def monitor():
            parent.join()
            os._exit(0)

        Thread(target=monitor, daemon=True).start()


def _warm():
    from . import tracing

    return tracing.native()


def start():
    """Start asynchronously when the generator opens, never on package import."""
    global _pool, _ready, _disabled
    with _owner:
        if _pool is not None or _disabled or WORKERS == 1:
            return
        count = helper_count(WORKERS, _available_bytes())
        if count == 0:
            return
        try:
            _pool = ProcessPoolExecutor(
                max_workers=count,
                mp_context=get_context("spawn"),
                initializer=_initialize,
            )
            _ready = [_pool.submit(_warm) for _ in range(count)]
        except (OSError, RuntimeError, MemoryError):
            _disabled = True
            if _pool is not None:
                _pool.shutdown(wait=False, cancel_futures=True)
                _pool = None


def stop():
    global _pool, _ready
    with _owner:
        pool, _pool = _pool, None
        _ready = []
    if pool is not None:
        pool.shutdown(cancel_futures=True)


def ready(wait=False):
    with _owner:
        tasks = _ready
    if not tasks or (not wait and not all(task.done() for task in tasks)):
        return False
    try:
        return all(task.result() for task in tasks)
    except (BrokenProcessPool, OSError, RuntimeError):
        return False


def ordered(function, jobs):
    """Share masks with the parent and consume results in palette order."""
    global _disabled
    pool = _pool
    futures = {}
    try:
        if pool is not None and ready():
            try:
                # The main process also computes a share of large palettes.
                # In particular, avoid sending 3 of 4 bands to one helper.
                stride = len(_ready) + 1
                for i in range(1, len(jobs)):
                    if i % stride:
                        futures[i] = pool.submit(function, *jobs[i])
            except (RuntimeError, OSError, MemoryError):
                _disabled = True
                stop()
                futures.clear()
        for i, args in enumerate(jobs):
            if i in futures:
                try:
                    result = futures[i].result()
                except BrokenProcessPool:
                    _disabled = True
                    stop()
                    futures.clear()
                else:
                    yield result
                    continue
            yield function(*args)
    finally:
        for future in futures.values():
            future.cancel()
