"""Poszukiwanie taniej architektury przy kryteriach EUE i CO2.

Losowe próbki i sąsiedzi współrzędni są oceniani partiami przez Rust/Rayon
lub Python/multiprocessing. Wynik końcowy jest przeliczany referencyjnym
modelem Python, więc raport nie zależy od tego, który backend wykonał search.
"""
from __future__ import annotations

import math
import random

from .cost import annual_cost
from .dispatch import simulate
from .parallel import evaluate_batch

CAP_KEYS = ("pv", "wind", "nuclear", "geo", "gas", "li_p", "li_e", "fe_p", "fe_e")


def evaluate(profiles, caps, techs, params=None):
    sim = simulate(profiles, caps, techs, params)
    cost = annual_cost(caps, sim, techs, params)
    out = dict(cost)
    out["caps"] = dict(caps)
    out["sim"] = sim
    out["eue_frac"] = sim["eue_frac"]
    out["unserved_mwh"] = sim["unserved_mwh"]
    out["curtail_mwh"] = sim["curtail_mwh"]
    out["backend"] = "python-reference"
    return out


def _objective(result):
    return result.get("objective_usd", result.get("total_usd", float("inf")))


def _feasible(result, eue_target, co2_limit=None):
    if result["eue_frac"] > eue_target + 1e-12:
        return False
    if co2_limit is not None and result["co2_g_kwh"] > co2_limit + 1e-9:
        return False
    return True


def _sample_caps(rng, load_mw):
    scale = max(1.0, load_mw)

    def logu(lo, hi):
        return math.exp(rng.uniform(math.log(lo), math.log(hi)))

    pv = logu(0.20 * scale, 6.0 * scale)
    wind = logu(0.20 * scale, 6.0 * scale)
    nuclear = 0.0 if rng.random() < 0.5 else logu(0.20 * scale, 1.5 * scale)
    geo = 0.0 if rng.random() < 0.6 else logu(0.10 * scale, 1.0 * scale)
    gas = 0.0 if rng.random() < 0.4 else logu(0.20 * scale, 1.5 * scale)
    li_p = 0.0 if rng.random() < 0.3 else logu(0.10 * scale, 2.0 * scale)
    li_e = li_p * rng.uniform(0.5, 8.0) if li_p > 0.0 else 0.0
    fe_p = 0.0 if rng.random() < 0.5 else logu(0.10 * scale, 1.5 * scale)
    fe_e = fe_p * rng.uniform(10.0, 200.0) if fe_p > 0.0 else 0.0
    return {
        "pv": pv, "wind": wind, "nuclear": nuclear, "geo": geo, "gas": gas,
        "li_p": li_p, "li_e": li_e, "fe_p": fe_p, "fe_e": fe_e,
    }


def _normalise_caps(caps):
    out = {key: max(0.0, float(caps.get(key, 0.0))) for key in CAP_KEYS}
    # Niekompletna para moc–energia nie ma sensu jako punkt startowy.
    # _neighbors celowo tworzy pełną parę przy dodawaniu magazynu.
    for power, energy in (("li_p", "li_e"), ("fe_p", "fe_e")):
        if (out[power] <= 1e-9) != (out[energy] <= 1e-9):
            out[power] = 0.0
            out[energy] = 0.0
    return out


def _neighbors(caps, load_mw):
    """Sąsiedzi mnożeniowi i addytywni, także dla zerowych mocy."""
    candidates = []
    for key in CAP_KEYS:
        base = caps.get(key, 0.0)
        if key in ("li_e", "fe_e"):
            step = max(0.25 * load_mw, 10.0)
        else:
            step = max(0.05 * load_mw, 1.0)
        values = [base * factor for factor in (0.0, 0.5, 0.75, 1.25, 1.5, 2.0)]
        values.extend((max(0.0, base - step), base + step))
        for value in values:
            candidate = dict(caps)
            candidate[key] = value
            # Dodanie magazynu z pary (0, 0) wymaga ustawienia obu pól.
            # Wyłączenie jednego pola wyłącza cały magazyn.
            for power, energy, duration in (
                ("li_p", "li_e", 4.0), ("fe_p", "fe_e", 100.0)
            ):
                if key not in (power, energy):
                    continue
                other = energy if key == power else power
                if value <= 1e-9:
                    candidate[power] = 0.0
                    candidate[energy] = 0.0
                elif candidate.get(other, 0.0) <= 1e-9:
                    if key == power:
                        candidate[energy] = value * duration
                    else:
                        candidate[power] = value / duration
            candidate = _normalise_caps(candidate)
            if candidate not in candidates:
                candidates.append(candidate)
    return candidates


def _coordinate_descent(
    profiles,
    start_caps,
    techs,
    params,
    eue_target,
    co2_limit,
    backend,
    workers,
    passes=3,
):
    start_caps = _normalise_caps(start_caps)
    initial = evaluate_batch(profiles, [start_caps], techs, params, backend, workers)[0]
    if not _feasible(initial, eue_target, co2_limit):
        return None
    best = initial
    load_mwh = sum(profiles["load_mw"])
    load_mw = profiles.get("load_mw_base", load_mwh / max(1, len(profiles["load_mw"])))
    for _ in range(passes):
        neighbors = _neighbors(best["caps"], load_mw)
        results = evaluate_batch(profiles, neighbors, techs, params, backend, workers)
        feasible = [r for r in results if _feasible(r, eue_target, co2_limit)]
        if not feasible:
            break
        candidate = min(feasible, key=_objective)
        if _objective(candidate) >= _objective(best) - 1e-6:
            break
        best = candidate
    return best


def search(
    profiles,
    techs,
    params=None,
    samples=256,
    seed=123,
    eue_target=0.001,
    co2_limit=None,
    seeds=None,
    backend="auto",
    workers=None,
    passes=3,
):
    """Zwraca (najlepszy wynik albo None, lista zdatnych wyników)."""
    params = params or {}
    rng = random.Random(seed)
    load_mw = profiles.get(
        "load_mw_base", sum(profiles["load_mw"]) / max(1, len(profiles["load_mw"]))
    )
    candidates = [_sample_caps(rng, load_mw) for _ in range(max(0, samples))]
    if seeds is None:
        # Scenariusze są dobrymi punktami startowymi, zwłaszcza gazowym.
        from .scenarios import SCENARIOS

        seeds = [scenario["caps"] for scenario in SCENARIOS.values()]
    candidates.extend(_normalise_caps(caps) for caps in seeds)
    candidates = [_normalise_caps(caps) for caps in candidates]

    results = []
    # Duże partie ograniczają koszt uruchamiania procesów w fallbacku.
    for start in range(0, len(candidates), 256):
        results.extend(evaluate_batch(
            profiles, candidates[start:start + 256], techs, params, backend, workers
        ))
    feasible = [r for r in results if _feasible(r, eue_target, co2_limit)]
    feasible.sort(key=_objective)
    if not feasible:
        return None, []

    starts = [r["caps"] for r in feasible[:4]]
    best = None
    for start in starts:
        candidate = _coordinate_descent(
            profiles, start, techs, params, eue_target, co2_limit,
            backend, workers, passes=passes,
        )
        if candidate is not None and (best is None or _objective(candidate) < _objective(best)):
            best = candidate
    if best is None:
        best = feasible[0]

    # Referencyjny przelicznik Python daje pełny sim i breakdown kosztów.
    best = evaluate(profiles, best["caps"], techs, params)
    return best, feasible


def summarize(res):
    if res is None:
        return "brak zdatnego"
    return {
        "lcoe": res["lcoe_usd_mwh"],
        "objective": res["objective_usd"],
        "eue_frac": res["eue_frac"],
        "co2": res["co2_g_kwh"],
        "curtail": res["curtail_mwh"],
        "caps": res["caps"],
        "gen": res["sim"]["gen"],
        "cycles": {
            "liion": res["sim"]["storage"]["liion"]["cycles"],
            "ironair": res["sim"]["storage"]["ironair"]["cycles"],
        },
    }
