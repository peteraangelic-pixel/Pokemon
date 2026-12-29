# Fale oceanu — czy warto dodać do ENERGY?

## Werdykt

**Tak jako osobny, opcjonalny scenariusz przybrzeżny; nie jako domyślne źródło
firmowej mocy dla centrum AI.** Fale mogą uzupełniać PV/wiatru i zmniejszać
zapotrzebowanie na część magazynów, ale nie zastępują automatycznie SMR,
geotermii ani rezerwy. Dla lokalizacji śródlądowej, takiej jak Poznań, nie ma
sensu dodawać fal bez konkretnego lokalizacyjnego przypadku i danych.

## Co mówią źródła

Przegląd [1] opisuje duży teoretyczny zasób i przewidywalność średniej mocy,
ale jednocześnie wysoki, silnie zależny od lokalizacji LCOE oraz bariery
niezawodności: sztormy, instalacja offshore, konserwacja i integralność
konstrukcji. Przytaczany w przeglądzie zakres szacunków LCOE wynosi około
300–1200 €/MWh; nie jest to uniwersalna cena ani oferta dla konkretnego WEC.

[1]: https://www.mdpi.com/2077-1312/14/19/1777
(„Wave Energy Converters: A State-of-the-Art Review of Wave-Activated Body
Technologies”, J. Mar. Sci. Eng. 2026, 14(19), 1777; strona pobrana 2026-12-29).

Nie wykorzystujemy jako dowodu promocji koncepcji „data center na falach”;
takie materiały nie zastępują pomiarów zasobu, macierzy mocy WEC ani analizy
kosztów i dostępności.

## Co byłoby potrzebne przed dodaniem `wave` do modelu

1. **Lokalizacja i klimat:** boja/pomiary lub wiarygodny profil fal godzinowych
   (wysokość, okres, kierunek) dla 8760 h.
2. **Konwerter:** macierz mocy WEC, sprawność PTO, dostępność, przetrwanie
   sztormów, degradacja i konserwacja.
3. **Pełny koszt:** CAPEX/O&M wraz z cumowaniem, kablem, stacją, BOS i
   wycofaniem z eksploatacji; osobne ryzyko technologiczne.
4. **System:** straty przesyłu, PUE, magazyny i firma rezerwa; EUE musi być
   liczone z rzeczywistym profilem, nie z samym średnim CF.
5. **Środowisko i pozwolenia:** oddziaływanie na ekosystem, hałas, bezpieczeństwo
   żeglugi i wymagania regulacyjne.

## Rekomendowana integracja

Dodać `wave` jako zmienną technologię z domyślną mocą zero i osobnym scenariuszem
przybrzeżnym, dopiero po dostarczeniu powyższych danych. Nie należy zastępować
nią SMR/geotermii ani ukrywać niepewności w jednym stałym współczynniku CF.
