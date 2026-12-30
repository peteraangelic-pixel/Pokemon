# Dziennik postępu — Energy Island

Najnowszy wpis na górze. Monitorująca sesja: porównuj z `ROADMAP.md`, nie z pamięcią.

## 2026-12-30 — wyniki analizy wrażliwości (Etap 1, część 1)
- Run `energy-island` na GitHub Actions zakończony sukcesem, wyniki w `energy-island/sensitivity.csv` (commit `ec501a8`).
- Próg GAS vs HTGR: przy CO₂ 0 $/t gaz musi być poniżej ok. 11 $/MWh_th. Przy CO₂ 50 $/t GAS nie wygrywa z HTGR przy żadnej testowanej cenie gazu. Szczegóły: `VERDYKTY.md` V1.
- Koszt CO₂ w GAS: ok. 0,55 $/MWh_IT za każdy 1 $/t.
- CAPEX HTGR: ×1,6 → 73,73 $/MWh_IT, czyli nadal taniej niż GAS przy gazie 22 $/MWh_th.
- CI `battery-sim` (osobny workflow, uruchomiony tym samym pushem) przeszedł.
- Otwarte: 5 seedów dla najlepszego scenariusza (robustność), weryfikacja źródeł (Etap 2).
- Zastrzeżenie: sensitivity to mini-ewolucja (20 × 800, 1 seed). Nie jest zbieżna w 100%.

## 2026-12-30 — start folderu projektu i Etapu 1
- Utworzono `docs/ROADMAP.md`, `docs/VERDYKTY.md`, `docs/POSTEP.md`.
- Dodano parametry ekonomiczne do `IslandConfig`: cena gazu, cena CO₂, mnożnik CAPEX, minimalny SoC.
  Domyślne wartości zachowują wyniki z poprzednich runów.
- Dodano `src/bin/sensitivity.rs`: 20 scenariuszy GAS i 4 scenariusze HTGR, każdy z ewolucją przy min SoC 20%.
