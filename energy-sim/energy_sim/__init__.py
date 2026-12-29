"""energy-sim — otwarty model zasilania centrum AI 24/7.

Pakiet liczy godzinowy bilans mocy dla PV, wiatru, jądra/SMR, geotermii,
gazu, Li-ion i żelazo-powietrznego. Python stdlib jest fallbackiem; opcjonalny
silnik Rust/Rayon jest dostępny przez FFI. `battery-sim` dostarcza kontekst
chemii akumulatora, a ten pakiet modeluje system, nie waliduje ogniwa.
"""

__version__ = "0.2.0"
