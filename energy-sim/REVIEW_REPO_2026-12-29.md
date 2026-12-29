# Przegląd repo i zdalnych gałęzi — 2026-12-29

Przegląd wykonany przez `gh`/GitHub API dla konta `peteraangelic-pixel`.
Nie przełączano lokalnej gałęzi `arena/5b3e258f-pokemon` i nie modyfikowano
innych repo. Zewnętrzny kod jest źródłem wzorców, nie automatycznie zatwierdzoną
walidacją ani instrukcją do wykonania.

## Najważniejsze znaleziska

| Repo / gałąź | Co zawiera | Co jest użyteczne dla ENERGY |
|---|---|---|
| `quantlab`, `arena/evolve_bots.py` | populacja 48, elita 8, 12 pokoleń, mutacje gaussowskie; osobne TRAIN/OOS i kontrola na losowym szumie | zasada selekcji elit, kontroli overfittingu i walidacji na danych nieużytych do ewolucji |
| `Pokemon@arena/ed5c3b0d-pokemon`, `energy-island/` | dokładnie 40 pokoleń × 500 osobników, top 12 rodziców, malejąca skala mutacji, `par_iter()` Rayon; HTGR+TPV+ORC+bateria | najbliższy wzorzec cyklu ewolucyjnego i równoległej oceny; nie przenoszono fizyki bez testów |
| `Pokemon@arena/8560a56a-pokemon` i `arena/a450b00f-pokemon` | `evolve_gen8.py`, `evolve_tempo.rs`, FFI do biblioteki, multiprocessing/Rayon i workflow ewolucji | wzorzec łączenia Python FFI z równoległym Rust |
| `WIatrowe@arena/2ffd9cb1-wiatrowe` | 17 koncepcji wiatrowych, 70 wariantów, Rust+Rayon, referencyjny Python, checksum, benchmark i publikacja wyników w CI | wzorzec podwójnej implementacji, parzystości i benchmarku |
| `C_Rust` | Rust `cdylib`, Python `ctypes`, osobny binding PyO3 i testy differential w CI | wzorzec testowania rzeczywistego FFI, nie tylko fallbacku |
| `Kaggle-breast` | Rust/Rayon przez `ctypes`, fallback NumPy, testy parzystości i kontrola artefaktów | wzorzec bezpiecznego fallbacku i niecommittowania binariów |
| `CPython-json` | matrix wariantów, paired benchmark i `$GITHUB_STEP_SUMMARY` | wzorzec czytelnych podsumowań CI |

W zdalnym `energy-island` workflow zakończył się sukcesem (m.in. run
`52577365841`), ale sam fakt zielonego CI nie dowodzi poprawności fizyki,
kosztów ani komercyjnej przewagi. Podobnie wyniki `WIatrowe` są traktowane jako
historyczne/material do dalszej weryfikacji, nie jako źródło gotowych parametrów
dla obecnego modelu.

## Wdrożone w bieżącej gałęzi

- `energy_sim/evolution.py`: genomy mocy i czasów magazynów, elita, krzyżowanie,
  mutacje ze zmniejszającą się skalą, deterministyczne ziarno.
- Każde pokolenie korzysta z wspólnego backendu partii: Rust/Rayon przez FFI albo
  Python/multiprocessing.
- `optimize` i `all` używają ewolucji; powstają `evolution_*_history.csv`,
  `evolution_*_top.csv` i `evolution_*.json`.
- Testy sprawdzają determinizm sequential/multiprocessing oraz zgodność FFI z
  referencyjnym Python.

## Pozostałe repo

Przejrzane listy repo i drzewa obejmują także `NASK`, `Smak-Domu-Konkurs`,
`KonkursyMat`, `riemann`, `sqlite_ultra`, `Arlity_sofas` i `CPython-json`.
Nie znalazłem tam innego gotowego modelu zasilania AI, który należałoby
bezpośrednio łączyć z `energy-sim`; ich istotne dla CI wzorce są opisane powyżej.

## Fale

W przeglądniętych drzewach nie znalazłem gotowego modułu energii fal. Ocena i
warunki ewentualnego scenariusza są w [WAVE_ENERGY.md](WAVE_ENERGY.md).
