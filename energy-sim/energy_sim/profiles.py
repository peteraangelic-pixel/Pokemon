"""Deterministyczne, syntetyczne profile godzinowe (8760 h).

To model scenariuszowy, nie dane pomiarowe: geometria Słońca i AR(1) dla
chmur/wiatru. Profile są normalizowane do zadanego średniego CF; po clampowaniu
sprawdzamy ponownie średnią, aby nie zmniejszać jej niezamierzenie.
"""
from __future__ import annotations

import math
import random

HOURS_PER_YEAR = 8760
DAYS_PER_YEAR = 365


def _clamp(x: float, lo: float, hi: float) -> float:
    return lo if x < lo else hi if x > hi else x


def _normalize(values, target_mean: float, lo=None, hi=None):
    if not values:
        return []
    if target_mean < 0.0:
        raise ValueError("target_mean must be non-negative")
    vals = list(values)
    if lo is not None or hi is not None:
        lower = -math.inf if lo is None else lo
        upper = math.inf if hi is None else hi
        vals = [_clamp(v, lower, upper) for v in vals]
    for _ in range(16):
        mean = sum(vals) / len(vals)
        if mean <= 0.0:
            if target_mean == 0.0:
                return [0.0] * len(vals)
            raise ValueError("cannot normalize an all-zero profile")
        scale = target_mean / mean
        vals = [v * scale for v in vals]
        if lo is not None or hi is not None:
            lower = -math.inf if lo is None else lo
            upper = math.inf if hi is None else hi
            vals = [_clamp(v, lower, upper) for v in vals]
        new_mean = sum(vals) / len(vals)
        if abs(new_mean - target_mean) <= 1e-12 * max(1.0, target_mean):
            break
    return vals


def solar_profile(
    lat_deg: float = 35.0,
    target_cf: float = 0.20,
    seed: int = 11,
    cloud_rho: float = 0.85,
    cloud_sigma: float = 0.18,
    cloud_mean: float = 0.78,
):
    """Godzinowy CF PV; geometria deklinacji i AR(1) przepuszczalności chmur."""
    if not -90.0 <= lat_deg <= 90.0:
        raise ValueError("lat_deg must be in [-90, 90]")
    rng = random.Random(seed)
    sd = cloud_sigma * math.sqrt(max(0.0, 1.0 - cloud_rho * cloud_rho))
    cloud = cloud_mean
    raw = []
    phi = math.radians(lat_deg)
    for t in range(HOURS_PER_YEAR):
        d = t // 24
        h = t % 24
        decl = math.radians(23.44) * math.sin(2.0 * math.pi * (284.0 + d) / 365.0)
        omega = math.radians(15.0 * (h + 0.5 - 12.0))
        cos_zenith = (
            math.sin(phi) * math.sin(decl)
            + math.cos(phi) * math.cos(decl) * math.cos(omega)
        )
        clear = max(0.0, cos_zenith)
        cloud = cloud_mean + cloud_rho * (cloud - cloud_mean) + sd * rng.gauss(0.0, 1.0)
        cloud = _clamp(cloud, 0.15, 1.0)
        raw.append(clear * cloud)
    return _normalize(raw, target_cf, lo=0.0, hi=1.0)


def wind_profile(
    target_cf: float = 0.35,
    seed: int = 23,
    rho: float = 0.80,
    sigma: float = 0.12,
    seasonal_amp: float = 0.25,
    diurnal_amp: float = 0.10,
):
    """Godzinowy CF wiatru: AR(1) z sezonowością i dobowym cyklem."""
    rng = random.Random(seed)
    sd = sigma * math.sqrt(max(0.0, 1.0 - rho * rho))
    x = target_cf
    out = []
    for t in range(HOURS_PER_YEAR):
        d = t // 24
        h = t % 24
        seasonal = 1.0 + seasonal_amp * math.cos(2.0 * math.pi * (d - 15.0) / 365.0)
        diurnal = 1.0 + diurnal_amp * math.sin(2.0 * math.pi * (h - 14.0) / 24.0)
        mu = target_cf * seasonal * diurnal
        x = mu + rho * (x - mu) + sd * rng.gauss(0.0, 1.0)
        out.append(_clamp(x, 0.02, 0.95))
    return _normalize(out, target_cf, lo=0.0, hi=1.0)


def load_profile(
    base_mw: float = 100.0,
    seed: int = 5,
    diurnal: float = 0.03,
    weekly: float = 0.02,
    noise: float = 0.01,
):
    """Obciążenie centrum AI; średnia roczna jest równa base_mw."""
    if base_mw < 0.0:
        raise ValueError("base_mw must be non-negative")
    rng = random.Random(seed)
    out = []
    for t in range(HOURS_PER_YEAR):
        d = t // 24
        h = t % 24
        value = (
            1.0
            + diurnal * math.sin(2.0 * math.pi * (h - 9.0) / 24.0)
            + weekly * math.sin(2.0 * math.pi * d / 7.0)
            + noise * rng.gauss(0.0, 1.0)
        )
        out.append(base_mw * value)
    return _normalize(out, base_mw)


def make_profiles(
    load_mw: float = 100.0,
    solar_cf: float = 0.20,
    wind_cf: float = 0.35,
    lat_deg: float = 35.0,
    seed: int = 1,
):
    """Zestaw profili o wspólnym ziarnie i długości 8760 godzin."""
    return {
        "solar": solar_profile(lat_deg=lat_deg, target_cf=solar_cf, seed=seed * 1000 + 11),
        "wind": wind_profile(target_cf=wind_cf, seed=seed * 1000 + 23),
        "load_mw": load_profile(base_mw=load_mw, seed=seed * 1000 + 5),
        "load_mw_base": load_mw,
    }
