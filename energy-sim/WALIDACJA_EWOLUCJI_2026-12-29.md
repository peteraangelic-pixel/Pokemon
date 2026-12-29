# Walidacja ewolucji energy-sim — 2026-12-29

## Zakres i konfiguracja

Wykonano pełny przebieg godzinowy (8760 h) dla obciążenia 100 MW i ziarna 1:

- populacja: 48 osobników, 6 pokoleń, elita: 8;
- progi: brak limitu CO₂, CO₂ ≤ 50 g/kWh, CO₂ ≤ 20 g/kWh;
- limit EUE: 0,001 fraction, czyli 0,1% rocznego obciążenia;
- WACC: 7%, kara za niedostarczenie energii: 1000 $/MWh;
- każdy przebieg ewolucji: 288 ewaluacji (48 × 6);
- przebiegi Python sequential (`workers=1`) i multiprocessing (`workers=2`).

Pełne CLI `all` uruchomiono ponownie z tymi samymi parametrami ewolucji i
`--samples 64`. Jego `summary.json`, trzy historie, trzy top 20, raporty PL/EN
i trace 8760 godzin zostały wygenerowane poprawnie.

## 1. Porównanie z referencyjnym Pythonem

Dla każdego z sześciu przebiegów ewolucji (3 progi × 2 tryby pracy) przeliczono
niezależnym wywołaniem `optimize.evaluate()` najlepsze rozwiązanie oraz wszystkie
20 pozycji top. Sprawdzono dziewięć metryk: `annual_cost_usd`, `objective_usd`,
`lcoe_usd_mwh`, `eue_frac`, `co2_g_kwh`, `curtail_mwh`, `unserved_mwh`,
`materials_t` i `land_km2`.

- liczba przeliczeń kontrolnych: **126** (6 × [1 najlepsze + 20 top]);
- maksymalna bezwzględna różnica względem referencyjnego Python: **0**;
- sequential i multiprocessing: identyczne historie, konfiguracje najlepszych
  rozwiązań, top 20 i wszystkie porównane metryki;
- `summary.json` z pełnego CLI jest zgodny z samodzielnym przebiegiem ewolucji:
  identyczne konfiguracje i metryki najlepszych rozwiązań, różnica 0.

### Dodatkowy test pełnego porównania Rust↔Python

W commicie `18e7d0b` dodano test `test_full_evolution_ffi_matches_python` w
`tests/test_ffi.py`. W Actions run `52601701712` wykonano dla wszystkich trzech
progów pełne ewolucje **48 × 6**: Rust/Rayon przez FFI kontra Python sequential.
Test zakończył się sukcesem w 47 s. Porównał:

- liczbę ewaluacji i liczbę zdatnych kandydatów w każdym pokoleniu;
- metryki najlepszych rozwiązań w historii;
- konfiguracje i metryki najlepszego rozwiązania;
- konfiguracje i metryki wszystkich 20 pozycji top dla każdego progu.

Dla konfiguracji i metryk zastosowano tolerancję `max(1e-6, |wartość| × 1e-7)`,
a dla metryk historycznych `max(1e-5, |wartość| × 1e-7)`; liczby zdatnych
kandydatów musiały być identyczne. Wynik CI potwierdza zgodność backendów w tych
tolerancjach, a nie bitową identyczność floating-point. Główny CI
`52601701719` również zakończył się sukcesem.

Wcześniejsze lokalne kontrole pozostają dodatkowym sprawdzaniem spójności:
sequential i multiprocessing są dokładnie identyczne, a przelicznik referencyjny
dał różnicę zero. Nie jest to już jedyny dowód zgodności Rust↔Python.

## 2. Najlepsze zdatne rozwiązania

Wartości pochodzą z pełnego przebiegu `workers=2`; sequential dał te same
wyniki. LCOE jest kosztem rocznym systemu podzielonym przez energię obciążenia;
`objective` dodatkowo zawiera karę za niedostarczenie energii.

| Próg | LCOE [$/MWh] | Objective [USD/rok] | EUE [%] | CO₂ [g/kWh] | Niedostarczone [MWh] | Redukcja [MWh] |
|---|---:|---:|---:|---:|---:|---:|
| brak limitu CO₂ | 44,6546 | 39 117 405,26 | 0,0000 | 490,000 | 0,000 | 0,000 |
| CO₂ ≤ 50 | 80,5535 | 70 564 839,08 | 0,0000 | 45,089 | 0,000 | 32 468,323 |
| CO₂ ≤ 20 | 94,7305 | 83 136 697,62 | 0,017443 | 15,406 | 152,802 | 103 020,945 |

Architektury najlepszych rozwiązań (moce w MW, energia magazynu w MWh):

- **bez limitu CO₂:** gaz CCGT 110 MW; pozostałe źródła i magazyny 0;
- **CO₂ ≤ 50:** PV 27,76 MW, wiatr 130,31 MW, geotermia 52,81 MW, gaz 64,02 MW,
  Li-ion 21,76 MW / 121,46 MWh (ok. 5,6 h); SMR i żelazo-powietrzny 0;
- **CO₂ ≤ 20:** wiatr 111,23 MW, SMR 63,44 MW, geotermia 17,71 MW, gaz 16,52 MW,
  żelazo-powietrzny 29,61 MW / 353,57 MWh (ok. 11,9 h); PV i Li-ion 0.

## 3. Historia pokoleń

Poniżej najlepsze zdatne rozwiązanie w każdym pokoleniu. „Zdatne” oznacza liczbę
kandydatów spełniających jednocześnie EUE i próg CO₂ w danym pokoleniu.

| Próg | Pokolenie | Zdatne | LCOE [$/MWh] | EUE [%] | CO₂ [g/kWh] |
|---|---:|---:|---:|---:|---:|
| brak limitu | 0–5 | 24, 41, 43, 45, 43, 45 | 44,655 (bez zmian) | 0,0000 | 490,000 |
| CO₂ ≤ 50 | 0 | 13 | 101,018 | 0,004019 | 10,580 |
| CO₂ ≤ 50 | 1 | 32 | 101,018 | 0,004019 | 10,580 |
| CO₂ ≤ 50 | 2 | 35 | 94,864 | 0,0000 | 49,244 |
| CO₂ ≤ 50 | 3 | 29 | 94,864 | 0,0000 | 49,244 |
| CO₂ ≤ 50 | 4 | 34 | 94,864 | 0,0000 | 49,244 |
| CO₂ ≤ 50 | 5 | 32 | 80,553 | 0,0000 | 45,089 |
| CO₂ ≤ 20 | 0 | 5 | 101,018 | 0,004019 | 10,580 |
| CO₂ ≤ 20 | 1 | 12 | 101,018 | 0,004019 | 10,580 |
| CO₂ ≤ 20 | 2 | 19 | 101,018 | 0,004019 | 10,580 |
| CO₂ ≤ 20 | 3 | 26 | 101,018 | 0,004019 | 10,580 |
| CO₂ ≤ 20 | 4 | 22 | 101,018 | 0,004019 | 10,580 |
| CO₂ ≤ 20 | 5 | 25 | 94,730 | 0,017443 | 15,406 |

Ewolucja rzeczywiście znajduje nowe, tańsze zdatne układy, ale poprawa kosztu
nie oznacza jednoczesnej poprawy wszystkich innych wskaźników.

## 4. Przegląd top 20

Poniżej pierwsze trzy pozycje z każdego top 20. Pełne listy, wraz z konfiguracjami,
są w plikach `evolution_*_top.csv` w `results/validation/all-python/`.

| Próg | Rank | LCOE [$/MWh] | EUE [%] | CO₂ [g/kWh] | Materiały [t] | Niedostarczone [MWh] |
|---|---:|---:|---:|---:|---:|---:|
| brak limitu | 1 | 44,6546 | 0,0000 | 490,000 | 11 000 | 0,000 |
| brak limitu | 2 | 45,1689 | 0,0000 | 490,000 | 11 386 | 0,000 |
| brak limitu | 3 | 45,4050 | 0,0000 | 457,184 | 11 026 | 0,000 |
| CO₂ ≤ 50 | 1 | 80,5535 | 0,0000 | 45,089 | 52 819 | 0,000 |
| CO₂ ≤ 50 | 2 | 91,4374 | 0,0000 | 48,507 | 51 925 | 0,000 |
| CO₂ ≤ 50 | 3 | 92,0770 | 0,0000 | 24,724 | 143 117 | 0,000 |
| CO₂ ≤ 20 | 1 | 94,7305 | 0,017443 | 15,406 | 120 629 | 152,802 |
| CO₂ ≤ 20 | 2 | 99,2472 | 0,006868 | 11,607 | 50 282 | 60,160 |
| CO₂ ≤ 20 | 3 | 101,0179 | 0,004019 | 10,580 | 46 000 | 35,207 |

Top nie jest jednym „uniwersalnym optimum”: pokazuje kompromisy między kosztem,
emisjami, materiałami i niedostarczoną energią.

## 5. Wnioski dla LCOE, EUE i CO₂

1. **Próg 50 g/kWh:** względem pierwszego zdatnego układu jądrowego z pokolenia 0
   najlepszy LCOE spadł z 101,018 do 80,553 $/MWh (−20,26%), a objective o
   −20,29%. Końcowy układ ma EUE 0% i CO₂ 45,089 g/kWh. Koszt spadł, ale emisje
   są wyższe niż w początkowym układzie jądrowym (10,580 g/kWh), a model raportuje
   dużą redukcję nadwyżek (32 468 MWh).
2. **Próg 20 g/kWh:** najlepszy LCOE spadł z 101,018 do 94,730 $/MWh (−6,22%),
   a objective o −6,09%. Końcowy układ spełnia oba limity: EUE 0,017443% jest
   poniżej progu 0,1%, a CO₂ 15,406 g/kWh jest poniżej 20 g/kWh. Jednocześnie
   EUE i CO₂ są wyższe niż w początkowym układzie jądrowym; ewolucja optymalizuje
   koszt w ramach dopuszczalnych naruszeń, nie wykonuje pełnej wielokryterialnej
   optymalizacji.
3. **Bez limitu CO₂:** najtańsze zdatne rozwiązanie pozostaje gazowe (44,655
   $/MWh, EUE 0%, CO₂ 490 g/kWh). To wynik screeningowych założeń kosztowych,
   nie rekomendacja klimatyczna ani inwestycyjna.
4. **Top pokazuje alternatywy:** np. przy CO₂ ≤ 50 trzecia pozycja ma niższe CO₂
   (24,724 g/kWh), ale znacznie większe zapotrzebowanie na materiały (143 117 t)
   niż najlepsza pozycja. Przy CO₂ ≤ 20 drugiej i trzeciej pozycji towarzyszą
   niższe emisje i EUE, ale wyższy LCOE.

## Materiały źródłowe i ograniczenia

- szczegółowe porównania: `results/validation/validation.json`;
- pełny przebieg CLI: `results/validation/all-python/summary.json`;
- historie: `results/validation/all-python/evolution_*_history.csv`;
- top 20: `results/validation/all-python/evolution_*_top.csv`;
- raporty: `results/validation/all-python/raport-pl.md` i `raport-en.md`;
- test porównania backendów: `tests/test_ffi.py`;
- runy Actions: `52601701712` (ENERGY) i `52601701719` (główny CI).

Wyniki są screeningowe: profile PV/wiatr są syntetyczne, a model nie obejmuje
pełnych awarii, sieci, przesyłu, pozwoleń, fizyki ogniwa ani niezależnej wyceny
CAPEX. Fale oceanu nie są częścią tych przebiegów.
