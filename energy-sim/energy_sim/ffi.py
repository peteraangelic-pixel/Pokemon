"""Opcjonalny interfejs C do silnika Rust (ctypes, bez zewnętrznych zależności).

Biblioteka nie jest wymagana: bez niej `parallel.py` korzysta z multiprocessing.
ABI jest wersjonowane przez energy_sim_abi_version(); kolejność pól musi być
zgodna z rust/src/lib.rs.
"""
from __future__ import annotations

import ctypes
import os
from pathlib import Path

from .techs import TECH_ORDER

TECH_FIELDS = (
    "capex_kw", "capex_kwh", "fixed_om_kw_yr", "fixed_om_kwh_yr",
    "var_om_mwh", "fuel_mwh", "throughput_var_mwh", "lifetime_yr",
    "co2_g_kwh", "eff", "availability", "land_km2_mw", "materials_t_mw",
    "materials_t_mwh",
)
CAP_FIELDS = ("pv", "wind", "nuclear", "geo", "gas", "li_p", "li_e", "fe_p", "fe_e")
METRIC_FIELDS = (
    "gen_pv", "gen_wind", "gen_nuclear", "gen_geo", "gen_gas", "load_mwh",
    "curtail_mwh", "unserved_mwh", "eue_frac", "deficit_hours", "gas_hours",
    "li_in_mwh", "li_out_mwh", "li_cycles", "fe_in_mwh", "fe_out_mwh",
    "fe_cycles", "end_li_soc", "end_fe_soc", "annual_cost_usd",
    "unserved_cost_usd", "objective_usd", "total_usd", "lcoe_usd_mwh",
    "system_cost_usd_mwh", "co2_g_kwh", "materials_t", "land_km2",
)


class TechParams(ctypes.Structure):
    _fields_ = [(name, ctypes.c_double) for name in TECH_FIELDS]


class Caps(ctypes.Structure):
    _fields_ = [(name, ctypes.c_double) for name in CAP_FIELDS]


class Metrics(ctypes.Structure):
    _fields_ = [(name, ctypes.c_double) for name in METRIC_FIELDS]


_LIB = None
_LOAD_ERROR = None
_LOAD_ATTEMPTED = False


def _candidates():
    root = Path(__file__).resolve().parent.parent
    targets = []
    if os.environ.get("ENERGY_SIM_RUST_TARGET"):
        targets.append(Path(os.environ["ENERGY_SIM_RUST_TARGET"]))
    targets.extend((root / "rust/target/release", root / "rust/target/debug"))
    names = ("libenergy_sim_engine.so", "libenergy_sim_engine.dylib", "energy_sim_engine.dll")
    for target in targets:
        for name in names:
            yield target / name
    configured = os.environ.get("ENERGY_SIM_LIB")
    if configured:
        yield Path(configured)


def _load():
    global _LIB, _LOAD_ERROR, _LOAD_ATTEMPTED
    if _LOAD_ATTEMPTED:
        return _LIB
    _LOAD_ATTEMPTED = True
    for path in _candidates():
        if not path.is_file():
            continue
        try:
            lib = ctypes.CDLL(str(path))
            lib.energy_sim_abi_version.restype = ctypes.c_uint32
            if lib.energy_sim_abi_version() != 1:
                raise RuntimeError(f"niezgodna wersja ABI: {path}")
            lib.energy_sim_batch.argtypes = [
                ctypes.POINTER(ctypes.c_double),
                ctypes.POINTER(ctypes.c_double),
                ctypes.POINTER(ctypes.c_double),
                ctypes.c_size_t,
                ctypes.POINTER(TechParams),
                ctypes.POINTER(Caps),
                ctypes.c_size_t,
                ctypes.c_double,
                ctypes.c_double,
                ctypes.c_double,
                ctypes.c_uint32,
                ctypes.POINTER(Metrics),
            ]
            lib.energy_sim_batch.restype = ctypes.c_int
            _LIB = lib
            return lib
        except Exception as exc:  # fallback jest dozwolony, ale błąd jest widoczny
            _LOAD_ERROR = f"{path}: {exc}"
    return None


def available(require=False):
    """Czy biblioteka Rust jest dostępna; require=True zamienia fallback w błąd."""
    lib = _load()
    if lib is not None:
        return True
    if require or os.environ.get("ENERGY_SIM_REQUIRE_FFI") == "1":
        detail = f" ({_LOAD_ERROR})" if _LOAD_ERROR else ""
        raise RuntimeError(f"wymagana biblioteka Rust energy-sim{detail}")
    return False


def backend_name():
    return "rust-ffi" if available() else "python-multiprocessing"


def _tech_value(tech, name):
    return float(getattr(tech, name))


def _caps_value(caps):
    return Caps(*[max(0.0, float(caps.get(name, 0.0))) for name in CAP_FIELDS])


def _passes(params):
    cyclic = params.get("cyclic", True)
    return max(1, int(params.get("cyclic_passes", 3 if cyclic else 1)))


def simulate_batch(profiles, caps_list, techs, params=None):
    """Wykonuje partię w Rust; zwraca listę słowników metryk."""
    params = params or {}
    caps_list = list(caps_list)
    if not caps_list:
        return []
    lib = _load()
    if lib is None:
        raise RuntimeError("biblioteka Rust nie jest załadowana")
    solar = profiles["solar"]
    wind = profiles["wind"]
    load = profiles["load_mw"]
    n = len(load)
    if n == 0 or len(solar) != n or len(wind) != n:
        raise ValueError("profiles must have the same non-zero length")
    solar_array = (ctypes.c_double * n)(*solar)
    wind_array = (ctypes.c_double * n)(*wind)
    load_array = (ctypes.c_double * n)(*load)
    tech_array = (TechParams * len(TECH_ORDER))(*[
        TechParams(*[_tech_value(techs[key], field) for field in TECH_FIELDS])
        for key in TECH_ORDER
    ])
    cap_array = (Caps * len(caps_list))(*[_caps_value(caps) for caps in caps_list])
    output = (Metrics * len(caps_list))()
    code = lib.energy_sim_batch(
        solar_array,
        wind_array,
        load_array,
        n,
        tech_array,
        cap_array,
        len(caps_list),
        float(params.get("wacc", 0.07)),
        float(params.get("unserved_usd_mwh", 1000.0)),
        min(1.0, max(0.0, float(params.get("initial_soc_fraction", 0.5)))),
        _passes(params),
        output,
    )
    if code != 0:
        raise RuntimeError(f"energy_sim_batch zwróciło kod {code}")
    return [{field: getattr(output[i], field) for field in METRIC_FIELDS}
            for i in range(len(caps_list))]


def metrics_to_result(metric, caps, params=None):
    """Konwertuje metryki Rust do struktury używanej przez optimize/report."""
    params = params or {}
    sim = {
        "gen": {
            "pv": metric["gen_pv"], "wind": metric["gen_wind"],
            "nuclear": metric["gen_nuclear"], "geo": metric["gen_geo"],
            "gas": metric["gen_gas"],
        },
        "load_mwh": metric["load_mwh"],
        "curtail_mwh": metric["curtail_mwh"],
        "unserved_mwh": metric["unserved_mwh"],
        "eue_frac": metric["eue_frac"],
        "deficit_hours": metric["deficit_hours"],
        "gas_hours": metric["gas_hours"],
        "storage": {
            "liion": {
                "in_mwh": metric["li_in_mwh"], "out_mwh": metric["li_out_mwh"],
                "cycles": metric["li_cycles"],
            },
            "ironair": {
                "in_mwh": metric["fe_in_mwh"], "out_mwh": metric["fe_out_mwh"],
                "cycles": metric["fe_cycles"],
            },
        },
        "end_soc_li": metric["end_li_soc"],
        "end_soc_fe": metric["end_fe_soc"],
        "trace": None,
        "passes": _passes(params),
    }
    return {
        "parts": {},
        "annual_cost_usd": metric["annual_cost_usd"],
        "unserved_cost_usd": metric["unserved_cost_usd"],
        "objective_usd": metric["objective_usd"],
        "total_usd": metric["total_usd"],
        "load_mwh": metric["load_mwh"],
        "lcoe_usd_mwh": metric["lcoe_usd_mwh"],
        "system_cost_usd_mwh": metric["system_cost_usd_mwh"],
        "co2_g_kwh": metric["co2_g_kwh"],
        "materials_t": metric["materials_t"],
        "land_km2": metric["land_km2"],
        "wacc": params.get("wacc", 0.07),
        "caps": dict(caps),
        "sim": sim,
        "eue_frac": metric["eue_frac"],
        "unserved_mwh": metric["unserved_mwh"],
        "curtail_mwh": metric["curtail_mwh"],
        "backend": "rust-ffi",
    }
