# energy-sim

Otwarty, deterministyczny model godzinowy zasilania centrum AI 24/7. Porównuje
miks PV, wiatru, jądra/SMR, geotermii, gazu CCGT, Li-ion i żelazo-powietrznego
pod kątem LCOE, EUE, emisji CO2, materiałów i terenu. Moduł Li-ion jest
systemowym odpowiednikiem pracy z `battery-sim`, ale nie zastępuje walidacji
fizycznej ogniwa.

## Szybki start — tylko Python (stdlib)

```bash
cd energy-sim
python3 -m energy_sim demo --backend python --workers 2
python3 -m unittest discover -s tests -p 'test_model.py' -v
```

Bez biblioteki Rust backend automatycznie używa `multiprocessing`. Opcja
`--backend python` wymusza ten fallback; `--workers 1` wyłącza procesy.

## Rust + Rayon + Python FFI

```bash
cd energy-sim/rust
cargo test
cargo test --no-default-features
cargo build --release
cd ..
python3 -m unittest discover -s tests -p 'test_ffi.py' -v
python3 -m energy_sim --samples 128 --backend ffi all
```

`rust/src/lib.rs` wystawia prosty ABI C. Python ładuje `cdylib` przez
`ctypes`; partie kandydatów są liczone w Rust z Rayonem (domyślny feature).
Bez Rayonu ten sam kod działa sekwencyjnie. ABI ma wersję 1 i jest sprawdzane
przy ładowaniu.

## Combinatorial screening hipotez — Rust + Rayon

```bash
cd rust
cargo test
cargo run --release --bin candidate_screen
```

Moduł `candidate_screen` generuje atomowo zbilansowane mieszaniny dwóch różnych
paliw pierwiastkowych z tlenem i dwoma produktami. Nie przeszukuje literatury
i nie używa pięciu znanych reakcji benchmarkowych jako listy kandydatów. Referencyjny
przelicznik daje 101 kandydatur i 18 180 scenariuszy: moce 0,5/1/5 MW, temperatury,
ciśnienia i dodatkowy nakład energii zewnętrznej. Wyniki trafiają do
`results/candidate-screen.csv` i `results/candidate-screen-summary.csv`.

Katalog liczbowy wejściowy jest w `candidate_data/species.csv`; zawiera stabilne
pierwiastki i flagi ryzyka/toksyczności. To **nie jest model kinetyki, procedura
experymentalna ani dowód nowego źródła energii**. ΔH pochodzi z jawnych stałych
screeningowych i cyklu Hess'a; temperatura i ciśnienie są kontekstem scenariusza,
a promieniowanie jest dodatkowym nakładem energii. Mieszaniny mogą być addytywne,
więc wynik wymaga niezależnej walidacji termodynamicznej i kinetycznej.

Stary moduł `reaction_screen` pozostaje wyłącznie regresją dla wcześniejszych
benchmarków; nie jest już krokiem poszukiwania kandydatów w workflow.

## Ewolucja architektur

`optimize` i `all` używają algorytmu ewolucyjnego: elita rodziców, krzyżowanie
i mutacje o malejącej skali. Populacja i liczba pokoleń są konfigurowalne:

```bash
python3 -m energy_sim --population 48 --generations 6 --elite 8 optimize
python3 -m energy_sim --population 48 --generations 6 --elite 8 all --out results
```

Każde pokolenie jest oceniane partią przez Rust/Rayon albo Python/multiprocessing.
Powstają `evolution_*_history.csv`, `evolution_*_top.csv` i `evolution_*.json`.
To heurystyka screeningowa, nie dowód globalnego optimum.

## Komendy

```bash
python3 -m energy_sim demo
python3 -m energy_sim scenarios --out results
python3 -m energy_sim optimize --samples 128
python3 -m energy_sim sensitivity
python3 -m energy_sim all --samples 128 --out results
```

Opcje globalne działają przed lub po podkomendzie. `all` tworzy:

- `results/summary.json` — wyniki, konfiguracje i metadane backendu;
- `results/scenarios.csv` — porównanie scenariuszy;
- `results/trace_blok_ai.csv` — 8760 wierszy godzinowego bilansu;
- `results/evolution_*` — historia pokoleń, top rozwiązania i JSON;
- `results/raport-pl.md` i `results/raport-en.md` — raporty.

## GitHub Actions

Workflow [`.github/workflows/energy-sim.yml`](../.github/workflows/energy-sim.yml)
buduje Rust z Rayonem i bez Rayonu, wykonuje testy Python/multiprocessing,
wymusza test zgodności FFI i generuje raporty. Wyniki są archiwizowane jako
artifact `energy-sim-results`.

## Przegląd innych projektów i fale

Wnioski z przeglądu kontowych repo i zdalnych gałęzi są w
[REVIEW_REPO_2026-12-29.md](REVIEW_REPO_2026-12-29.md). Ocena opcjonalnego
wykorzystania fal oceanu — [WAVE_ENERGY.md](WAVE_ENERGY.md). Najnowsza walidacja
pełnego przebiegu ewolucji — [WALIDACJA_EWOLUCJI_2026-12-29.md](WALIDACJA_EWOLUCJI_2026-12-29.md).
Metodologia i wyniki combinatorialnego screeningu hipotez — [CANDIDATE_SCREEN.md](CANDIDATE_SCREEN.md).
Historyczny bilans znanych benchmarków — [REACTION_SCREEN.md](REACTION_SCREEN.md).

## Ważne ograniczenia

Profile PV/wiatr są syntetyczne, a parametry kosztowe i emisyjne są jawnych,
roboczych założeń screeningowych — nie ofertami dostawców ani pomiarami.
Dyspozycja jest regułą priorytetową, a optymalizacja heurystyczna nie daje
gwarancji globalnego optimum. Model nie obejmuje awarii, sieci, przesyłu,
pozwoleń ani pełnego BOM. `LCOE` nie zawiera kary za EUE; osobno raportowany
jest koszt systemu z tą karą.
