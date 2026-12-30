#!/usr/bin/env python3
"""Independent stdlib reference for the mixed-element hypothesis screen.

This is a stoichiometric/thermochemical screening model, not an experimental
procedure or a claim that every generated reaction is chemically feasible.
"""
from __future__ import annotations

import csv
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "candidate_data" / "species.csv"
OUT = ROOT / "results"
ELEMENTS = ["H", "C", "N", "O", "Mg", "Al", "Si", "S", "Ca", "Fe", "Zn", "Li", "B"]
FUEL_KEYS = ["H2", "C", "N2", "Mg", "Al", "Si", "S", "Ca", "Fe", "Zn", "Li", "B"]
PRODUCT_KEYS = ["H2O_g", "CO2", "MgO", "Al2O3", "SiO2", "ZnO", "CaO", "Fe2O3", "Li2O", "B2O3", "SO2", "SO3"]
BENCHMARK_REACTIONS = [
    ({"H2": 2, "O2": 1}, {"H2O_g": 2}),
    ({"CH4": 1, "O2": 2}, {"CO2": 1, "H2O_g": 2}),
    ({"CO": 2, "O2": 1}, {"CO2": 2}),
    ({"Zn": 2, "O2": 1}, {"ZnO": 2}),
]
HEADER = "candidate,equation,target_mw,temperature_k,pressure_bar,external_power_mw,delta_h_release_kj_mol,energy_density_kwh_kg,electric_efficiency,chemical_input_mw,total_input_mw,overall_efficiency,fuel_kg_h,co2_kg_h,water_kg_h,toxic_product_kg_h,toxic,hazard"
SUMMARY_HEADER = "candidate,equation,delta_h_release_kj_mol,energy_density_kwh_kg,electric_efficiency,fuel_kg_h_at_1mw,co2_kg_h_at_1mw,water_kg_h_at_1mw,toxic_product_kg_h_at_1mw,toxic,hazard"


def read_catalog():
    with CATALOG.open(newline="") as handle:
        rows = list(csv.DictReader(handle))
    species = []
    for row in rows:
        composition = {}
        for item in row["composition"].split(";"):
            element, count = item.split(":")
            composition[element] = int(count)
        species.append({
            "key": row["key"], "formula": row["formula"],
            "composition": composition,
            "molar_mass": float(row["molar_mass_kg_mol"]),
            "delta_hf": float(row["delta_hf_kj_mol"]),
            "hazard": row["hazard"], "toxic": row["toxic"] == "true",
        })
    return species


def gcd_all(values):
    result = 0
    for value in values:
        result = math.gcd(result, value)
    return result


def equation(reactants, products, species):
    def side(terms):
        return " + ".join(
            (str(coefficient) + " " if coefficient != 1 else "") + species[index]["formula"]
            for index, coefficient in terms
        )
    return side(reactants) + " -> " + side(products)


def balanced(reactants, products, species):
    for element in ELEMENTS:
        left = sum(coefficient * species[index]["composition"].get(element, 0) for index, coefficient in reactants)
        right = sum(coefficient * species[index]["composition"].get(element, 0) for index, coefficient in products)
        if left != right:
            return False
    return True


def normalize(reactants, products):
    divisor = gcd_all([c for _, c in reactants] + [c for _, c in products])
    return ([(i, c // divisor) for i, c in reactants], [(i, c // divisor) for i, c in products])


def canonical_terms(terms, species):
    return tuple(sorted((species[index]["key"], coefficient) for index, coefficient in terms))


def is_benchmark(reactants, products, species):
    left = dict(canonical_terms(reactants, species))
    right = dict(canonical_terms(products, species))
    return any(left == benchmark_left and right == benchmark_right for benchmark_left, benchmark_right in BENCHMARK_REACTIONS)


def make_candidate(reactants, products, species):
    reactants, products = normalize(reactants, products)
    if is_benchmark(reactants, products, species):
        return None
    release = sum(c * species[i]["delta_hf"] for i, c in reactants) - sum(c * species[i]["delta_hf"] for i, c in products)
    if release <= 0:
        return None
    fuel_mass = sum(c * species[i]["molar_mass"] for i, c in reactants if species[i]["key"] != "O2")
    if fuel_mass <= 0:
        return None
    density = release * 1000 / fuel_mass / 3.6e6
    if density <= 0.05:
        return None
    toxic = any(species[i]["toxic"] for i, _ in reactants + products)
    co2 = sum(c * species[i]["molar_mass"] for i, c in products if species[i]["key"] == "CO2")
    water = sum(c * species[i]["molar_mass"] for i, c in products if species[i]["key"] == "H2O_g")
    toxic_product = sum(c * species[i]["molar_mass"] for i, c in products if species[i]["toxic"])
    hazards = sorted(set(species[i]["hazard"] for i, _ in reactants + products if species[i]["hazard"] != "none"))
    return {
        "equation": equation(reactants, products, species),
        "reactants": reactants, "products": products,
        "delta_h_release": release, "fuel_mass": fuel_mass,
        "energy_density": density, "co2": co2, "water": water,
        "toxic_product": toxic_product, "toxic": toxic,
        "hazard": ";".join(hazards) or "none",
    }


def generate(species):
    index_by_key = {s["key"]: i for i, s in enumerate(species)}
    oxygen = index_by_key["O2"]
    fuels = [index_by_key[key] for key in FUEL_KEYS]
    products = [index_by_key[key] for key in PRODUCT_KEYS]
    found = {}

    def add(reactants, products):
        if not balanced(reactants, products, species):
            return
        candidate = make_candidate(reactants, products, species)
        if candidate is None:
            return
        signature = (canonical_terms(candidate["reactants"], species), canonical_terms(candidate["products"], species))
        if signature not in found:
            found[signature] = candidate

    # Two different elemental fuels + oxygen -> two different oxide products.
    for first_fuel, fuel1 in enumerate(fuels):
        for fuel2 in fuels[first_fuel + 1:]:
            for first_product, product1 in enumerate(products):
                for product2 in products[first_product + 1:]:
                    for a in range(1, 4):
                        for b in range(1, 4):
                            for c in range(1, 4):
                                for d in range(1, 4):
                                    for e in range(1, 4):
                                        add([(fuel1, a), (fuel2, b), (oxygen, c)], [(product1, d), (product2, e)])
    candidates = sorted(found.values(), key=lambda candidate: candidate["equation"])
    for index, candidate in enumerate(candidates):
        candidate["key"] = f"candidate_{index:05d}"
    return candidates


def evaluate(candidate, case):
    target, temperature, pressure, external = case
    efficiency = 0.35
    chemical_input = target / efficiency
    reaction_flow = chemical_input * 1.0e6 / (candidate["delta_h_release"] * 1000.0)
    total_input = chemical_input + external
    return {
        "candidate_index": candidate["index"], "target_mw": target,
        "temperature_k": temperature, "pressure_bar": pressure,
        "external_power_mw": external, "chemical_input_mw": chemical_input,
        "total_input_mw": total_input, "overall_efficiency": target / total_input,
        "fuel_kg_h": reaction_flow * candidate["fuel_mass"] * 3600.0,
        "co2_kg_h": reaction_flow * candidate["co2"] * 3600.0,
        "water_kg_h": reaction_flow * candidate["water"] * 3600.0,
        "toxic_product_kg_h": reaction_flow * candidate["toxic_product"] * 3600.0,
    }


def write_outputs(candidates):
    for index, candidate in enumerate(candidates):
        candidate["index"] = index
    rows = []
    for candidate in candidates:
        for target in [0.5, 1.0, 5.0]:
            for temperature in [298.15, 373.15, 573.15, 773.15, 1073.15]:
                for pressure in [1.0, 10.0, 50.0, 100.0]:
                    for external in [0.0, 0.1, 1.0]:
                        rows.append(evaluate(candidate, (target, temperature, pressure, external)))
    with (OUT / "candidate-screen-reference.csv").open("w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(HEADER.split(","))
        for row in rows:
            candidate = candidates[row["candidate_index"]]
            writer.writerow([
                candidate["key"], candidate["equation"], row["target_mw"], row["temperature_k"],
                row["pressure_bar"], row["external_power_mw"], f'{candidate["delta_h_release"]:.9f}',
                f'{candidate["energy_density"]:.9f}', f"{0.35:.9f}", f'{row["chemical_input_mw"]:.9f}',
                f'{row["total_input_mw"]:.9f}', f'{row["overall_efficiency"]:.9f}', f'{row["fuel_kg_h"]:.9f}',
                f'{row["co2_kg_h"]:.9f}', f'{row["water_kg_h"]:.9f}', f'{row["toxic_product_kg_h"]:.9f}',
                str(candidate["toxic"]).lower(), candidate["hazard"],
            ])
    with (OUT / "candidate-screen-reference-summary.csv").open("w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(SUMMARY_HEADER.split(","))
        for candidate in candidates:
            row = next(row for row in rows if row["candidate_index"] == candidate["index"] and row["target_mw"] == 1.0 and row["temperature_k"] == 298.15 and row["pressure_bar"] == 1.0 and row["external_power_mw"] == 0.0)
            writer.writerow([
                candidate["key"], candidate["equation"], f'{candidate["delta_h_release"]:.9f}',
                f'{candidate["energy_density"]:.9f}', f"{0.35:.9f}", f'{row["fuel_kg_h"]:.9f}',
                f'{row["co2_kg_h"]:.9f}', f'{row["water_kg_h"]:.9f}', f'{row["toxic_product_kg_h"]:.9f}',
                str(candidate["toxic"]).lower(), candidate["hazard"],
            ])
    return rows


def main():
    species = read_catalog()
    candidates = generate(species)
    rows = write_outputs(candidates)
    print(f"candidates={len(candidates)} scenarios={len(rows)}")
    for candidate in sorted(candidates, key=lambda item: item["energy_density"], reverse=True)[:10]:
        print(f'{candidate["energy_density"]:9.3f} kWh/kg  toxic={candidate["toxic"]}  {candidate["equation"]}  dH={candidate["delta_h_release"]:.1f}')
    rust_path = OUT / "candidate-screen.csv"
    if rust_path.exists():
        with rust_path.open(newline="") as handle:
            rust_rows = list(csv.DictReader(handle))
        assert len(rust_rows) == len(rows), (len(rust_rows), len(rows))
        for rust, reference in zip(rust_rows, rows):
            candidate = candidates[reference["candidate_index"]]
            assert rust["candidate"] == candidate["key"]
            assert rust["equation"] == candidate["equation"]
            for field in ["target_mw", "temperature_k", "pressure_bar", "external_power_mw", "chemical_input_mw", "total_input_mw", "overall_efficiency", "fuel_kg_h", "co2_kg_h", "water_kg_h", "toxic_product_kg_h"]:
                assert math.isclose(float(rust[field]), float(reference[field]), rel_tol=1e-8, abs_tol=1e-8), (field, rust[field], reference[field])
        print(f"rust_reference_match={len(rows)} rows")


if __name__ == "__main__":
    main()
