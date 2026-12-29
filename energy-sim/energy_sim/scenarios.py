"""Nazwane scenariusze architektury dla centrum o zadanym obciążeniu.

Klucze caps: pv, wind, nuclear, geo, gas [MW]; li_p, li_e, fe_p, fe_e [MW, MWh].
Wartości są punktami startowymi i scenariuszami porównawczymi, nie optymum.
"""
from __future__ import annotations


def _caps(pv=0, wind=0, nuclear=0, geo=0, gas=0, li_p=0, li_e=0, fe_p=0, fe_e=0):
    return {
        "pv": pv, "wind": wind, "nuclear": nuclear, "geo": geo, "gas": gas,
        "li_p": li_p, "li_e": li_e, "fe_p": fe_p, "fe_e": fe_e,
    }


SCENARIOS = {
    "gaz": {
        "name": "Gaz CCGT — referencja",
        "desc": "Tylko gaz; referencja kosztu i emisji.",
        "caps": _caps(gas=110),
    },
    "pv_li": {
        "name": "PV + Li-ion 4 h",
        "desc": "Słoneczny nadmiar i krótki magazyn, bez mocy dyspozycyjnej.",
        "caps": _caps(pv=320, li_p=90, li_e=360),
    },
    "pv_wind_li": {
        "name": "PV + wiatr + Li-ion 4 h",
        "desc": "OZE i krótki magazyn, bez mocy dyspozycyjnej.",
        "caps": _caps(pv=200, wind=150, li_p=80, li_e=320),
    },
    "smr": {
        "name": "Jądro / SMR",
        "desc": "Sama moc podstawowa z założoną dostępnością 92%.",
        "caps": _caps(nuclear=115),
    },
    "smr_pv_li": {
        "name": "SMR + PV + Li-ion",
        "desc": "Jądro jako baza, PV tanio, Li-ion na wyrównanie.",
        "caps": _caps(pv=200, nuclear=70, li_p=60, li_e=240),
    },
    "geo_pv_li": {
        "name": "Geotermia + PV + Li-ion",
        "desc": "Geotermia jako baza, PV tanio, Li-ion na wyrównanie.",
        "caps": _caps(pv=200, geo=90, li_p=60, li_e=240),
    },
    "blok_ai": {
        "name": "Blok Bazowy AI — propozycja",
        "desc": "SMR + PV + wiatr + Li-ion + żelazo-powietrzny + gaz jako rezerwa.",
        "caps": _caps(pv=180, wind=120, nuclear=60, gas=30,
                      li_p=80, li_e=320, fe_p=50, fe_e=5000),
    },
    "oze_fe_gaz": {
        "name": "OZE + żelazo-powietrzny + gaz",
        "desc": "Bez jądra: PV + wiatr + długi magazyn + gaz jako szczyt.",
        "caps": _caps(pv=220, wind=180, gas=60,
                      li_p=60, li_e=240, fe_p=60, fe_e=8000),
    },
    "oze_pv_wind_fe": {
        "name": "OZE + żelazo-powietrzny, bez gazu",
        "desc": "PV + wiatr + długi magazyn, zero paliw kopalnych.",
        "caps": _caps(pv=320, wind=260, li_p=80, li_e=320, fe_p=90, fe_e=12000),
    },
}
