"""Deterministyczny, równoległy algorytm ewolucyjny dla architektur energii.

Genom zawiera moce oraz czasy trwania magazynów. Każde pokolenie jest oceniane
jedną partią przez Rust/Rayon albo Python/multiprocessing. Elita przechodzi
bez zmian, a potomstwo powstaje przez krzyżowanie i mutacje o malejącej skali.
To heurystyka screeningowa, nie dowód globalnego optimum.
"""
from __future__ import annotations

import csv
import json
import math
import random
from dataclasses import dataclass

from .optimize import CAP_KEYS, _feasible, _objective, evaluate
from .parallel import evaluate_batch

GENERATION_KEYS = ("pv", "wind", "nuclear", "geo", "gas")
POWER_KEYS = ("li_p", "fe_p")
DURATION_KEYS = ("li_duration_h", "fe_duration_h")
GENES = GENERATION_KEYS + POWER_KEYS + DURATION_KEYS


@dataclass
class EvolutionRun:
    best: dict | None
    history: list[dict]
    top: list[dict]
    evaluations: int


def _bounds(load_mw):
    scale = max(1.0, float(load_mw))
    return {
        "pv": (0.0, 8.0 * scale),
        "wind": (0.0, 8.0 * scale),
        "nuclear": (0.0, 2.0 * scale),
        "geo": (0.0, 1.5 * scale),
        "gas": (0.0, 2.0 * scale),
        "li_p": (0.0, 3.0 * scale),
        "fe_p": (0.0, 3.0 * scale),
        "li_duration_h": (0.5, 8.0),
        "fe_duration_h": (10.0, 200.0),
    }


def _clamp(value, bounds):
    lo, hi = bounds
    if not math.isfinite(value):
        return lo
    return min(hi, max(lo, value))


def caps_to_genome(caps, load_mw):
    bounds = _bounds(load_mw)
    genome = {key: _clamp(float(caps.get(key, 0.0)), bounds[key])
              for key in GENERATION_KEYS + POWER_KEYS}
    li_power = genome["li_p"]
    fe_power = genome["fe_p"]
    li_duration = float(caps.get("li_e", 0.0)) / li_power if li_power > 0.0 else 4.0
    fe_duration = float(caps.get("fe_e", 0.0)) / fe_power if fe_power > 0.0 else 100.0
    genome["li_duration_h"] = _clamp(li_duration, bounds["li_duration_h"])
    genome["fe_duration_h"] = _clamp(fe_duration, bounds["fe_duration_h"])
    return genome


def genome_to_caps(genome):
    caps = {key: max(0.0, float(genome.get(key, 0.0)))
            for key in GENERATION_KEYS + POWER_KEYS}
    caps["li_e"] = caps["li_p"] * max(0.0, float(genome["li_duration_h"]))
    caps["fe_e"] = caps["fe_p"] * max(0.0, float(genome["fe_duration_h"]))
    return {key: caps.get(key, 0.0) for key in CAP_KEYS}


def _log_uniform(rng, lo, hi):
    lo = max(1e-6, lo)
    hi = max(lo * 1.0001, hi)
    return math.exp(rng.uniform(math.log(lo), math.log(hi)))


def _random_genome(rng, bounds):
    scale = max(1.0, bounds["pv"][1] / 8.0)
    genome = {}
    for key in GENERATION_KEYS:
        if rng.random() < 0.35:
            genome[key] = 0.0
        else:
            genome[key] = _log_uniform(rng, 0.05 * scale, bounds[key][1])
    for key in POWER_KEYS:
        if rng.random() < 0.45:
            genome[key] = 0.0
        else:
            genome[key] = _log_uniform(rng, 0.05 * scale, bounds[key][1])
    for key in DURATION_KEYS:
        lo, hi = bounds[key]
        genome[key] = rng.uniform(lo, hi)
    return genome


def _repair(genome, bounds):
    return {key: _clamp(float(genome.get(key, bounds[key][0])), bounds[key])
            for key in GENES}


def _mutate(parent, rng, bounds, sigma):
    child = dict(parent)
    for key in GENES:
        if rng.random() > 0.72:
            continue
        lo, hi = bounds[key]
        if rng.random() < 0.08:
            # immigrants zapobiegają całkowitemu zamknięciu populacji
            if key in DURATION_KEYS:
                child[key] = rng.uniform(lo, hi)
            elif child[key] <= 0.0:
                child[key] = _log_uniform(rng, max(1e-6, (hi - lo) * 0.01), hi)
            else:
                child[key] = rng.uniform(lo, hi)
        else:
            child[key] += rng.gauss(0.0, max(1e-9, (hi - lo) * sigma))
        child[key] = _clamp(child[key], bounds[key])
    return _repair(child, bounds)


def _crossover(first, second, rng, bounds):
    child = {key: first[key] if rng.random() < 0.5 else second[key] for key in GENES}
    return _repair(child, bounds)


def _violation(result, eue_target, co2_limit):
    eue_excess = max(0.0, result["eue_frac"] - eue_target) / max(eue_target, 1e-6)
    if co2_limit is None:
        co2_excess = 0.0
    else:
        co2_excess = max(0.0, result["co2_g_kwh"] - co2_limit) / max(co2_limit, 1.0)
    return eue_excess + co2_excess


def _rank_key(result, eue_target, co2_limit):
    feasible = _feasible(result, eue_target, co2_limit)
    return (0 if feasible else 1, _violation(result, eue_target, co2_limit), _objective(result))


def _caps_key(result):
    return tuple(round(float(result["caps"].get(key, 0.0)), 6) for key in CAP_KEYS)


def _history_row(generation, results, eue_target, co2_limit):
    ranked = sorted(results, key=lambda r: _rank_key(r, eue_target, co2_limit))
    best = ranked[0]
    feasible = [r for r in results if _feasible(r, eue_target, co2_limit)]
    best_feasible = min(feasible, key=_objective) if feasible else None
    return {
        "generation": generation,
        "evaluated": len(results),
        "feasible_count": len(feasible),
        "best_objective_usd": best["objective_usd"],
        "best_lcoe_usd_mwh": best["lcoe_usd_mwh"],
        "best_eue_frac": best["eue_frac"],
        "best_co2_g_kwh": best["co2_g_kwh"],
        "best_caps": json.dumps(best["caps"], sort_keys=True),
        "best_feasible_objective_usd": best_feasible["objective_usd"] if best_feasible else None,
        "best_feasible_lcoe_usd_mwh": best_feasible["lcoe_usd_mwh"] if best_feasible else None,
    }


def evolve(
    profiles,
    techs,
    params=None,
    *,
    population=48,
    generations=6,
    elite=8,
    seed=123,
    eue_target=0.001,
    co2_limit=None,
    backend="auto",
    workers=None,
    initial_caps=None,
    sigma_start=0.25,
    sigma_end=0.025,
    crossover=True,
):
    """Uruchamia pokolenia i zwraca najlepszy zdatny układ oraz historię."""
    if population < 4 or generations < 1:
        raise ValueError("population must be >=4 and generations >=1")
    elite = max(1, min(int(elite), population - 1))
    params = params or {}
    load_mw = profiles.get(
        "load_mw_base", sum(profiles["load_mw"]) / max(1, len(profiles["load_mw"]))
    )
    bounds = _bounds(load_mw)
    rng = random.Random(seed)

    if initial_caps is None:
        from .scenarios import SCENARIOS

        initial_caps = [scenario["caps"] for scenario in SCENARIOS.values()]
    elif isinstance(initial_caps, dict):
        initial_caps = [initial_caps]
    seed_genomes = [caps_to_genome(caps, load_mw) for caps in initial_caps]
    seed_genomes = seed_genomes[:population]
    genomes = list(seed_genomes)
    while len(genomes) < population:
        genomes.append(_random_genome(rng, bounds))

    history = []
    all_results = []
    best_feasible = None
    evaluations = 0
    for generation in range(generations):
        caps_list = [genome_to_caps(genome) for genome in genomes]
        results = evaluate_batch(
            profiles, caps_list, techs, params, backend=backend, workers=workers
        )
        evaluations += len(results)
        all_results.extend(results)
        for result in results:
            if _feasible(result, eue_target, co2_limit) and (
                best_feasible is None or _objective(result) < _objective(best_feasible)
            ):
                best_feasible = result
        history.append(_history_row(generation, results, eue_target, co2_limit))
        if generation == generations - 1:
            break

        ranked = sorted(results, key=lambda r: _rank_key(r, eue_target, co2_limit))
        parents = [caps_to_genome(result["caps"], load_mw) for result in ranked[:elite]]
        fraction = generation / max(1, generations - 1)
        sigma = sigma_start + (sigma_end - sigma_start) * fraction
        next_genomes = [dict(parent) for parent in parents]
        while len(next_genomes) < population:
            if rng.random() < 0.06:
                child = _random_genome(rng, bounds)
            else:
                first = rng.choice(parents)
                second = rng.choice(parents)
                if crossover and rng.random() < 0.65:
                    child = _crossover(first, second, rng, bounds)
                else:
                    child = dict(first)
                child = _mutate(child, rng, bounds, sigma)
            next_genomes.append(child)
        genomes = next_genomes

    # Najpierw zdatne, potem naruszenie ograniczeń i koszt; bez duplikatów genomicznych.
    all_results.sort(key=lambda r: _rank_key(r, eue_target, co2_limit))
    top = []
    seen = set()
    for result in all_results:
        key = _caps_key(result)
        if key in seen:
            continue
        seen.add(key)
        top.append(result)
        if len(top) >= 20:
            break

    # Raport końcowy jest zawsze przeliczany referencyjnym modelem Python.
    best = evaluate(profiles, best_feasible["caps"], techs, params) if best_feasible else None
    return EvolutionRun(best=best, history=history, top=top, evaluations=evaluations)


def write_history_csv(path, run):
    fields = [
        "generation", "evaluated", "feasible_count", "best_objective_usd",
        "best_lcoe_usd_mwh", "best_eue_frac", "best_co2_g_kwh", "best_caps",
        "best_feasible_objective_usd", "best_feasible_lcoe_usd_mwh",
    ]
    with open(path, "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=fields)
        writer.writeheader()
        writer.writerows(run.history)


def write_top_csv(path, run):
    fields = [
        "rank", "objective_usd", "lcoe_usd_mwh", "eue_frac", "co2_g_kwh",
        "curtail_mwh", "unserved_mwh", "caps",
    ]
    with open(path, "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=fields)
        writer.writeheader()
        for rank, result in enumerate(run.top, start=1):
            writer.writerow({
                "rank": rank,
                "objective_usd": result["objective_usd"],
                "lcoe_usd_mwh": result["lcoe_usd_mwh"],
                "eue_frac": result["eue_frac"],
                "co2_g_kwh": result["co2_g_kwh"],
                "curtail_mwh": result["curtail_mwh"],
                "unserved_mwh": result["unserved_mwh"],
                "caps": json.dumps(result["caps"], sort_keys=True),
            })
