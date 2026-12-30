# Combinatorial screening hipotez mieszanin pierwiastkowych

Data: 2026-12-29
Moduł: `energy-sim/rust/src/candidate_screen.rs`
Wykonanie: Rust + Rayon oraz wariant sekwencyjny bez feature'u Rayon.

## Zakres

To jest obliczeniowy screening **nowych kombinacji w tym screeningu**, nie
przeszukiwanie literatury i nie lista reakcji znanych z poprzedniego modułu.
Generator enumeruje mieszaniny dwóch różnych paliw pierwiastkowych z tlenem i
dwoma produktami. Nie testuje pojedynczych reakcji benchmarkowych jako kandydatów.

Wynik referencyjny: **101 kandydatur × 180 scenariuszy = 18 180 wierszy**.
Siatka scenariuszy:

- moce celu: 0,5, 1 i 5 MW,
- temperatury: 298,15; 373,15; 573,15; 773,15 i 1073,15 K,
- ciśnienia: 1, 10, 50 i 100 bar,
- dodatkowa moc zewnętrzna/radiacyjna: 0, 0,1 i 1 MW.

Katalog liczbowy wejściowy jest w `candidate_data/species.csv`. Zawiera wyłącznie
stabilne pierwiastki i związki; uran, pluton i gatunki promieniotwórcze nie są
włączone do generatora. Flagi `toxic` i `hazard` są osobną oceną ryzyka, a nie
twierdzeniem o bezpieczeństwie.

## Metoda obliczeniowa

Dla każdej kombinacji współczynników od 1 do 3 generator:

1. sprawdza bilans atomów dla każdego pierwiastka,
2. normalizuje współczynniki przez największy wspólny dzielnik,
3. usuwa duplikaty niezależnie od kolejności produktów,
4. odrzuca cztery znane sygnatury z poprzedniego screeningu benchmarkowego,
5. oblicza entalpię wydzieloną przez cykl Hess'a:

```text
DeltaH_release = sum(reactant nu * DeltaHf) - sum(product nu * DeltaHf)
```

Dodatnia wartość oznacza egzotermiczny bilans w przyjętym modelu. Gęstość energii
jest liczona względem masy wszystkich reagentów innych niż O2:

```text
rho = DeltaH_release * 1000 / (M_fuels * 3.6e6)  [kWh/kg]
```

Dla mocy elektrycznej celu przy jawnie przyjętej sprawności screeningowej 0,35:

```text
P_chem = P_target / 0.35
n_dot = P_chem * 1e6 / (DeltaH_release * 1000)  [mol reakcji/s]
m_fuels = n_dot * M_fuels * 3600               [kg/h]
P_total = P_chem + P_external
eta_overall = P_target / P_total
```

Emisje CO2, wody i produktów oznaczonych jako toksyczne są bilansem **bezpośrednich
produktów** tej reakcji. Nie jest to pełna ocena cyklu życia, produkcji reagentów,
transportu, magazynowania ani urządzenia.

## Najwyższe gęstości energii pośród kandydatur bez flagi `toxic`

Wartości poniżej pochodzą z niezależnego przeliczenia Python/std lib. Są to
hipotezy bilansowe, nie potwierdzone źródła energii. `Paliwo [kg/h]` dotyczy 1 MW
przy sprawności przyjętej 0,35.

| Kandydat | Równanie | ΔH wydzielona [kJ/mol reakcji] | rho [kWh/kg reagentów] | Paliwo [kg/h] | CO2 [kg/h] |
|---|---|---:|---:|---:|---:|
| candidate_00038 | 3 H2 + 2 B + 3 O2 -> 3 H2O(g) + B2O3 | 1998,978 | 20,068 | 142,376 | 0 |
| candidate_00040 | 3 H2 + 2 Li + 2 O2 -> 3 H2O(g) + Li2O | 1324,278 | 18,457 | 154,797 | 0 |
| candidate_00067 | H2 + 2 B + 2 O2 -> H2O(g) + B2O3 | 1515,326 | 17,807 | 160,450 | 0 |
| candidate_00020 | 2 H2 + C + 2 O2 -> 2 H2O(g) + CO2 | 877,161 | 15,188 | 188,122 | 516,068 |
| candidate_00069 | H2 + 2 Li + O2 -> H2O(g) + Li2O | 840,626 | 14,688 | 194,524 | 0 |
| candidate_00023 | 2 Li + 2 B + 2 O2 -> Li2O + B2O3 | 1872,300 | 14,649 | 195,046 | 0 |
| candidate_00017 | 2 H2 + 2 C + 3 O2 -> 2 H2O(g) + 2 CO2 | 1270,670 | 12,582 | 227,089 | 712,497 |
| candidate_00042 | 3 H2 + Mg + 2 O2 -> 3 H2O(g) + MgO | 1327,078 | 12,145 | 235,255 | 0 |
| candidate_00022 | 2 H2 + Si + 2 O2 -> 2 H2O(g) + SiO2 | 1394,352 | 12,060 | 236,917 | 0 |
| candidate_00078 | Mg + 2 B + 2 O2 -> MgO + B2O3 | 1875,100 | 11,341 | 251,929 | 0 |

W całym zbiorze 75 kandydatur nie ma flagi `toxic`, a 26 ma taką flagę. `toxic=false`
nie oznacza bezpieczeństwa: w flagach mogą nadal występować `flammable`,
`oxidizer`, `reactive`, `caustic` lub `co2`.

## Temperatura, ciśnienie i promieniowanie

W tym pierwszym modelu ΔH jest stałą wartością katalogową. Temperatura i ciśnienie
są zapisywane jako kontekst scenariusza, ale **nie zmieniają entalpii ani kinetyki**.
Nie wolno interpretować identycznych wyników dla różnych T/P jako dowodu ich
niewpływu w rzeczywistości; brakuje tutaj danych ΔCp i modelu kinetycznego.

Dodatkowa moc jest nakładem wejściowym. Nie zwiększa darmowo energii reakcji i nie
zmienia zużycia reagentów w tym modelu. Na przykład dla dowolnej kandydatury przy
1 MW: przy zewnętrznym 0 MW całkowity nakład wynosi 2,857 MW, a przy 1 MW — 3,857 MW;
sprawność całkowita spada z 0,350 do około 0,259.

## Wniosek i następny krok obliczeniowy

Screening wygenerował kandydatury, ale **nie dowiódł nowego typu źródła energii**.
Szczególnie mieszaniny dwóch utlenień mogą być addytywne: cykl Hess'a nie pokazuje,
czy powstał nowy mechanizm, nowy katalizator albo nowy materiał. Ranking nie jest
zatem dowodem odkrycia ani podstawą do eksperymentu.

Kolejny krok powinien być numeryczny: dostarczenie niezależnych danych termodynamicznych
i kinetycznych albo obliczeń kwantowych dla konkretnych struktur, a następnie
walidacja modelu. Bez tego nie ma wiarygodnej podstawy do twierdzenia, że któraś
kandydatura jest nowym, bezpiecznym i ciągłym źródłem dużej mocy.

## Pliki i wykonanie

- pełny screening: `results/candidate-screen.csv`,
- podsumowanie: `results/candidate-screen-summary.csv`,
- referencyjny driver Python: `tests/candidate_screen_reference.py`,
- katalog wejściowy: `candidate_data/species.csv`,
- kod: `rust/src/candidate_screen.rs` i `rust/src/bin/candidate_screen.rs`,
- CI wykonuje `cargo run --release --bin candidate_screen` z Rayonem,
- Actions ENERGY `52665027050` dla commita `b692042`: sukces, w tym testy Rust
  z/without Rayon oraz krok `Candidate screen Python cross-check`,
- artifact `energy-sim-results`: ID `18204158597` (metadane runu).

Lokalnie wyniki referencyjne są generowane poleceniem:

```bash
python3 energy-sim/tests/candidate_screen_reference.py
```

Po zbudowaniu Rust w Actions ten sam driver porównuje wiersze Rust i Python.
