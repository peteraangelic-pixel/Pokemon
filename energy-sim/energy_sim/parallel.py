"""Wspólny backend parti: Rust FFI albo Python + multiprocessing."""
from __future__ import annotations

import multiprocessing as mp
import os

from . import ffi

_WORKER_STATE = {}


def _init_worker(profiles, techs, params):
    _WORKER_STATE["profiles"] = profiles
    _WORKER_STATE["techs"] = techs
    _WORKER_STATE["params"] = params


def _eval_worker(caps):
    from .optimize import evaluate

    return evaluate(
        _WORKER_STATE["profiles"], caps, _WORKER_STATE["techs"], _WORKER_STATE["params"]
    )


def _python_backend(profiles, caps_list, techs, params, workers):
    from .optimize import evaluate

    if workers <= 1 or len(caps_list) <= 1:
        results = [evaluate(profiles, caps, techs, params) for caps in caps_list]
        for result in results:
            result["backend"] = "python"
        return results
    # fork jest szybszy na Linuksie; spawn jest fallbackiem na platformach bez fork.
    methods = mp.get_all_start_methods()
    method = "fork" if "fork" in methods else "spawn"
    ctx = mp.get_context(method)
    with ctx.Pool(
        processes=workers,
        initializer=_init_worker,
        initargs=(profiles, techs, params),
    ) as pool:
        results = pool.map(_eval_worker, caps_list)
    for result in results:
        result["backend"] = "python-multiprocessing"
    return results


def evaluate_batch(
    profiles,
    caps_list,
    techs,
    params=None,
    backend="auto",
    workers=None,
):
    """Oceni listę konfiguracji zachowując ich kolejność.

    backend=auto wybiera Rust, jeśli biblioteka jest zbudowana; backend=python
    wymusza fallback, a backend=ffi wymusza błąd zamiast cichego fallbacku.
    """
    if backend not in ("auto", "ffi", "python"):
        raise ValueError("backend must be auto, ffi or python")
    params = params or {}
    caps_list = list(caps_list)
    if not caps_list:
        return []
    if backend in ("auto", "ffi") and ffi.available(require=backend == "ffi"):
        metrics = ffi.simulate_batch(profiles, caps_list, techs, params)
        return [ffi.metrics_to_result(item, caps, params)
                for item, caps in zip(metrics, caps_list)]
    if workers is None:
        workers = min(4, os.cpu_count() or 1)
    workers = max(1, int(workers))
    return _python_backend(profiles, caps_list, techs, params, workers)
