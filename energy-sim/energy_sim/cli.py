"""Interfejs wiersza poleceń energy-sim."""
from __future__ import annotations

import argparse
import dataclasses
import datetime
import csv
import json
import os

from . import __version__
from . import ffi
from .dispatch import simulate
from .evolution import evolve, write_history_csv, write_top_csv
from .optimize import evaluate, search
from .parallel import evaluate_batch
from .profiles import make_profiles
from .report import build_report
from .scenarios import SCENARIOS
from .techs import TECHS

DEFAULT_OUT = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "results"
)
CONSTRAINTS = (("no-CO2-limit", None), ("CO2<=50", 50.0), ("CO2<=20", 20.0))


def _profiles(load_mw, solar_cf=0.20, wind_cf=0.35, lat_deg=35.0, seed=1):
    return make_profiles(
        load_mw=load_mw, solar_cf=solar_cf, wind_cf=wind_cf,
        lat_deg=lat_deg, seed=seed,
    )


def _params():
    return {"wacc": 0.07, "unserved_usd_mwh": 1000.0}


def _safe_label(label):
    return label.replace("=", "_").replace("<", "_")


def run_scenarios(profiles, params, backend="auto", workers=None):
    keys = list(SCENARIOS)
    results = evaluate_batch(
        profiles, [SCENARIOS[key]["caps"] for key in keys], TECHS, params,
        backend=backend, workers=workers,
    )
    return [(key, SCENARIOS[key], result) for key, result in zip(keys, results)]


def run_optimize(profiles, params, samples, seed, backend="auto", workers=None,
                 population=48, generations=6, elite=8, evolution_runs=None):
    """Ewolucyjny search dla każdego progu CO2; samples służy wrażliwości."""
    best = {}
    for label, co2 in CONSTRAINTS:
        run = evolve(
            profiles, TECHS, params, population=population, generations=generations,
            elite=elite, seed=seed, eue_target=0.001, co2_limit=co2,
            backend=backend, workers=workers,
        )
        best[label] = run.best
        if evolution_runs is not None:
            evolution_runs[label] = run
    return best


def run_sensitivity(profiles, params, samples, seed, base_caps=None,
                    backend="auto", workers=None):
    """Wrażliwość na CF, paliwo i WACC; startuje z najlepszego znalezionego układu."""
    cases = (
        ("solar CF", "0.15", {"solar_cf": 0.15}),
        ("solar CF", "0.25", {"solar_cf": 0.25}),
        ("wind CF", "0.25", {"wind_cf": 0.25}),
        ("wind CF", "0.45", {"wind_cf": 0.45}),
        ("gas fuel", "15 $/MWh", {"gas_fuel": 15.0}),
        ("gas fuel", "40 $/MWh", {"gas_fuel": 40.0}),
        ("WACC", "5%", {"wacc": 0.05}),
        ("WACC", "9%", {"wacc": 0.09}),
    )
    rows = []
    for label, value, override in cases:
        params_case = dict(params)
        techs = TECHS
        profiles_case = profiles
        seeds = [base_caps] if base_caps else None
        if "solar_cf" in override or "wind_cf" in override:
            profiles_case = _profiles(
                profiles["load_mw_base"],
                override.get("solar_cf", 0.20),
                override.get("wind_cf", 0.35),
                seed=seed,
            )
        if "gas_fuel" in override:
            techs = dict(TECHS)
            techs["gas"] = dataclasses.replace(
                TECHS["gas"], fuel_mwh=override["gas_fuel"]
            )
        if "wacc" in override:
            params_case["wacc"] = override["wacc"]
        result, _ = search(
            profiles_case, techs, params_case,
            samples=max(32, samples // 4), seed=seed, eue_target=0.001,
            co2_limit=50.0, seeds=seeds, backend=backend, workers=workers,
            passes=1,
        )
        rows.append((label, value, result))
    return rows


def write_trace_csv(path, sim):
    trace = sim.get("trace")
    if not trace:
        raise ValueError("trace is empty; call simulate(..., trace=True)")
    columns = [
        "t", "load", "available", "pv", "wind", "nuclear", "geo", "gas",
        "li_soc", "fe_soc", "li_charge", "li_discharge", "fe_charge",
        "fe_discharge", "curtail", "unserved",
    ]
    with open(path, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(columns)
        for i in range(len(trace["t"])):
            writer.writerow([trace[column][i] for column in columns])


def write_scenarios_csv(path, scenario_results):
    with open(path, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow([
            "key", "name", "lcoe_usd_mwh", "objective_usd", "eue_frac",
            "co2_g_kwh", "curtail_mwh", "unserved_mwh", "caps",
        ])
        for key, scenario, result in scenario_results:
            writer.writerow([
                key, scenario["name"], f"{result['lcoe_usd_mwh']:.6f}",
                f"{result['objective_usd']:.3f}", f"{result['eue_frac']:.8f}",
                f"{result['co2_g_kwh']:.4f}", f"{result['curtail_mwh']:.3f}",
                f"{result['unserved_mwh']:.3f}", json.dumps(result["caps"]),
            ])


def _jsonify_res(result):
    if result is None:
        return None
    return {
        "annual_cost_usd": result["annual_cost_usd"],
        "unserved_cost_usd": result["unserved_cost_usd"],
        "objective_usd": result["objective_usd"],
        "total_usd": result["total_usd"],
        "lcoe_usd_mwh": result["lcoe_usd_mwh"],
        "system_cost_usd_mwh": result["system_cost_usd_mwh"],
        "eue_frac": result["eue_frac"],
        "co2_g_kwh": result["co2_g_kwh"],
        "curtail_mwh": result["curtail_mwh"],
        "unserved_mwh": result["unserved_mwh"],
        "materials_t": result["materials_t"],
        "land_km2": result["land_km2"],
        "caps": result["caps"],
        "gen": result["sim"]["gen"],
        "cycles": {
            "liion": result["sim"]["storage"]["liion"]["cycles"],
            "ironair": result["sim"]["storage"]["ironair"]["cycles"],
        },
        "backend": result.get("backend", "unknown"),
    }


def run_all(out_dir=DEFAULT_OUT, samples=128, seed=1, load_mw=100.0,
            backend="auto", workers=None, verbose=True, population=48,
            generations=6, elite=8):
    os.makedirs(out_dir, exist_ok=True)
    params = _params()
    profiles = _profiles(load_mw, seed=seed)
    if verbose:
        print(f"[1/5] scenariusze (backend={backend})…")
    scenarios = run_scenarios(profiles, params, backend, workers)
    write_scenarios_csv(os.path.join(out_dir, "scenarios.csv"), scenarios)

    if verbose:
        print("[2/5] ewolucyjna optymalizacja: bez limitu CO2, CO2<=50, CO2<=20…")
    evolution_runs = {}
    best = run_optimize(
        profiles, params, samples, seed, backend, workers,
        population=population, generations=generations, elite=elite,
        evolution_runs=evolution_runs,
    )
    evolution_metadata = {}
    for label, run in evolution_runs.items():
        safe_label = _safe_label(label)
        history_name = f"evolution_{safe_label}_history.csv"
        top_name = f"evolution_{safe_label}_top.csv"
        json_name = f"evolution_{safe_label}.json"
        write_history_csv(os.path.join(out_dir, history_name), run)
        write_top_csv(os.path.join(out_dir, top_name), run)
        with open(os.path.join(out_dir, json_name), "w") as handle:
            json.dump({
                "evaluations": run.evaluations,
                "history": run.history,
                "top": [_jsonify_res(result) for result in run.top],
            }, handle, indent=2, ensure_ascii=False)
        evolution_metadata[label] = {
            "evaluations": run.evaluations,
            "generations": len(run.history),
            "history_file": history_name,
            "top_file": top_name,
            "json_file": json_name,
        }
    base_caps = best.get("CO2<=50")
    base_caps = base_caps["caps"] if base_caps else None

    if verbose:
        print("[3/5] wrażliwość…")
    sensitivity = run_sensitivity(
        profiles, params, samples, seed, base_caps=base_caps,
        backend=backend, workers=workers,
    )

    if verbose:
        print("[4/5] trace Bloku Bazowego AI…")
    flagship_caps = dict(SCENARIOS["blok_ai"]["caps"])
    flagship_sim = simulate(profiles, flagship_caps, TECHS, params, trace=True)
    write_trace_csv(os.path.join(out_dir, "trace_blok_ai.csv"), flagship_sim)

    if verbose:
        print("[5/5] raport i summary…")
    flagship = evaluate(profiles, flagship_caps, TECHS, params)
    data = {
        "date": datetime.date.today().isoformat(),
        "version": __version__,
        "load_mw": load_mw,
        "backend_requested": backend,
        "backend_available": ffi.backend_name(),
        "workers": workers,
        "population": population,
        "generations": generations,
        "elite": elite,
        "evolution": evolution_metadata,
        "scenarios": [(key, scenario, _jsonify_res(result))
                      for key, scenario, result in scenarios],
        "best": {key: _jsonify_res(result) for key, result in best.items()},
        "sensitivity": [(label, value, _jsonify_res(result))
                        for label, value, result in sensitivity],
        "flagship": _jsonify_res(flagship),
    }
    with open(os.path.join(out_dir, "summary.json"), "w") as handle:
        json.dump(data, handle, indent=2, ensure_ascii=False)
    for language in ("pl", "en"):
        with open(os.path.join(out_dir, f"raport-{language}.md"), "w") as handle:
            handle.write(build_report(language, data))
    if verbose:
        print_summary(scenarios, best)
    return data


def print_summary(scenarios, best):
    print("\n=== Scenariusze ===")
    for _, scenario, result in scenarios:
        print(
            f"{scenario['name']:<36} LCOE {result['lcoe_usd_mwh']:8.2f} $/MWh  "
            f"EUE {result['eue_frac'] * 100:7.3f}%  "
            f"CO2 {result['co2_g_kwh']:6.1f} g/kWh"
        )
    print("\n=== Najlepszy znaleziony układ ===")
    for label, result in best.items():
        if result is None:
            print(f"{label:<16} brak zdatnego")
        else:
            print(
                f"{label:<16} LCOE {result['lcoe_usd_mwh']:8.2f} $/MWh  "
                f"EUE {result['eue_frac'] * 100:7.3f}%  "
                f"CO2 {result['co2_g_kwh']:6.1f} g/kWh"
            )


def _add_common_options(parser, suppress_defaults=False):
    def default(value):
        return argparse.SUPPRESS if suppress_defaults else value

    parser.add_argument("--out", default=default(DEFAULT_OUT))
    parser.add_argument("--samples", type=int, default=default(128))
    parser.add_argument("--seed", type=int, default=default(1))
    parser.add_argument("--load-mw", type=float, default=default(100.0))
    parser.add_argument(
        "--backend", choices=("auto", "ffi", "python"), default=default("auto")
    )
    parser.add_argument("--workers", type=int, default=default(None))
    parser.add_argument("--population", type=int, default=default(48))
    parser.add_argument("--generations", type=int, default=default(6))
    parser.add_argument("--elite", type=int, default=default(8))


def _parser():
    parser = argparse.ArgumentParser(
        prog="energy-sim", description="Godzinowy model zasilania centrum AI 24/7"
    )
    _add_common_options(parser)
    subparsers = parser.add_subparsers(dest="cmd", required=True)
    for command in ("demo", "scenarios", "optimize", "sensitivity", "report", "all"):
        subparser = subparsers.add_parser(command)
        # Opcje działają zarówno przed, jak i po nazwie podkomendy.
        _add_common_options(subparser, suppress_defaults=True)
    return parser


def main(argv=None):
    args = _parser().parse_args(argv)
    params = _params()
    profiles = _profiles(args.load_mw, seed=args.seed)
    if args.cmd == "demo":
        print_summary(run_scenarios(profiles, params, args.backend, args.workers), {})
        return 0
    if args.cmd == "scenarios":
        scenarios = run_scenarios(profiles, params, args.backend, args.workers)
        os.makedirs(args.out, exist_ok=True)
        write_scenarios_csv(os.path.join(args.out, "scenarios.csv"), scenarios)
        print_summary(scenarios, {})
        return 0
    if args.cmd == "optimize":
        best = run_optimize(
            profiles, params, args.samples, args.seed, args.backend, args.workers,
            population=args.population, generations=args.generations, elite=args.elite,
        )
        print_summary([], best)
        return 0
    if args.cmd == "sensitivity":
        rows = run_sensitivity(
            profiles, params, args.samples, args.seed,
            backend=args.backend, workers=args.workers,
        )
        for label, value, result in rows:
            detail = "brak" if result is None else (
                f"LCOE {result['lcoe_usd_mwh']:.2f} $/MWh  "
                f"EUE {result['eue_frac'] * 100:.3f}%"
            )
            print(f"{label:<10} {value:<12} {detail}")
        return 0
    if args.cmd in ("report", "all"):
        run_all(
            args.out, args.samples, args.seed, args.load_mw,
            args.backend, args.workers, population=args.population,
            generations=args.generations, elite=args.elite,
        )
        print(f"wyniki: {args.out}")
        return 0
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
