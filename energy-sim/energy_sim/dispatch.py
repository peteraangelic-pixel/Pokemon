"""Godzinowa dyspozycja mocy dla jednej mieszanki technologii.

Reguła jest jawna: dostępne OZE i praca podstawowa obsługują obciążenie;
nadwyżka ładuje Li-ion, potem żelazo-powietrzny; deficyt jest pokrywany
rozładowaniem Li-ion, potem żelazo-powietrzny, gazem i dopiero EUE.
SOC jest energią wewnętrzną magazynu [MWh], a przepływy ładowania/rozładowania
są mierzone po stronie AC. Dla cyklicznego roku wykonuje się kilka przebiegów
rozruchowych i raportuje ostatni.
"""
from __future__ import annotations

import math

_EPS = 1e-9


def _storage_split(eff: float):
    if eff <= 0.0:
        return 0.0, 0.0
    e = math.sqrt(eff)
    return e, e


def _charge(soc, energy, power, surplus, eta):
    if energy <= 0.0 or power <= 0.0 or surplus <= 0.0 or eta <= 0.0:
        return soc, 0.0
    room = max(0.0, (energy - soc) / eta)
    amount = min(power, surplus, room)
    if amount <= 0.0:
        return soc, 0.0
    return soc + amount * eta, amount


def _discharge(soc, power, deficit, eta):
    if power <= 0.0 or deficit <= 0.0 or eta <= 0.0 or soc <= 0.0:
        return soc, 0.0
    amount = min(power, deficit, max(0.0, soc * eta))
    if amount <= 0.0:
        return soc, 0.0
    return soc - amount / eta, amount


def _run_year(profiles, caps, techs, initial_li, initial_fe, trace=False):
    solar = profiles["solar"]
    wind = profiles["wind"]
    load = profiles["load_mw"]
    n = len(load)
    if len(solar) != n or len(wind) != n or n == 0:
        raise ValueError("profiles must have the same non-zero length")

    pv = max(0.0, caps.get("pv", 0.0))
    wd = max(0.0, caps.get("wind", 0.0))
    nuc_cap = max(0.0, caps.get("nuclear", 0.0))
    geo_cap = max(0.0, caps.get("geo", 0.0))
    gas_cap = max(0.0, caps.get("gas", 0.0))
    li_p = max(0.0, caps.get("li_p", 0.0))
    li_e = max(0.0, caps.get("li_e", 0.0))
    fe_p = max(0.0, caps.get("fe_p", 0.0))
    fe_e = max(0.0, caps.get("fe_e", 0.0))

    li_ec, li_ed = _storage_split(techs["liion"].eff)
    fe_ec, fe_ed = _storage_split(techs["ironair"].eff)
    nuc = nuc_cap * techs["nuclear"].availability
    geo = geo_cap * techs["geo"].availability
    li_soc = min(li_e, max(0.0, initial_li))
    fe_soc = min(fe_e, max(0.0, initial_fe))

    gen = {k: 0.0 for k in ("pv", "wind", "nuclear", "geo", "gas")}
    curtail = unserved = 0.0
    li_in = li_out = fe_in = fe_out = 0.0
    gas_hours = deficit_hours = 0

    tr = None
    if trace:
        tr = {
            key: []
            for key in (
                "t", "load", "available", "pv", "wind", "nuclear", "geo", "gas",
                "li_soc", "fe_soc", "li_charge", "li_discharge", "fe_charge",
                "fe_discharge", "curtail", "unserved",
            )
        }

    for t in range(n):
        g_pv = pv * solar[t]
        g_wind = wd * wind[t]
        ld = load[t]
        available = g_pv + g_wind + nuc + geo
        gen["pv"] += g_pv
        gen["wind"] += g_wind
        gen["nuclear"] += nuc
        gen["geo"] += geo
        li_charge = li_discharge = fe_charge = fe_discharge = 0.0
        curt = uns = 0.0
        gas_out = 0.0

        if available >= ld:
            surplus = available - ld
            li_soc, li_charge = _charge(li_soc, li_e, li_p, surplus, li_ec)
            surplus -= li_charge
            li_in += li_charge
            fe_soc, fe_charge = _charge(fe_soc, fe_e, fe_p, surplus, fe_ec)
            surplus -= fe_charge
            fe_in += fe_charge
            curt = max(0.0, surplus)
            curtail += curt
        else:
            deficit = ld - available
            li_soc, li_discharge = _discharge(li_soc, li_p, deficit, li_ed)
            deficit -= li_discharge
            li_out += li_discharge
            fe_soc, fe_discharge = _discharge(fe_soc, fe_p, deficit, fe_ed)
            deficit -= fe_discharge
            fe_out += fe_discharge
            gas_out = min(gas_cap, max(0.0, deficit))
            deficit -= gas_out
            gen["gas"] += gas_out
            if gas_out > _EPS:
                gas_hours += 1
            uns = max(0.0, deficit)
            if uns > _EPS:
                unserved += uns
                deficit_hours += 1

        if tr is not None:
            values = (
                t, ld, available, g_pv, g_wind, nuc, geo, gas_out, li_soc, fe_soc,
                li_charge, li_discharge, fe_charge, fe_discharge, curt, uns,
            )
            for key, value in zip(tr.keys(), values):
                tr[key].append(value)

    load_mwh = sum(load)
    return {
        "gen": gen,
        "load_mwh": load_mwh,
        "curtail_mwh": curtail,
        "unserved_mwh": unserved,
        "eue_frac": unserved / load_mwh if load_mwh > 0.0 else 1.0,
        "deficit_hours": deficit_hours,
        "gas_hours": gas_hours,
        "storage": {
            "liion": {
                "in_mwh": li_in,
                "out_mwh": li_out,
                "cycles": 0.0,
            },
            "ironair": {
                "in_mwh": fe_in,
                "out_mwh": fe_out,
                "cycles": 0.0,
            },
        },
        "end_soc_li": li_soc,
        "end_soc_fe": fe_soc,
        "initial_soc_li": initial_li,
        "initial_soc_fe": initial_fe,
        "trace": tr,
    }


def simulate(profiles, caps, techs, params=None, trace=False):
    """Symulacja roku; domyślnie 3 przebiegi dla cyklicznego stanu SOC."""
    params = params or {}
    li_e = max(0.0, caps.get("li_e", 0.0))
    fe_e = max(0.0, caps.get("fe_e", 0.0))
    initial_fraction = min(1.0, max(0.0, params.get("initial_soc_fraction", 0.5)))
    cyclic = params.get("cyclic", True)
    passes = max(1, int(params.get("cyclic_passes", 3 if cyclic else 1)))
    li_soc = initial_fraction * li_e
    fe_soc = initial_fraction * fe_e
    result = None
    for pass_index in range(passes):
        result = _run_year(
            profiles,
            caps,
            techs,
            li_soc,
            fe_soc,
            trace=trace and pass_index == passes - 1,
        )
        li_soc = result["end_soc_li"]
        fe_soc = result["end_soc_fe"]

    result["passes"] = passes
    result["cyclic"] = bool(cyclic)
    for key, energy in (("liion", li_e), ("ironair", fe_e)):
        result["storage"][key]["cycles"] = (
            result["storage"][key]["out_mwh"] / energy if energy > 0.0 else 0.0
        )
    return result
