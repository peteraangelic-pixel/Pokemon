# Historyczny screening reakcji chemicznych — bilans energii

> Ten dokument opisuje wcześniejsze benchmarki regresyjne. Aktualne generowanie
> kandydatur mieszaninowych jest opisane w [CANDIDATE_SCREEN.md](CANDIDATE_SCREEN.md).

Data: 2026-12-29  
Moduł: `energy-sim/rust/src/reaction_screen.rs`  
Wykonanie: Rust + Rayon, również wariant sekwencyjny bez feature'u Rayon.

## Zakres i ostrożność

To jest **screening bilansu energii dla znanych reakcji benchmarkowych**, nie
wyszukiwanie nowych materiałów, model kinetyki ani procedura eksperymentalna.
Nie należy na jego podstawie konstruować nieznanych mieszanin ani przeprowadzać
experymentów z promieniowaniem poza odpowiednim laboratorium.

Siatka obejmuje **900 scenariuszy**:

- 5 znanych reakcji benchmarkowych,
- moce celu: 0,5, 1 i 5 MW,
- temperatury: 298,15; 373,15; 573,15; 773,15 i 1073,15 K,
- ciśnienia: 1, 10, 50 i 100 bar,
- dodatkową energię zewnętrzną: 0, 0,1 i 1 MW.

## Model i założenia

Dla mocy elektrycznej celu `P_target`:

```text
P_chem = P_target / eta_electric
n_dot = P_chem * 1e6 / (DeltaH * 1000)       [mol/s]
m_fuel = n_dot * M_fuel * 3600               [kg/h]
m_CO2 = n_dot * m_CO2_per_mol * 3600         [kg/h]
P_total = P_chem + P_external
eta_overall = P_target / P_total
```

- `DeltaH` jest dodatnia jako wartość wydzielonej entalpii i przyjęta jako
  stała wartość standardowa (LHV dla gazów).
- Sprawności elektryczne są jawnymi założeniami screeningowymi, nie danymi
  katalogowymi dla konkretnego urządzenia.
- **Temperatura i ciśnienie są kontekstem scenariusza, nie modelem kinetyki.**
  Nie udajemy, że zmiana tych parametrów automatycznie zwiększa energię reakcji.
- Dodatkowa energia zewnętrzna jest nakładem wejściowym. Nie jest zaliczana jako
  darmowy wkład do reakcji; bez zweryfikowanego modelu sprzężenia promieniowania
  nie można wiarygodnie oszacować jej wpływu na kinetykę.
- Emisje dotyczą samej reakcji. Produkcja paliwa, transport, magazynowanie i
  urządzenia nie są wliczone, więc wynik nie jest pełnym LCA.

## Wyniki referencyjne dla 1 MW

Warunki: 298,15 K, 1 bar, dodatkowa energia 0 MW. Wartości pochodzą z
niezależnego przeliczenia Python; ten sam model Rust/Rayon przeszedł testy i
wykonanie w Actions.

| Reakcja benchmarkowa | Gęstość energii [kWh/kg paliwa] | Sprawność przyjęta | Paliwo [kg/h] | CO₂ [kg/h] | Odpad stały [kg/h] | Ocena |
|---|---:|---:|---:|---:|---:|---|
| H₂ + O₂, ogniwo paliwowe | 33,317 | 0,60 | 50,025 H₂ | 0 | 0 | warunkowo niska emisja lokalna; wodór, magazynowanie i dostawa |
| H₂, spalanie | 33,317 | 0,40 | 75,037 H₂ | 0 | 0 | spalanie; przy powietrzu ryzyko NOx |
| CH₄, spalanie | 13,891 | 0,45 | 159,970 CH₄ | 438,838 | 0 | emisja CO₂ |
| CO, utlenianie | 2,807 | 0,35 | 1018,031 CO | 1599,556 | 0 | toksyczny CO i emisja CO₂ |
| Zn, utlenianie | 1,479 | 0,30 | 2254,483 Zn | 0 | 2806,207 ZnO | zużywalna elektroda i odpad metalowy |

Dla ogniwa wodorowego przy 1 MW powstaje również około **447 kg wody/h**;
nie jest to pełny bilans środowiskowy, ponieważ pomija łańcuch produkcji wodoru.

## Skalowanie mocy

Zużycie paliwa i emisji rosną liniowo z mocą przy stałych założeniach:

| Reakcja | 0,5 MW — paliwo [kg/h] | 1 MW — paliwo [kg/h] | 5 MW — paliwo [kg/h] | CO₂ przy 1 MW [kg/h] |
|---|---:|---:|---:|---:|
| H₂ + O₂, ogniwo paliwowe | 25,012 H₂ | 50,025 H₂ | 250,124 H₂ | 0 |
| CH₄, spalanie | 79,985 CH₄ | 159,970 CH₄ | 799,850 CH₄ | 438,838 |

## Wrażliwość na dodatkową energię

Dla ogniwa wodorowego przy 1 MW, 298,15 K i 1 bar:

| Dodatkowa energia [MW] | Całkowity nakład [MW] | Sprawność całkowita | Zużycie H₂ [kg/h] |
|---:|---:|---:|---:|
| 0,0 | 1,667 | 0,600 | 50,025 |
| 0,1 | 1,767 | 0,566 | 50,025 |
| 1,0 | 2,667 | 0,375 | 50,025 |

To pokazuje bilans, a nie rzekome „przyspieszenie” reakcji: dodatkowa energia
zwiększa nakład, ale nie zmienia zużycia paliwa w tym konserwatywnym modelu.

## Wniosek

Żaden z pięciu benchmarków nie spełnia jednocześnie warunków: bardzo duża gęstość
energii, zerowy szkodliwy wpływ, kompaktowa objętość i ciągła duża moc. **Ogniwo
wodorowe jest jedynym warunkowo niskoemisyjnym w miejscu reakcji benchmarkiem,
ale wymaga osobno rozwiązanego łańcucha wodoru.** Wynik nie jest dowodem istnienia
nowej, lepszej niż jądrowa kombinacji chemicznej.

## Pliki i wykonanie CI

- pełny screening: `results/reaction-screen.csv` (900 wierszy),
- podsumowanie: `results/reaction-screen-summary.csv`,
- referencyjne pliki Python: `results/validation/reaction-screen-python.csv` i
  `results/validation/reaction-screen-python-summary.csv`,
- kod: `rust/src/reaction_screen.rs` i `rust/src/bin/reaction_screen.rs`,
- Actions ENERGY: `52663407232` — sukces, w tym Rust/Rayon i screening,
- główny CI: `52663407230` — sukces,
- artifact `energy-sim-results`: ID `18205575086`.

Kolejny sensowny krok to dostarczenie kuratorowanej bazy reakcji z danymi
termodynamicznymi, kinetycznymi, toksykologicznymi i ograniczeniami bezpieczeństwa.
Dopiero wtedy można rozszerzyć screening o rzeczywisty wpływ temperatury,
ciśnienia i promieniowania oraz przejść do niezależnych testów laboratoryjnych.
