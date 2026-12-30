# Werdykty — Energy Island

Każdy wpis: wynik, liczby, źródło parametrów, status.
Statusy: ✅ potwierdzone (źródło + wrażliwość), 🟡 wstępne (model, bez pełnej wrażliwości),
⛔ obalone / nie spełnia kryterium, ⬜ do weryfikacji.

## V1. Wrażliwość GAS vs HTGR (2026-12-30, `sensitivity.csv`) — 🟡
Mini-ewolucja 20 pokoleń × 800, wymóg min SoC baterii 20%, 1 seed.

Próg opłacalności wariantu gazowego względem HTGR (CAPEX ×1,0 = 52,48 $/MWh_IT):
- **CO₂ = 0 $/t:** GAS dorównuje HTGR przy ok. **11 $/MWh_th** gazu. Poniżej tej ceny GAS jest tańszy (5 $/MWh_th → 37,13 $/MWh_IT).
- **CO₂ = 50 $/t:** GAS nie dorównuje HTGR przy żadnej testowanej cenie gazu (min 64,64 $/MWh_IT przy 5 $/MWh_th).
- Koszt CO₂ w GAS to ok. **0,55 $/MWh_IT za każdy 1 $/t** (liniowo, przy wszystkich testowanych cenach gazu).
- Przy gazie 22 $/MWh_th i CO₂ 0 GAS kosztuje 81,89 $/MWh_IT, czyli więcej niż HTGR nawet przy CAPEX ×1,6 (73,73).

**Wniosek:** wariant gazowy wygrywa tylko przy tanim gazie (< ~11 $/MWh_th) i bez opłaty za CO₂. Przy realnej cenie CO₂ HTGR (lub inny bezemisyjny rdzeń) jest tańszy. Do potwierdzenia: cena gazu w PL/EU i ścieżka CO₂ (Etap 2).

## V2. Wrażliwość CAPEX HTGR — 🟡
| Mnożnik CAPEX | LCOE_IT $/MWh | CAPEX mln $ |
|---|---|---|
| ×0,8 | 44,16 | 599 |
| ×1,0 | 52,48 | 749 |
| ×1,3 | 62,37 | 930 |
| ×1,6 | 73,73 | 1 147 |

Każdy wzrost CAPEX o 10% dodaje ok. 6–7 $/MWh_IT. Bazowa wartość 1400 $/kW_th to założenie ⬜.

**Uwaga:** LCOE HTGR w poprzedniej ewolucji (50,68) było przy wymogu min SoC 5%. Przy 20% wynik rośnie do 52,48. Różnica wynika z marginesu baterii i mniejszej ewolucji, nie z zmiany fizyki.

## V3. Porównanie źródeł (240 k + 100 k symulacji, `best_per_source.csv`) — 🟡
| Źródło | LCOE_IT $/MWh | CAPEX mln $ | Budowa | CO₂ t/rok | Status |
|---|---|---|---|---|---|
| HTGR-TPV-sCO₂ | 50,68 | 719 | 5 lat | 0 | 🟡 model, CAPEX ⬜ |
| GAS-TPV-sCO₂ (22 $/MWh_th, CO₂ 0) | 79,08 | 362 | 2 lata | 843 673 | 🟡 cena gazu ⬜, CO₂ nie wliczone (patrz V1) |
| Fusion-MHD | 73,73 | 1 191 | 8 lat | 0 | 🟡 sprawność MHD 0,28 wpisana na sztywno ⬜ |
| AGS-Geothermal | nie spełnia kryterium | 1 324 | 4 lata | 0 | ⛔ dla tych parametrów |

## V4. Bateria i N-1 — ⛔ przy 5%, 🟡 przy 20%
- Test 1 s (`stress_test_1s`): brak niedostarczonej energii, ale **min SoC 0,1%** → ⛔ bez marginesu.
- Przy wymogu 20% wszystkie 24 scenariusze V1/V2 przechodzą (min SoC 0,200–0,207), a bateria ma 140–360 MWh.
  Próg 20% dotyczy stanu po 24 h, a nie dynamiki N-1. Dynamika to Etap 3.

## Dane z zewnątrz (do weryfikacji w Etapie 2)
- Diesel 24/7: 270–380 $/MWh — ⬜ (liczba z wcześniejszej analizy, bez źródła).
- Sieć PL/EU: 110–160 $/MWh — ⬜.
- Sprawność TPV >40% w laboratorium — ⬜ (wymaga podania publikacji).
- Cena gazu PL/EU i cena CO₂ (EU ETS) — ⬜ (kluczowe dla V1).
