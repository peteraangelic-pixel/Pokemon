use crate::physics::{bottoming_orc_efficiency, simulate_tpv, TpvParams};

#[derive(Clone, Debug)]
pub struct IslandConfig {
    /// Stała moc termiczna rdzenia (np. HTGR/MMR) [MW_th]
    pub core_thermal_mw: f64,
    /// Parametry konwertera TPV
    pub tpv: TpvParams,
    /// Ułamek Carnota dla dolnego stopnia ORC (np. 0.45 - 0.60)
    pub orc_carnot_fraction: f64,
    /// Temperatura otoczenia / chłodzenia [K]
    pub t_amb_k: f64,
    /// Pojemność magazynu termicznego TES [MWh_th]
    pub tes_capacity_mwh: f64,
    /// Pojemność bufora bateryjnego DC [MWh_el]
    pub battery_capacity_mwh: f64,
    /// Maksymalna moc ładowania/rozładowania baterii [MW_el] (np. C-rate * pojemność)
    pub battery_max_power_mw: f64,
    /// Sprawność jednostronna baterii (charge = discharge = sqrt(round_trip))
    pub battery_one_way_eff: f64,
    /// Szczytowe zapotrzebowanie klastra AI [MW_el]
    pub ai_peak_load_mw: f64,
}

#[derive(Clone, Debug)]
pub struct IslandResult {
    pub tpv_eff: f64,
    pub orc_eff: f64,
    pub combined_eff: f64,
    pub base_electric_mw: f64,
    pub effective_pue: f64,
    pub lcoe_it_usd_per_mwh: f64,
    pub unserved_energy_mwh: f64,
    pub curtailed_heat_mwh: f64,
    pub battery_efc_per_day: f64,
    pub min_battery_soc: f64,
    pub passed: bool,
}

/// Generuje syntetyczny, realistyczny profil obciążenia mega-centrum AI (24h, krok 1 min = 1440 pkt):
/// - bazowy trening ~ 75% peak
/// - gwałtowne piki 100% (all-reduce / RL rollout)
/// - spadki do 35% podczas checkpointingu / ewaluacji
pub fn ai_cluster_load_mw(minute: usize, peak_mw: f64) -> f64 {
    let m = minute % 1440;
    let phase = (m as f64) / 60.0; // godziny 0..24

    // Cykl treningowy co ~90 minut: 10 min checkpoint (35%), 65 min trening (80%), 15 min burst (100%)
    let cycle = m % 90;
    let base_frac = if cycle < 10 {
        0.35
    } else if cycle < 75 {
        0.80
    } else {
        1.00
    };

    // Dodatkowa modulacja dobowa (np. ruch inferencyjny w dzień)
    let diurnal = 0.05 * (2.0 * std::f64::consts::PI * (phase - 6.0) / 24.0).sin();
    (peak_mw * (base_frac + diurnal)).clamp(0.2 * peak_mw, peak_mw)
}

pub fn simulate_island_24h(cfg: &IslandConfig) -> IslandResult {
    let tpv_out = simulate_tpv(&cfg.tpv);
    let orc_eff = bottoming_orc_efficiency(cfg.tpv.t_cell_k, cfg.t_amb_k, cfg.orc_carnot_fraction);

    // Łączna sprawność kaskady: TPV + (1 - TPV) * ORC
    let combined_eff = tpv_out.efficiency + (1.0 - tpv_out.efficiency) * orc_eff;
    let base_electric_mw = cfg.core_thermal_mw * combined_eff;

    let dt_h = 1.0 / 60.0; // 1 minuta
    let mut tes_mwh = cfg.tes_capacity_mwh * 0.5;
    let mut bat_mwh = cfg.battery_capacity_mwh * 0.6;
    let mut min_soc = 0.6;

    let mut unserved_mwh = 0.0;
    let mut curtailed_heat_mwh = 0.0;
    let mut bat_throughput_mwh = 0.0;

    for minute in 0..1440 {
        let load_mw = ai_cluster_load_mw(minute, cfg.ai_peak_load_mw);

        // 1. Rdzeń dostarcza stałą moc elektryczną base_electric_mw
        let net_mw = base_electric_mw - load_mw;

        if net_mw >= 0.0 {
            // Nadmiar mocy elektrycznej: ładujemy baterię, reszta może iść do TES (grzałki/magazyn)
            let bat_space = (cfg.battery_capacity_mwh - bat_mwh).max(0.0);
            let max_charge_mw = cfg.battery_max_power_mw.min(bat_space / (dt_h * cfg.battery_one_way_eff));
            let charge_mw = net_mw.min(max_charge_mw);
            bat_mwh += charge_mw * dt_h * cfg.battery_one_way_eff;
            bat_throughput_mwh += charge_mw * dt_h;

            let rem_mw = net_mw - charge_mw;
            if rem_mw > 0.0 {
                let tes_space = (cfg.tes_capacity_mwh - tes_mwh).max(0.0);
                let to_tes = (rem_mw * dt_h).min(tes_space);
                tes_mwh += to_tes;
                curtailed_heat_mwh += (rem_mw * dt_h - to_tes).max(0.0);
            }
        } else {
            // Deficyt mocy: najpierw rozładowujemy baterię DC (natychmiastowa odpowiedź)
            let deficit_mw = -net_mw;
            let max_dis_mw = cfg.battery_max_power_mw.min((bat_mwh * cfg.battery_one_way_eff) / dt_h);
            let dis_mw = deficit_mw.min(max_dis_mw);
            bat_mwh -= (dis_mw * dt_h) / cfg.battery_one_way_eff;
            bat_throughput_mwh += dis_mw * dt_h;

            let rem_deficit_mw = deficit_mw - dis_mw;
            if rem_deficit_mw > 0.0 {
                // Awaryjnie wsparcie z TES przez ORC (ograniczone sprawnością dolną)
                let max_tes_el_mw = (tes_mwh * orc_eff) / dt_h;
                let from_tes_el = rem_deficit_mw.min(max_tes_el_mw);
                tes_mwh -= (from_tes_el * dt_h) / orc_eff.max(0.05);
                let still_unserved = rem_deficit_mw - from_tes_el;
                if still_unserved > 1e-6 {
                    unserved_mwh += still_unserved * dt_h;
                }
            }
        }

        let soc = if cfg.battery_capacity_mwh > 0.0 {
            bat_mwh / cfg.battery_capacity_mwh
        } else {
            0.0
        };
        if soc < min_soc {
            min_soc = soc;
        }
    }

    let efc_per_day = if cfg.battery_capacity_mwh > 0.0 {
        bat_throughput_mwh / (2.0 * cfg.battery_capacity_mwh)
    } else {
        0.0
    };

    let passed = unserved_mwh <= 1e-3 && min_soc >= 0.05;

    // Chłodzenie absorpcyjne napędzane ciepłem resztkowym z ORC obniża efektywne PUE z 1.15 do ~1.03
    let effective_pue = 1.03;

    // Model ekonomiczny LCOE_IT ($/MWh dostarczone do GPU, z uwzględnieniem PUE i żywotności baterii)
    // Założenia seryjne (NOAK):
    // - Rdzeń HTGR/MMR: 1400 $/kW_th, żywotność 40 lat (CRF ~ 0.065)
    // - TPV (powierzchnia czynna): 1200 $/m^2, żywotność 20 lat (CRF ~ 0.085)
    // - ORC: 1100 $/kW_el_orc, żywotność 25 lat (CRF ~ 0.075)
    // - TES: 22 $/kWh_th, żywotność 30 lat (CRF ~ 0.070)
    // - Bateria DC: 140 $/kWh_el, wymiana co max(15 lat, 4500 EFC / (EFC_day * 365))
    let tpv_elec_mw = cfg.core_thermal_mw * tpv_out.efficiency;
    let tpv_area_m2 = if tpv_out.power_density_w_m2 > 1.0 {
        (tpv_elec_mw * 1e6) / tpv_out.power_density_w_m2
    } else {
        1e9
    };
    let orc_elec_mw = (cfg.core_thermal_mw * (1.0 - tpv_out.efficiency)) * orc_eff;

    let capex_core_yr = cfg.core_thermal_mw * 1000.0 * 1400.0 * 0.065;
    let capex_tpv_yr = tpv_area_m2 * 1200.0 * 0.085;
    let capex_orc_yr = orc_elec_mw * 1000.0 * 1100.0 * 0.075;
    let capex_tes_yr = cfg.tes_capacity_mwh * 1000.0 * 22.0 * 0.070;

    let bat_life_years = if efc_per_day > 1e-4 {
        (4500.0 / (efc_per_day * 365.0)).clamp(2.0, 15.0)
    } else {
        15.0
    };
    let bat_crf = (1.0 / bat_life_years) + 0.04;
    let capex_bat_yr = cfg.battery_capacity_mwh * 1000.0 * 140.0 * bat_crf;

    // Paliwo jądrowe + O&M (~10 $/MWh_th * 0.35 + stałe O&M 2.5% CAPEX)
    let fuel_om_yr = cfg.core_thermal_mw * 8760.0 * 4.5 + 0.025 * (capex_core_yr / 0.065);
    let total_annual_cost = capex_core_yr + capex_tpv_yr + capex_orc_yr + capex_tes_yr + capex_bat_yr + fuel_om_yr;

    // Roczna energia dostarczona do klastra IT (MWh_IT/rok)
    let daily_load_mwh: f64 = (0..1440).map(|m| ai_cluster_load_mw(m, cfg.ai_peak_load_mw) * dt_h).sum();
    let annual_it_mwh = (daily_load_mwh * 365.0) / effective_pue;
    let lcoe_it_usd_per_mwh = if passed && annual_it_mwh > 1.0 {
        total_annual_cost / annual_it_mwh
    } else {
        9999.0
    };

    IslandResult {
        tpv_eff: tpv_out.efficiency,
        orc_eff,
        combined_eff,
        base_electric_mw,
        effective_pue,
        lcoe_it_usd_per_mwh,
        unserved_energy_mwh: unserved_mwh,
        curtailed_heat_mwh,
        battery_efc_per_day: efc_per_day,
        min_battery_soc: min_soc,
        passed,
    }
}
