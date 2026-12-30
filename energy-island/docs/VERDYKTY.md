# Werdykty — Energy Island

Każdy wpis: wynik, liczby, źródło parametrów, status.
Statusy: ✅ potwierdzone (źródło + wrażliwość), 🟡 wstępne (model, bez pełnej wrażliwości),
⛔ obalone / nie spełnia kryterium, ⬜ do weryfikacji.

## Porównanie źródeł (240 k + 100 k symulacji, `best_per_source.csv`)
| Źródło | LCOE_IT $/MWh | CAPEX mln $ | Budowa | CO₂ t/rok | Status |
|---|---|---|---|---|---|
| HTGR-TPV-sCO₂ | 50,68 | 719 | 5 lat | 0 | 🟡 model, CAPEX ⬜ |
| GAS-TPV-sCO₂ (22 $/MWh_th, CO₂ 0) | 79,08 | 362 | 2 lata | 843 673 | 🟡 cena gazu ⬜, CO₂ nie wliczone |
| Fusion-MHD | 73,73 | 1 191 | 8 lat | 0 | 🟡 sprawność MHD 0,28 wpisana na sztywno ⬜ |
| AGS-Geothermal | nie spełnia kryterium | 1 324 | 4 lata | 0 | ⛔ dla tych parametrów |

## Stan baterii i N-1
- Test 1 s (`stress_test_1s`): brak niedostarczonej energii, ale **min SoC 0,1%** → ⛔ bez marginesu.
  Wniosek: wymagany próg 20% (Etap 1).

## Dane z zewnątrz (do weryfikacji w Etapie 2)
- Diesel 24/7: 270–380 $/MWh — ⬜ (liczba z wcześniejszej analizy, bez źródła).
- Sieć PL/EU: 110–160 $/MWh — ⬜.
- Sprawność TPV >40% w laboratorium — ⬜ (wymaga podania publikacji).
