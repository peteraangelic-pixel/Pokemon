"""Raporty Markdown PL/EN z wyników modelu."""
from __future__ import annotations

from .techs import TECHS


def _f(value, digits=1):
    if value is None:
        return "—"
    return f"{value:,.{digits}f}"


def _caps_str(caps):
    if not caps:
        return "—"
    labels = (
        ("pv", "PV"), ("wind", "wiatr"), ("nuclear", "SMR"), ("geo", "geo"),
        ("gas", "gaz"), ("li_p", "Li-ion moc"), ("fe_p", "Fe-air moc"),
    )
    parts = [f"{label} {_f(caps[key], 0)} MW"
             for key, label in labels if caps.get(key, 0.0) > 0.01]
    for key, label in (("li_e", "Li-ion energia"), ("fe_e", "Fe-air energia")):
        if caps.get(key, 0.0) > 0.01:
            parts.append(f"{label} {_f(caps[key], 0)} MWh")
    return ", ".join(parts) if parts else "—"


def _tech_table():
    rows = [
        "| technologia | CAPEX | stały O&M | zmienny + paliwo | życie | CO2 |",
        "|---|---|---|---|---:|---:|",
    ]
    for key in ("pv", "wind", "nuclear", "geo", "gas", "liion", "ironair"):
        tech = TECHS[key]
        capex = f"{_f(tech.capex_kw, 0)} $/kW"
        if tech.capex_kwh:
            capex += f" + {_f(tech.capex_kwh, 0)} $/kWh"
        rows.append(
            f"| {tech.name} | {capex} | {_f(tech.fixed_om_kw_yr, 0)} $/kW·r | "
            f"{_f(tech.var_om_mwh + tech.fuel_mwh + tech.throughput_var_mwh, 0)} $/MWh | "
            f"{_f(tech.lifetime_yr, 0)} lat | {_f(tech.co2_g_kwh, 0)} g/kWh |"
        )
    return "\n".join(rows)


def _scenario_rows(scenarios):
    rows = [
        "| scenariusz | LCOE | koszt z EUE | EUE | CO2 | kurtyna |",
        "|---|---:|---:|---:|---:|---:|",
    ]
    for _, scenario, result in scenarios:
        rows.append(
            f"| {scenario['name']} | {_f(result['lcoe_usd_mwh'], 2)} $/MWh | "
            f"{_f(result['system_cost_usd_mwh'], 2)} $/MWh | "
            f"{_f(result['eue_frac'] * 100, 3)}% | {_f(result['co2_g_kwh'], 1)} g/kWh | "
            f"{_f(result['curtail_mwh'] / 1000, 0)} GWh |"
        )
    return "\n".join(rows)


def _best_rows(best):
    rows = [
        "| kryterium | LCOE | koszt z EUE | EUE | CO2 | architektura |",
        "|---|---:|---:|---:|---:|---|",
    ]
    for label, result in best.items():
        if result is None:
            rows.append(f"| {label} | brak zdatnego | — | — | — | — |")
        else:
            rows.append(
                f"| {label} | {_f(result['lcoe_usd_mwh'], 2)} $/MWh | "
                f"{_f(result['system_cost_usd_mwh'], 2)} $/MWh | "
                f"{_f(result['eue_frac'] * 100, 3)}% | {_f(result['co2_g_kwh'], 1)} g/kWh | "
                f"{_caps_str(result['caps'])} |"
            )
    return "\n".join(rows)


def _sensitivity_rows(sensitivity):
    rows = [
        "| parametr | wariant | LCOE (CO2≤50) | EUE |",
        "|---|---|---:|---:|",
    ]
    for label, value, result in sensitivity:
        if result is None:
            rows.append(f"| {label} | {value} | brak zdatnego | — |")
        else:
            rows.append(
                f"| {label} | {value} | {_f(result['lcoe_usd_mwh'], 2)} $/MWh | "
                f"{_f(result['eue_frac'] * 100, 3)}% |"
            )
    return "\n".join(rows)


def build_report(language, data):
    pl = language == "pl"
    title = "zasilanie centrum AI 24/7" if pl else "24/7 AI datacenter power"
    tech = _tech_table()
    scenarios = _scenario_rows(data["scenarios"])
    best = _best_rows(data["best"])
    sensitivity = _sensitivity_rows(data["sensitivity"])
    flagship = _caps_str(data.get("flagship", {}).get("caps"))
    backend = data.get("backend_available", "unknown")
    evolution = data.get("evolution", {})
    evolution_evaluations = sum(item.get("evaluations", 0) for item in evolution.values())
    evolution_note = (
        f"{data.get('population', '?')} osobników × {data.get('generations', '?')} pokoleń; "
        f"{evolution_evaluations} ewaluacji łącznie dla trzech progów CO2."
        if evolution else "Heurystyka losowych próbek i zstępu współrzędnych."
    )
    if pl:
        return f"""# energy-sim — {title}

Wersja {data['version']} · {data['date']} · obciążenie {_f(data['load_mw'], 0)} MW.
Backend wykonania partii: **{backend}**.

## 1. Problem i zakres

Centra AI potrzebują firmowej, czystej mocy 24/7. Nawet doskonałe ogniwo to
magazyn tylko na godziny; samo ulepszenie baterii nie rozwiązuje deficytu
energii. Ten pakiet porównuje architektury: PV, wiatr, SMR/jądro, geotermia,
gaz CCGT, Li-ion i żelazo-powietrzny. Dla każdej mieszanki liczy bilans godzinowy,
LCOE, koszt z karą za niedostarczoną energię (EUE), emisję, materiały i teren.

## 2. Założenia technologiczne

{tech}

Są to **robocze założenia screeningowe**, nie oferty dostawców ani pomiary.
Szczególnie koszt SMR i magazynu żelazo-powietrznego wymaga walidacji.

## 3. Scenariusze architektur

{scenarios}

LCOE nie zawiera kary za EUE; „koszt z EUE” zawiera ją. To rozdzielenie jest
istotne przy interpretacji niezawodności.

## 4. Najlepszy znaleziony układ

Optymalizacja architektur jest ewolucyjna: elita rodziców, krzyżowanie i mutacje
o malejącej skali; każde pokolenie jest oceniane równolegle. {evolution_note}
To nie jest gwarancja globalnego optimum. Próg EUE wynosi 0,1% rocznego obciążenia.
Wrażliwość używa losowych próbek i zstępu współrzędnych.

{best}

## 5. Wrażliwość

{sensitivity}

## 6. Blok Bazowy AI — punkt odniesienia

{_caps_str(data.get('flagship', {}).get('caps'))}

To architektura referencyjna, nie ogłoszenie jej optymalności. Pełne przebiegi
godzinowe są w `trace_blok_ai.csv`, a liczby w `summary.json`.

## 7. Ograniczenia

- Profile PV/wiatr są syntetyczne (geometria Słońca + AR(1)), nie danymi
  reanalizy; wyniki nie są lokalizacyjną prognozą.
- Dyspozycja jest regułą priorytetową; SMR i geotermia pracują ze stałą
  dostępnością, bez optymalizacji ekonomicznej każdej godziny.
- Koszty i emisje są założeniami; LCOE nie jest ceną sprzedaży energii.
- Model nie zawiera awarii, sieci, przesyłu, pozwoleń ani pełnego BOM.
- Li-ion jest modułem systemowym inspirowanym `battery-sim`, nie walidacją
  fizyczną konkretnego ogniwa.

## 8. Następne kroki

1. Podmienić profile na PVGIS/ERA5 dla konkretnej lokalizacji.
2. Dodać awarie, rezerwę N-1 i koszt niedostarczenia zależny od czasu.
3. Zlecić niezależną wycenę CAPEX i pełny BOM.
4. Przeprowadzić analizę bezpieczeństwa i pozwoleń.
"""
    return f"""# energy-sim — {title}

Version {data['version']} · {data['date']} · load {_f(data['load_mw'], 0)} MW.
Batch backend: **{backend}**.

## 1. Problem and scope

AI datacenters need firm, clean power 24/7. Even an excellent cell is only an
hours-long store; a better battery alone does not close the energy gap. This
package compares PV, wind, SMR/nuclear, geothermal, CCGT gas, Li-ion and
iron-air storage. For each mix it computes an hourly balance, LCOE, cost with
an unserved-energy (EUE) penalty, emissions, materials and land.

## 2. Technology assumptions

{tech}

These are **screening assumptions**, not supplier quotes or measurements.
SMR and iron-air costs especially require independent validation.

## 3. Architecture scenarios

{scenarios}

LCOE excludes the EUE penalty; “cost with EUE” includes it.

## 4. Best architecture found

Architecture optimization is evolutionary: elite parents, crossover and mutations
with decreasing scale; every generation is evaluated in parallel. {evolution_note}
This is not a proof of global optimality. The EUE threshold is 0.1% of annual load.
Sensitivity uses random samples and coordinate descent.

{best}

## 5. Sensitivity

{sensitivity}

## 6. AI Baseload Block — reference point

{flagship}

This is a reference architecture, not a claim of optimality. Hourly results
are in `trace_blok_ai.csv`; numbers are in `summary.json`.

## 7. Limitations

- PV/wind profiles are synthetic (solar geometry + AR(1)), not reanalysis
  data; results are not a site-specific forecast.
- Dispatch is a priority rule; SMR and geothermal use fixed availability,
  with no hourly economic optimization.
- Costs and emissions are assumptions; LCOE is not an electricity price.
- The model excludes outages, grid/transmission, permits and a full BOM.
- Li-ion is a system module inspired by `battery-sim`, not physical validation
  of a specific cell.

## 8. Next steps

1. Replace profiles with PVGIS/ERA5 data for a specific site.
2. Add outages, N-1 reserve and time-dependent shortage cost.
3. Obtain an independent CAPEX quote and full BOM.
4. Perform safety and permitting analysis.
"""
