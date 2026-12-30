# Energy Island — mapa drogowa

Projekt: wyspa energetyczna dla centrów AI (100 MW – 1 GW+): rdzeń (HTGR lub gaz) →
konwersja TPV (DC) + dolny obieg sCO₂ → bufor bateryjny DC (LFP) + magazyn cieplny (TES).

Zasady (zapożyczone z dyscypliny `quantlab`):
- Najpierw uczciwy model i jego granice, dopiero potem wnioski ekonomiczne.
- Każdy etap ma **kryterium wyjścia**. Nie przeskakujemy etapów.
- Każdy wynik trafia do `docs/VERDYKTY.md` z liczbami, źródłem i statusem.
  Wynik bez źródła parametru = „wstępny”.
- Obliczenia ciężkie idą na GitHub Actions (`.github/workflows/energy-island.yml`).
- Postęp zapisujemy w `docs/POSTEP.md` (dziennik czytelny dla monitorującej sesji).

## Etap 0 — Stan wyjściowy ✅
- Symulator 24 h (1 min) + model TPV (Planck) + dolny obieg sCO₂ + bateria z `battery-sim`.
- Ewolucja 4 wysp × 1000 × 60 pokoleń (240 k symulacji), chemia (100 k), gazy (100 k).
- Test 1-sekundowy z awarią N-1 (`stress_test_1s`).
- Wariant GAS-TPV-sCO₂ i porównanie czterech źródeł (`best_per_source.csv`).

**Kryterium spełnione:** wszystkie runy zielone, wyniki w CSV w repo.

## Etap 1 — Uczciwość modelu 🔄 (BIEŻĄCY; część 1 zrobiona: wrażliwość gaz × CO₂ i CAPEX, patrz `VERDYKTY.md` V1–V2)
Znane słabe punkty, które trzeba naprawić przed jakimkolwiek wnioskiem:
1. **Margines N-1:** `passed` wymagał tylko `min_SoC ≥ 5%`, a test 1 s zszedł do 0,1%.
   → Wymóg zmieniony na `min_SoC ≥ 20%` (parametr `min_soc_req`, domyślnie nadal 5% dla zgodności wyników).
2. **Wrażliwość ekonomiczna:** cena gazu, cena CO₂ i mnożnik CAPEX były zaszyte w kodzie.
   → Parametry w `IslandConfig` (`gas_usd_mwh_th`, `co2_usd_t`, `capex_factor`).
3. **Brak robustności:** jeden seed ewolucji. → Do zrobienia: 5 seedów dla najlepszego scenariusza.
4. **Stałe bez źródeł:** sprawność MHD 0,28, `t_amb`, `orc_carnot_fraction`, CRF, O&M.
   → Lista do weryfikacji w Etapie 2.

**Kryterium wyjścia:**
- `sensitivity.csv` w repo (scenariusze gaz × CO₂ oraz CAPEX HTGR).
- Wyznaczony próg ceny gazu (przy danym CO₂), przy którym GAS-TPV dorównuje HTGR.
- 5 seedów: rozrzut LCOE najlepszego wyniku < 2%.

## Etap 2 — Źródła i weryfikacja parametrów ⬜
Każdy parametr ekonomiczny i fizyczny z podanym źródłem (raport, cennik, publikacja):
- sprawność TPV i temperatura emitera (literatura: NREL, MIT, Fraunhofer),
- CAPEX HTGR/SMR i sCO₂ (NEA, IEA, publikacje dostawców),
- ceny gazu w PL/EU (TTF, PGNiG/Orlen), cena CO₂ (EU ETS),
- ceny diesla i czas budowy.

**Kryterium wyjścia:** tabela parametrów w `VERDYKTY.md` z kolumną „źródło”; każdy bez źródła oznaczony jako „założenie”.

## Etap 3 — Dynamika i sizing ⬜
- Test 1 s dla 2 poziomów N-1 (25% i 50% mocy) i dla szybszych skoków.
- Krzywa: minimalna bateria (MWh) → min_SoC ≥ 20% dla N-1.
- Ocena TES jako bufora w N-1.

**Kryterium wyjścia:** minimalny rozmiar baterii dla każdego poziomu awarii, z wykresem.

## Etap 4 — Biznes ⬜
- NPV, IRR, czas zwrotu dla 100 MW / 250 MW / 1 GW.
- Porównanie z siecią (PL przemysłowa taryfa) i dieslem (koszt paliwa).
- Scenariusze: kontrakt PPA 15 lat vs. własność.

**Kryterium wyjścia:** tabela NPV/IRR z zakresem (min–max) z wrażliwości, nie jedna liczba.

## Etap 5 — Ścieżka etapowa (bez jądra) ⬜
- Plan pilota TPV 100 kW–1 MW na spalinach gazowych: temperatura, trwałość emitera, sprawność.
- Kryteria go/no-go dla każdego kroku.

**Kryterium wyjścia:** dokument planu pilota z budżetem i kryteriami.

## Etap 6 — Decyzja ⬜
Na podstawie Etapów 1–5: rekomendacja (HTGR, GAS-bridge, czy nic) z wyraźnie
nazwanymi założeniami i scenariuszami, które by ją obaliły.
