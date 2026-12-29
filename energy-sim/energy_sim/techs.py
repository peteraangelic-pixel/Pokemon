"""Robocze parametry technologii dla modelu systemowego.

To są jawne założenia do porównań scenariuszy, NIE zweryfikowane oferty
ani pomiary. W szczególności koszt SMR i magazynu żelazo-powietrznego ma
dużą niepewność. Jednostki: $/kW, $/kWh, $/kW/rok, $/MWh, g CO2/kWh,
t/MW, t/MWh i km²/MW.
"""
from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Tech:
    key: str
    name: str
    kind: str  # variable | dispatchable | storage
    capex_kw: float = 0.0
    capex_kwh: float = 0.0
    fixed_om_kw_yr: float = 0.0
    fixed_om_kwh_yr: float = 0.0
    var_om_mwh: float = 0.0
    fuel_mwh: float = 0.0
    throughput_var_mwh: float = 0.0
    lifetime_yr: float = 30.0
    co2_g_kwh: float = 0.0
    eff: float = 1.0  # sprawność round-trip magazynu
    availability: float = 1.0  # dostępność mocy dyspozycyjnej
    land_km2_mw: float = 0.0
    materials_t_mw: float = 0.0
    materials_t_mwh: float = 0.0
    notes: str = ""


# Kolejność jest częścią prostego ABI Rust/Python; nie zmieniać bez wersji ABI.
TECH_ORDER = ("pv", "wind", "nuclear", "geo", "gas", "liion", "ironair")
GENERATION_KEYS = ("pv", "wind", "nuclear", "geo", "gas")
STORAGE_KEYS = ("liion", "ironair")

TECHS = {
    "pv": Tech(
        key="pv",
        name="Fotowoltaika użytkowa",
        kind="variable",
        capex_kw=800.0,
        fixed_om_kw_yr=15.0,
        lifetime_yr=30.0,
        co2_g_kwh=30.0,
        land_km2_mw=0.025,
        materials_t_mw=8.0,
        notes="CF jest zadawany profilem; teren i materiały są wskaźnikami screeningowymi.",
    ),
    "wind": Tech(
        key="wind",
        name="Wiatr onshore",
        kind="variable",
        capex_kw=1500.0,
        fixed_om_kw_yr=40.0,
        lifetime_yr=25.0,
        co2_g_kwh=15.0,
        land_km2_mw=0.10,
        materials_t_mw=150.0,
        notes="CF jest zadawany profilem; podany teren nie jest samą zajętością fundamentów.",
    ),
    "nuclear": Tech(
        key="nuclear",
        name="Jądro / SMR",
        kind="dispatchable",
        capex_kw=7000.0,
        fixed_om_kw_yr=150.0,
        var_om_mwh=5.0,
        fuel_mwh=10.0,
        lifetime_yr=60.0,
        co2_g_kwh=10.0,
        availability=0.92,
        land_km2_mw=0.02,
        materials_t_mw=400.0,
        notes="Założenie CAPEX 7000 $/kW i dostępności 92%; wymaga osobnej wyceny.",
    ),
    "geo": Tech(
        key="geo",
        name="Geotermia EGS",
        kind="dispatchable",
        capex_kw=5000.0,
        fixed_om_kw_yr=150.0,
        var_om_mwh=10.0,
        lifetime_yr=30.0,
        co2_g_kwh=15.0,
        availability=0.90,
        land_km2_mw=0.01,
        materials_t_mw=300.0,
        notes="Założenie dostępności 90%; ryzyko wiertnicze nie jest modelowane.",
    ),
    "gas": Tech(
        key="gas",
        name="Gaz CCGT",
        kind="dispatchable",
        capex_kw=1200.0,
        fixed_om_kw_yr=20.0,
        var_om_mwh=5.0,
        fuel_mwh=25.0,
        lifetime_yr=30.0,
        co2_g_kwh=490.0,
        land_km2_mw=0.01,
        materials_t_mw=100.0,
        notes="Paliwo 25 $/MWh i emisja 490 g/kWh są założeniami scenariusza.",
    ),
    "liion": Tech(
        key="liion",
        name="Magazyn Li-ion (krótki)",
        kind="storage",
        capex_kw=150.0,
        capex_kwh=250.0,
        fixed_om_kw_yr=5.0,
        fixed_om_kwh_yr=2.0,
        throughput_var_mwh=5.0,
        lifetime_yr=15.0,
        eff=0.90,
        co2_g_kwh=150.0,
        materials_t_mw=50.0,
        materials_t_mwh=80.0,
        notes="Parametry systemowe inspirowane battery-sim; nie zastępują modelu ogniwa.",
    ),
    "ironair": Tech(
        key="ironair",
        name="Magazyn żelazo-powietrzny (długi)",
        kind="storage",
        capex_kw=100.0,
        capex_kwh=50.0,
        fixed_om_kw_yr=3.0,
        fixed_om_kwh_yr=1.0,
        throughput_var_mwh=1.0,
        lifetime_yr=25.0,
        eff=0.45,
        co2_g_kwh=20.0,
        materials_t_mw=30.0,
        materials_t_mwh=200.0,
        notes="Bardzo wczesne założenia; technologia i koszt wymagają walidacji.",
    ),
}


def get(key: str) -> Tech:
    return TECHS[key]
