# Pokemon

## Audyt projektu baterii — 2026-11-01

Pełny audyt, wykryte błędy modelu, wyniki odtworzonych prób, źródła naukowe i instrukcje dla kolejnego AI: [audyt-2026-11-01/README.md](audyt-2026-11-01/README.md).

Historyczne portfolio i pitch należy czytać razem z audytem; publikacja nie naprawia jeszcze modelu ani nie potwierdza parametrów fizycznych ogniw.

## Poprawki modelu v0.2.0

[Zmiany, testy i wyniki 2880 konfiguracji](battery-sim/ZMIANY_V02.md). Model nadal wymaga kalibracji i badan fizycznych; historyczne portfolio nie jest potwierdzeniem przewagi rynkowej.

## System zasilania centrów AI

[energy-sim](energy-sim/README.md) to osobny, godzinowy model mieszanki źródeł i magazynów dla centrum AI 24/7. Zawiera backend Rust/Rayon z FFI oraz fallback Python/multiprocessing; wyniki i ograniczenia są opisane w jego README.
