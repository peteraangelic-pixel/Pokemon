//! Godzinowy silnik energy-sim z prostym ABI C.
//!
//! Tablica technologii ma zawsze 7 elementów w kolejności:
//! PV, wiatr, jądro, geotermia, gaz, Li-ion, żelazo-powietrzny.
//! Funkcja batch przyjmuje tablicę konfiguracji i zwraca tablicę metryk;
//! z Rayonem kandydaci są przetwarzani równolegle, bez zmiany ich kolejności.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;

pub mod candidate_screen;
pub mod reaction_screen;

pub const TECH_COUNT: usize = 7;
pub const ABI_VERSION: u32 = 1;

const PV: usize = 0;
const WIND: usize = 1;
const NUCLEAR: usize = 2;
const GEO: usize = 3;
const GAS: usize = 4;
const LIION: usize = 5;
const IRONAIR: usize = 6;
const EPS: f64 = 1e-9;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TechParams {
    pub capex_kw: f64,
    pub capex_kwh: f64,
    pub fixed_om_kw_yr: f64,
    pub fixed_om_kwh_yr: f64,
    pub var_om_mwh: f64,
    pub fuel_mwh: f64,
    pub throughput_var_mwh: f64,
    pub lifetime_yr: f64,
    pub co2_g_kwh: f64,
    pub eff: f64,
    pub availability: f64,
    pub land_km2_mw: f64,
    pub materials_t_mw: f64,
    pub materials_t_mwh: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Caps {
    pub pv: f64,
    pub wind: f64,
    pub nuclear: f64,
    pub geo: f64,
    pub gas: f64,
    pub li_p: f64,
    pub li_e: f64,
    pub fe_p: f64,
    pub fe_e: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Metrics {
    pub gen_pv: f64,
    pub gen_wind: f64,
    pub gen_nuclear: f64,
    pub gen_geo: f64,
    pub gen_gas: f64,
    pub load_mwh: f64,
    pub curtail_mwh: f64,
    pub unserved_mwh: f64,
    pub eue_frac: f64,
    pub deficit_hours: f64,
    pub gas_hours: f64,
    pub li_in_mwh: f64,
    pub li_out_mwh: f64,
    pub li_cycles: f64,
    pub fe_in_mwh: f64,
    pub fe_out_mwh: f64,
    pub fe_cycles: f64,
    pub end_li_soc: f64,
    pub end_fe_soc: f64,
    pub annual_cost_usd: f64,
    pub unserved_cost_usd: f64,
    pub objective_usd: f64,
    pub total_usd: f64,
    pub lcoe_usd_mwh: f64,
    pub system_cost_usd_mwh: f64,
    pub co2_g_kwh: f64,
    pub materials_t: f64,
    pub land_km2: f64,
}

#[derive(Clone)]
struct RequestData {
    solar: Vec<f64>,
    wind: Vec<f64>,
    load: Vec<f64>,
    techs: Vec<TechParams>,
    wacc: f64,
    unserved_usd_mwh: f64,
    initial_soc_fraction: f64,
    passes: u32,
}

fn eta(value: f64) -> f64 {
    if value > 0.0 {
        value.sqrt()
    } else {
        0.0
    }
}

fn charge(soc: f64, energy: f64, power: f64, surplus: f64, efficiency: f64) -> (f64, f64) {
    if energy <= 0.0 || power <= 0.0 || surplus <= 0.0 || efficiency <= 0.0 {
        return (soc, 0.0);
    }
    let room = ((energy - soc) / efficiency).max(0.0);
    let amount = power.min(surplus).min(room);
    (soc + amount * efficiency, amount)
}

fn discharge(soc: f64, power: f64, deficit: f64, efficiency: f64) -> (f64, f64) {
    if power <= 0.0 || deficit <= 0.0 || efficiency <= 0.0 || soc <= 0.0 {
        return (soc, 0.0);
    }
    let amount = power.min(deficit).min((soc * efficiency).max(0.0));
    (soc - amount / efficiency, amount)
}

fn crf(rate: f64, years: f64) -> f64 {
    if years <= 0.0 {
        return 0.0;
    }
    if rate <= 0.0 {
        return 1.0 / years;
    }
    let factor = (1.0 + rate).powf(years);
    rate * factor / (factor - 1.0)
}

fn generation_cost(tech: &TechParams, cap_mw: f64, gen_mwh: f64, rate: f64) -> f64 {
    let cap_kw = cap_mw * 1000.0;
    cap_kw * tech.capex_kw * crf(rate, tech.lifetime_yr)
        + cap_kw * tech.fixed_om_kw_yr
        + gen_mwh * (tech.var_om_mwh + tech.fuel_mwh)
}

fn storage_cost(tech: &TechParams, power_mw: f64, energy_mwh: f64, out_mwh: f64, rate: f64) -> f64 {
    let capex = (power_mw * 1000.0 * tech.capex_kw + energy_mwh * 1000.0 * tech.capex_kwh)
        * crf(rate, tech.lifetime_yr);
    let fixed = power_mw * 1000.0 * tech.fixed_om_kw_yr
        + energy_mwh * 1000.0 * tech.fixed_om_kwh_yr;
    capex + fixed + out_mwh * tech.throughput_var_mwh
}

fn finalize(metrics: &mut Metrics, data: &RequestData, caps: Caps) {
    let rate = data.wacc;
    let mut annual = generation_cost(&data.techs[PV], caps.pv, metrics.gen_pv, rate);
    annual += generation_cost(&data.techs[WIND], caps.wind, metrics.gen_wind, rate);
    annual += generation_cost(&data.techs[NUCLEAR], caps.nuclear, metrics.gen_nuclear, rate);
    annual += generation_cost(&data.techs[GEO], caps.geo, metrics.gen_geo, rate);
    annual += generation_cost(&data.techs[GAS], caps.gas, metrics.gen_gas, rate);
    annual += storage_cost(
        &data.techs[LIION],
        caps.li_p,
        caps.li_e,
        metrics.li_out_mwh,
        rate,
    );
    annual += storage_cost(
        &data.techs[IRONAIR],
        caps.fe_p,
        caps.fe_e,
        metrics.fe_out_mwh,
        rate,
    );

    metrics.annual_cost_usd = annual;
    metrics.unserved_cost_usd = metrics.unserved_mwh * data.unserved_usd_mwh;
    metrics.objective_usd = annual + metrics.unserved_cost_usd;
    metrics.total_usd = metrics.objective_usd;
    let load = metrics.load_mwh;
    metrics.eue_frac = if load > 0.0 {
        metrics.unserved_mwh / load
    } else {
        1.0
    };
    metrics.lcoe_usd_mwh = if load > 0.0 {
        annual / load
    } else {
        f64::INFINITY
    };
    metrics.system_cost_usd_mwh = if load > 0.0 {
        metrics.objective_usd / load
    } else {
        f64::INFINITY
    };

    let co2 = metrics.gen_pv * data.techs[PV].co2_g_kwh
        + metrics.gen_wind * data.techs[WIND].co2_g_kwh
        + metrics.gen_nuclear * data.techs[NUCLEAR].co2_g_kwh
        + metrics.gen_geo * data.techs[GEO].co2_g_kwh
        + metrics.gen_gas * data.techs[GAS].co2_g_kwh
        + metrics.li_out_mwh * data.techs[LIION].co2_g_kwh
        + metrics.fe_out_mwh * data.techs[IRONAIR].co2_g_kwh;
    // MWh * g/kWh dzielone przez MWh daje g/kWh; mnożnik 1000 skraca się.
    metrics.co2_g_kwh = if load > 0.0 { co2 / load } else { f64::INFINITY };

    metrics.materials_t = caps.pv * data.techs[PV].materials_t_mw
        + caps.wind * data.techs[WIND].materials_t_mw
        + caps.nuclear * data.techs[NUCLEAR].materials_t_mw
        + caps.geo * data.techs[GEO].materials_t_mw
        + caps.gas * data.techs[GAS].materials_t_mw
        + caps.li_p * data.techs[LIION].materials_t_mw
        + caps.li_e * data.techs[LIION].materials_t_mwh
        + caps.fe_p * data.techs[IRONAIR].materials_t_mw
        + caps.fe_e * data.techs[IRONAIR].materials_t_mwh;
    metrics.land_km2 = caps.pv * data.techs[PV].land_km2_mw
        + caps.wind * data.techs[WIND].land_km2_mw
        + caps.nuclear * data.techs[NUCLEAR].land_km2_mw
        + caps.geo * data.techs[GEO].land_km2_mw
        + caps.gas * data.techs[GAS].land_km2_mw;
    metrics.li_cycles = if caps.li_e > 0.0 {
        metrics.li_out_mwh / caps.li_e
    } else {
        0.0
    };
    metrics.fe_cycles = if caps.fe_e > 0.0 {
        metrics.fe_out_mwh / caps.fe_e
    } else {
        0.0
    };
}

fn run_year(
    data: &RequestData,
    caps: Caps,
    mut li_soc: f64,
    mut fe_soc: f64,
) -> (Metrics, f64, f64) {
    let n = data.load.len();
    let mut metrics = Metrics {
        load_mwh: data.load.iter().sum(),
        ..Metrics::default()
    };
    let li_ec = eta(data.techs[LIION].eff);
    let li_ed = li_ec;
    let fe_ec = eta(data.techs[IRONAIR].eff);
    let fe_ed = fe_ec;
    let nuclear = caps.nuclear * data.techs[NUCLEAR].availability;
    let geo = caps.geo * data.techs[GEO].availability;
    li_soc = li_soc.min(caps.li_e.max(0.0)).max(0.0);
    fe_soc = fe_soc.min(caps.fe_e.max(0.0)).max(0.0);

    for t in 0..n {
        let g_pv = caps.pv * data.solar[t];
        let g_wind = caps.wind * data.wind[t];
        let load = data.load[t];
        let available = g_pv + g_wind + nuclear + geo;
        metrics.gen_pv += g_pv;
        metrics.gen_wind += g_wind;
        metrics.gen_nuclear += nuclear;
        metrics.gen_geo += geo;

        if available >= load {
            let mut surplus = available - load;
            let (next, amount) = charge(li_soc, caps.li_e, caps.li_p, surplus, li_ec);
            li_soc = next;
            metrics.li_in_mwh += amount;
            surplus -= amount;
            let (next, amount) = charge(fe_soc, caps.fe_e, caps.fe_p, surplus, fe_ec);
            fe_soc = next;
            metrics.fe_in_mwh += amount;
            surplus -= amount;
            metrics.curtail_mwh += surplus.max(0.0);
        } else {
            let mut deficit = load - available;
            let (next, amount) = discharge(li_soc, caps.li_p, deficit, li_ed);
            li_soc = next;
            metrics.li_out_mwh += amount;
            deficit -= amount;
            let (next, amount) = discharge(fe_soc, caps.fe_p, deficit, fe_ed);
            fe_soc = next;
            metrics.fe_out_mwh += amount;
            deficit -= amount;
            let gas_out = caps.gas.min(deficit.max(0.0));
            metrics.gen_gas += gas_out;
            if gas_out > EPS {
                metrics.gas_hours += 1.0;
            }
            deficit -= gas_out;
            let unserved = deficit.max(0.0);
            if unserved > EPS {
                metrics.unserved_mwh += unserved;
                metrics.deficit_hours += 1.0;
            }
        }
    }
    metrics.end_li_soc = li_soc;
    metrics.end_fe_soc = fe_soc;
    finalize(&mut metrics, data, caps);
    (metrics, li_soc, fe_soc)
}

fn simulate(data: &RequestData, caps: Caps) -> Metrics {
    let mut li_soc = data.initial_soc_fraction * caps.li_e;
    let mut fe_soc = data.initial_soc_fraction * caps.fe_e;
    let passes = data.passes.max(1);
    let mut result = Metrics::default();
    for _ in 0..passes {
        let (metrics, next_li, next_fe) = run_year(data, caps, li_soc, fe_soc);
        result = metrics;
        li_soc = next_li;
        fe_soc = next_fe;
    }
    result
}

#[no_mangle]
pub extern "C" fn energy_sim_abi_version() -> u32 {
    ABI_VERSION
}

/// Liczy `count` konfiguracji. Zwraca 0 przy sukcesie, -1 przy błędnych
/// argumentach i -2 gdy panic zostanie przechwycony na granicy FFI.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub extern "C" fn energy_sim_batch(
    solar: *const f64,
    wind: *const f64,
    load: *const f64,
    hours: usize,
    techs: *const TechParams,
    caps: *const Caps,
    count: usize,
    wacc: f64,
    unserved_usd_mwh: f64,
    initial_soc_fraction: f64,
    passes: u32,
    out: *mut Metrics,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if hours == 0
            || count == 0
            || solar.is_null()
            || wind.is_null()
            || load.is_null()
            || techs.is_null()
            || caps.is_null()
            || out.is_null()
        {
            return -1;
        }
        let solar_values = unsafe { slice::from_raw_parts(solar, hours) }.to_vec();
        let wind_values = unsafe { slice::from_raw_parts(wind, hours) }.to_vec();
        let load_values = unsafe { slice::from_raw_parts(load, hours) }.to_vec();
        let tech_values = unsafe { slice::from_raw_parts(techs, TECH_COUNT) }.to_vec();
        let cap_values = unsafe { slice::from_raw_parts(caps, count) }.to_vec();
        let data = RequestData {
            solar: solar_values,
            wind: wind_values,
            load: load_values,
            techs: tech_values,
            wacc,
            unserved_usd_mwh,
            initial_soc_fraction,
            passes,
        };

        #[cfg(feature = "rayon")]
        let results: Vec<Metrics> = {
            use rayon::prelude::*;
            cap_values
                .par_iter()
                .map(|caps| simulate(&data, *caps))
                .collect()
        };
        #[cfg(not(feature = "rayon"))]
        let results: Vec<Metrics> = cap_values
            .iter()
            .map(|caps| simulate(&data, *caps))
            .collect();

        unsafe {
            std::ptr::copy_nonoverlapping(results.as_ptr(), out, count);
        }
        0
    }));
    match result {
        Ok(code) => code,
        Err(_) => -2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(solar: Vec<f64>, wind: Vec<f64>, load: Vec<f64>) -> RequestData {
        let techs = (0..TECH_COUNT)
            .map(|index| TechParams {
                lifetime_yr: 30.0,
                eff: if index == IRONAIR { 0.45 } else { 0.90 },
                availability: 1.0,
                ..TechParams::default()
            })
            .collect();
        RequestData {
            solar,
            wind,
            load,
            techs,
            wacc: 0.07,
            unserved_usd_mwh: 1000.0,
            initial_soc_fraction: 0.5,
            passes: 1,
        }
    }

    #[test]
    fn gas_covers_a_deficit() {
        let data = request(vec![0.0, 0.0], vec![0.0, 0.0], vec![0.5, 0.5]);
        let caps = Caps {
            gas: 1.0,
            ..Caps::default()
        };
        let metrics = simulate(&data, caps);
        assert!((metrics.gen_gas - 1.0).abs() < 1e-9);
        assert!(metrics.unserved_mwh.abs() < 1e-9);
    }

    #[test]
    fn storage_conserves_energy() {
        let data = request(vec![1.0, 0.0], vec![0.0, 0.0], vec![0.5, 0.5]);
        let caps = Caps {
            pv: 1.0,
            li_p: 1.0,
            li_e: 1.0,
            ..Caps::default()
        };
        let metrics = simulate(&data, caps);
        assert!(metrics.unserved_mwh.abs() < 1e-9);
        assert!(metrics.li_in_mwh > 0.0);
        assert!(metrics.li_out_mwh > 0.0);
        let balance = metrics.gen_pv + metrics.li_out_mwh
            - metrics.load_mwh - metrics.curtail_mwh - metrics.li_in_mwh;
        assert!(balance.abs() < 1e-8, "balance={balance}");
    }

    #[test]
    fn abi_version_is_stable() {
        assert_eq!(energy_sim_abi_version(), 1);
    }
}
