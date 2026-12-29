"""Koszt roczny, LCOE, emisja CO2, materiały i teren."""
from __future__ import annotations

from .techs import GENERATION_KEYS, STORAGE_KEYS


def crf(rate: float, years: float) -> float:
    """Współczynnik annuity (kapitalizacja CAPEX)."""
    if years <= 0.0:
        raise ValueError("lifetime must be positive")
    if rate < 0.0:
        raise ValueError("rate must be non-negative")
    if rate == 0.0:
        return 1.0 / years
    factor = (1.0 + rate) ** years
    return rate * factor / (factor - 1.0)


def _gen_cost(key, cap_mw, gen_mwh, rate, techs):
    tech = techs[key]
    cap_kw = cap_mw * 1000.0
    capex = tech.capex_kw * cap_kw * crf(rate, tech.lifetime_yr)
    fixed = tech.fixed_om_kw_yr * cap_kw
    var = tech.var_om_mwh * gen_mwh
    fuel = tech.fuel_mwh * gen_mwh
    return {"capex": capex, "fixed": fixed, "var": var, "fuel": fuel,
            "total": capex + fixed + var + fuel}


def _storage_cost(key, p_mw, e_mwh, out_mwh, rate, techs):
    tech = techs[key]
    capex = (
        tech.capex_kw * p_mw * 1000.0 + tech.capex_kwh * e_mwh * 1000.0
    ) * crf(rate, tech.lifetime_yr)
    fixed = tech.fixed_om_kw_yr * p_mw * 1000.0 + tech.fixed_om_kwh_yr * e_mwh * 1000.0
    var = tech.throughput_var_mwh * out_mwh
    return {"capex": capex, "fixed": fixed, "var": var, "total": capex + fixed + var}


def annual_cost(caps, sim, techs, params=None):
    """Koszt systemu; kara za EUE jest osobnym składnikiem objective."""
    params = params or {}
    rate = params.get("wacc", 0.07)
    penalty = params.get("unserved_usd_mwh", 1000.0)
    parts = {}
    annual = 0.0
    for key in GENERATION_KEYS:
        cap = max(0.0, caps.get(key, 0.0))
        gen = sim["gen"].get(key, 0.0)
        if cap <= 0.0 and gen <= 0.0:
            continue
        part = _gen_cost(key, cap, gen, rate, techs)
        parts[key] = part
        annual += part["total"]
    for key, pkey, ekey in (
        ("liion", "li_p", "li_e"),
        ("ironair", "fe_p", "fe_e"),
    ):
        power = max(0.0, caps.get(pkey, 0.0))
        energy = max(0.0, caps.get(ekey, 0.0))
        if power <= 0.0 and energy <= 0.0:
            continue
        out = sim["storage"][key]["out_mwh"]
        part = _storage_cost(key, power, energy, out, rate, techs)
        parts[key] = part
        annual += part["total"]

    unserved_cost = sim["unserved_mwh"] * penalty
    objective = annual + unserved_cost
    load_mwh = sim["load_mwh"]
    lcoe = annual / load_mwh if load_mwh > 0.0 else float("inf")
    system_cost = objective / load_mwh if load_mwh > 0.0 else float("inf")

    co2_g = 0.0
    for key in GENERATION_KEYS:
        co2_g += sim["gen"].get(key, 0.0) * techs[key].co2_g_kwh
    for key in STORAGE_KEYS:
        co2_g += sim["storage"][key]["out_mwh"] * techs[key].co2_g_kwh
    co2_g_kwh = co2_g / load_mwh if load_mwh > 0.0 else float("inf")

    materials_t = 0.0
    land_km2 = 0.0
    for key in GENERATION_KEYS:
        cap = max(0.0, caps.get(key, 0.0))
        tech = techs[key]
        materials_t += cap * tech.materials_t_mw
        land_km2 += cap * tech.land_km2_mw
    for key, pkey, ekey in (
        ("liion", "li_p", "li_e"),
        ("ironair", "fe_p", "fe_e"),
    ):
        power = max(0.0, caps.get(pkey, 0.0))
        energy = max(0.0, caps.get(ekey, 0.0))
        tech = techs[key]
        materials_t += power * tech.materials_t_mw + energy * tech.materials_t_mwh

    return {
        "parts": parts,
        "annual_cost_usd": annual,
        "unserved_cost_usd": unserved_cost,
        "objective_usd": objective,
        # total_usd jest zachowane jako alias objective dla starszych klientów.
        "total_usd": objective,
        "load_mwh": load_mwh,
        "lcoe_usd_mwh": lcoe,
        "system_cost_usd_mwh": system_cost,
        "co2_g_kwh": co2_g_kwh,
        "materials_t": materials_t,
        "land_km2": land_km2,
        "wacc": rate,
    }
