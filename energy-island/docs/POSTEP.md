# Dziennik postępu — Energy Island

Najnowszy wpis na górze. Monitorująca sesja: porównuj z `ROADMAP.md`, nie z pamięcią.

## 2026-12-30 — start folderu projektu i Etapu 1
- Utworzono `docs/ROADMAP.md`, `docs/VERDYKTY.md`, `docs/POSTEP.md`.
- Dodano parametry ekonomiczne do `IslandConfig`: cena gazu, cena CO₂, mnożnik CAPEX, minimalny SoC.
  Domyślne wartości zachowują wyniki z poprzednich runów.
- Dodano `src/bin/sensitivity.rs`: 20 scenariuszy GAS (gaz 5–30 $/MWh_th × CO₂ 0–150 $/t)
  i 4 scenariusze HTGR (CAPEX ×0,8–1,6), każdy z ewolucją przy min SoC 20%.
- Status: kod wypchnięty, wyniki w `energy-island/sensitivity.csv` po zakończeniu runa na GitHub Actions.
- Otwarte: 5-seedowa robustność; weryfikacja źródeł (Etap 2).
