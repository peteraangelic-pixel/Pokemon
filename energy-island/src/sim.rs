use crate::physics::{bottoming_orc_efficiency, simulate_tpv, TpvParams};

#[derive(Clone, Copy, Debug)]
pub struct BatteryChem {
    pub name: &'static str,
    pub capex_usd_kwh: f64,
    pub cycle_life_efc: f64,
    pub one_way_eff: f64,
    pub max_c_rate: f64,
}

pub const BATTERY_CHEMS: [BatteryChem; 4] = [
    BatteryChem { name: "LFP-Ind", capex_usd_kwh: 115.0, cycle_life_efc: 5500.0, one_way_eff: 0.955, max_c_rate: 1.5 },
    BatteryChem { name: "NMC-HP",  capex_usd_kwh: 155.0, cycle_life_efc: 2500.0, one_way_eff: 0.965, max_c_rate: 3.0 },
    BatteryChem { name: "DRX-Sim", capex_usd_kwh: 135.0, cycle_life_efc: 4000.0, one_way_eff: 0.960, max_c_rate: 2.0 },
    BatteryChem { name: "SSB-HT",  capex_usd_kwh: 175.0, cycle_life_efc: 7000.0, one_way_eff: 0.970, max_c_rate: 2.5 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimarySource {
    HtgrTpvSco2,
    GasTpvSco2,
    AgsGeothermal,
    FusionMhd,
}

impl PrimarySource {
    pub fn name(&self) -> &'static str {
        match self {
            PrimarySource::HtgrTpvSco2 => "HTGR-TPV-sCO2",
            PrimarySource::GasTpvSco2 => "GAS-TPV-sCO2",
            PrimarySource::AgsGeothermal => "AGS-Geothermal",
            PrimarySource::FusionMhd => "Fusion-MHD",
        }
    }
    pub fn from_idx(idx: usize) -> Self {
        match idx % 4 {
            0 => PrimarySource::HtgrTpvSco2,
            1 => PrimarySource::GasTpvSco2,
            2 => PrimarySource::AgsGeothermal,
            _ => PrimarySource::FusionMhd,
        }
    }
    /// Wszystkie źródła (do raportów best-per-source)
    pub fn all() -> [PrimarySource; 4] {
        [
            PrimarySource::HtgrTpvSco2,
            PrimarySource::GasTpvSco2,
            PrimarySource::AgsGeothermal,
            PrimarySource::FusionMhd,
        ]
    }
    /// Szacowany czas budowy do pierwszego prądu [lata] - kluczowa przewaga wariantu gazowego
    pub fn build_years(&self) -> f64 {
        match self {
            PrimarySource::HtgrTpvSco2 => 5.0,
            PrimarySource::GasTpvSco2 => 2.0,
            PrimarySource::AgsGeothermal => 4.0,
            PrimarySource::FusionMhd => 8.0,
        }
    }
    /// Emisja CO2 z spalania gazu ziemnego [tCO2 / MWh_th] (0 dla jądra/geotermii/fuzji)
    pub fn co2_t_per_mwh_th(&self) -> f64 {
        match self {
            PrimarySource::GasTpvSco2 => 0.202,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct IslandConfig {
    /// Typ źródła pierwotnego
    pub source: PrimarySource,
    /// Stała moc termiczna źródła [MW_th]
    pub core_thermal_mw: f64,
    /// Ułamek ciepła rdzenia kierowany do TPV (reszta idzie bezpośrednio do turbiny sCO2/ORC) [0.1..0.95]
    pub tpv_heat_share: f64,
    /// Parametry konwertera TPV
    pub tpv: TpvParams,
    /// Ułamek Carnota dla turbiny sCO2/ORC (np. 0.55 - 0.65)
    pub orc_carnot_fraction: f64,
    /// Temperatura otoczenia / chłodzenia [K]
    pub t_amb_k: f64,
    /// Pojemność magazynu termicznego TES [MWh_th]
    pub tes_capacity_mwh: f64,
    /// Pojemność bufora bateryjnego DC [MWh_el]
    pub battery_capacity_mwh: f64,
    /// Maksymalna moc ładowania/rozładowania baterii [MW_el]
    pub battery_max_power_mw: f64,
    /// Chemia baterii z battery-sim
    pub battery_chem: BatteryChem,
    /// Szczytowe zapotrzebowanie klastra AI [MW_el]
    pub ai_peak_load_mw: f64,
    /// Cena gazu [USD/MWh_th] (używana tylko przez GasTpvSco2)
    pub gas_usd_mwh_th: f64,
    /// Cena CO2 [USD/t] (używana tylko przez GasTpvSco2)
    pub co2_usd_t: f64,
    /// Mnożnik CAPEX rdzenia (1.0 = wartości bazowe)
    pub capex_factor: f64,
    /// Minimalny SoC baterii wymagany, by konfiguracja przeszła (margines N-1)
    pub min_soc_req: f64,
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
    /// Całkowity CAPEX wyspy [USD] (rdzeń + TPV + ORC + TES + bateria)
    pub capex_total_usd: f64,
    /// Czas budowy [lata]
    pub build_years: f64,
    /// Roczna emisja CO2 [t/rok] (tylko wariant gazowy)
    pub co2_t_per_year: f64,
    /// Koszt paliwa na MWh_IT [USD/MWh_IT]
    pub fuel_usd_per_mwh_it: f64,
    /// Roczny koszt całkowity [USD/rok]
    pub annual_cost_usd: f64,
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
    let sco2_eff = bottoming_orc_efficiency(900.0, cfg.t_amb_k, cfg.orc_carnot_fraction);

    let (tpv_elec_mw, orc_elec_mw, tpv_eff_res, orc_eff_res) = match cfg.source {
        PrimarySource::HtgrTpvSco2 | PrimarySource::GasTpvSco2 => {
            // HTGR i gazowa turbina/palnik: ta sama fizyka TPV + sCO2.
            // Różnica jest tylko ekonomiczna (CAPEX, paliwo, CO2, czas budowy) - patrz niżej.
            let te = cfg.core_thermal_mw * cfg.tpv_heat_share * tpv_out.efficiency;
            let oe = cfg.core_thermal_mw * (1.0 - cfg.tpv_heat_share) * sco2_eff;
            (te, oe, tpv_out.efficiency, sco2_eff)
        }
        PrimarySource::AgsGeothermal => {
            // Głęboka geotermia zamknięta (~550 K): brak TPV, czyste ORC niskotemperaturowe
            let ags_eff = bottoming_orc_efficiency(550.0, cfg.t_amb_k, cfg.orc_carnot_fraction);
            (0.0, cfg.core_thermal_mw * ags_eff, 0.0, ags_eff)
        }
        PrimarySource::FusionMhd => {
            // Fuzja + bezpośrednia konwersja MHD (DC) + cykl parowy/sCO2
            let mhd_eff = 0.28;
            let steam_eff = 0.24;
            (
                cfg.core_thermal_mw * mhd_eff,
                cfg.core_thermal_mw * steam_eff,
                mhd_eff,
                steam_eff,
            )
        }
    };

    let base_electric_mw = tpv_elec_mw + orc_elec_mw;
    let combined_eff = base_electric_mw / cfg.core_thermal_mw.max(1.0);
    let orc_eff = orc_eff_res;

    let one_way_eff = cfg.battery_chem.one_way_eff;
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
            let bat_space = (cfg.battery_capacity_mwh - bat_mwh).max(0.0);
            let max_charge_mw = cfg.battery_max_power_mw.min(bat_space / (dt_h * one_way_eff));
            let charge_mw = net_mw.min(max_charge_mw);
            bat_mwh += charge_mw * dt_h * one_way_eff;
            bat_throughput_mwh += charge_mw * dt_h;

            let rem_mw = net_mw - charge_mw;
            if rem_mw > 0.0 {
                let tes_space = (cfg.tes_capacity_mwh - tes_mwh).max(0.0);
                let to_tes = (rem_mw * dt_h).min(tes_space);
                tes_mwh += to_tes;
                curtailed_heat_mwh += (rem_mw * dt_h - to_tes).max(0.0);
            }
        } else {
            let deficit_mw = -net_mw;
            let max_dis_mw = cfg.battery_max_power_mw.min((bat_mwh * one_way_eff) / dt_h);
            let dis_mw = deficit_mw.min(max_dis_mw);
            bat_mwh -= (dis_mw * dt_h) / one_way_eff;
            bat_throughput_mwh += dis_mw * dt_h;

            let rem_deficit_mw = deficit_mw - dis_mw;
            if rem_deficit_mw > 0.0 {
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

    let passed = unserved_mwh <= 1e-3 && min_soc >= cfg.min_soc_req;

    // Chłodzenie absorpcyjne napędzane ciepłem resztkowym z ORC obniża efektywne PUE z 1.15 do ~1.03
    let effective_pue = 1.03;

    // Model ekonomiczny LCOE_IT ($/MWh dostarczone do GPU, z uwzględnieniem PUE i żywotności baterii)
    // Założenia seryjne (NOAK):
    // - Rdzeń HTGR/MMR: 1400 $/kW_th, żywotność 40 lat (CRF ~ 0.065)
    // - TPV (powierzchnia czynna): 1200 $/m^2, żywotność 20 lat (CRF ~ 0.085)
    // - ORC: 1100 $/kW_el_orc, żywotność 25 lat (CRF ~ 0.075)
    // - TES: 22 $/kWh_th, żywotność 30 lat (CRF ~ 0.070)
    // - Bateria DC: 140 $/kWh_el, wymiana co max(15 lat, 4500 EFC / (EFC_day * 365))
    let tpv_area_m2 = if tpv_out.power_density_w_m2 > 1.0 {
        (tpv_elec_mw * 1e6) / tpv_out.power_density_w_m2
    } else {
        1e9
    };

    // Ekonomia źródeł (NOAK, seryjnie):
    // - HTGR: 1400 $/kW_th, paliwo 4.5 $/MWh_th, O&M 2.5% CAPEX/rok, CRF 0.065 (40 lat), budowa 5 lat
    // - GAS (turbina gazowa + TPV na płomieniu/spalinach): 650 $/kW_th, gaz 22 $/MWh_th (~6.5 $/MMBtu blend US/EU),
    //   O&M 3.5% (przeglądy turbiny), CRF 0.075 (25 lat), budowa 2 lata, CO2 0.202 t/MWh_th
    // - AGS: 2400 $/kW_th, bez paliwa, O&M 1.5%, CRF 0.065
    // - Fusion: 2200 $/kW_th, paliwo 1.5 $/MWh_th, O&M 3.5%, CRF 0.065
    let (core_capex_kw_th, fuel_usd_mwh_th, om_frac, core_crf) = match cfg.source {
        PrimarySource::HtgrTpvSco2 => (1400.0, 4.5, 0.025, 0.065),
        PrimarySource::GasTpvSco2 => (
            650.0,
            cfg.gas_usd_mwh_th + cfg.co2_usd_t * PrimarySource::GasTpvSco2.co2_t_per_mwh_th(),
            0.035,
            0.075,
        ),
        PrimarySource::AgsGeothermal => (2400.0, 0.0, 0.015, 0.065),
        PrimarySource::FusionMhd => (2200.0, 1.5, 0.035, 0.065),
    };

    let capex_core_usd = cfg.core_thermal_mw * 1000.0 * core_capex_kw_th * cfg.capex_factor;
    let capex_core_yr = capex_core_usd * core_crf;
    let capex_tpv_usd = if matches!(cfg.source, PrimarySource::HtgrTpvSco2 | PrimarySource::GasTpvSco2) {
        tpv_area_m2 * 1200.0
    } else {
        0.0
    };
    let capex_tpv_yr = capex_tpv_usd * 0.085;
    let capex_orc_usd = orc_elec_mw * 1000.0 * 1100.0;
    let capex_orc_yr = capex_orc_usd * 0.075;
    let capex_tes_usd = cfg.tes_capacity_mwh * 1000.0 * 22.0;
    let capex_tes_yr = capex_tes_usd * 0.070;

    let bat_life_years = if efc_per_day > 1e-4 {
        (cfg.battery_chem.cycle_life_efc / (efc_per_day * 365.0)).clamp(2.0, 15.0)
    } else {
        15.0
    };
    let bat_crf = (1.0 / bat_life_years) + 0.04;
    let capex_bat_usd = cfg.battery_capacity_mwh * 1000.0 * cfg.battery_chem.capex_usd_kwh;
    let capex_bat_yr = capex_bat_usd * bat_crf;

    let fuel_yr = cfg.core_thermal_mw * 8760.0 * fuel_usd_mwh_th;
    let om_yr = om_frac * capex_core_usd;
    let fuel_om_yr = fuel_yr + om_yr;
    let total_annual_cost = capex_core_yr + capex_tpv_yr + capex_orc_yr + capex_tes_yr + capex_bat_yr + fuel_om_yr;
    let capex_total_usd = capex_core_usd + capex_tpv_usd + capex_orc_usd + capex_tes_usd + capex_bat_usd;

    // Roczna energia dostarczona do klastra IT (MWh_IT/rok)
    let daily_load_mwh: f64 = (0..1440).map(|m| ai_cluster_load_mw(m, cfg.ai_peak_load_mw) * dt_h).sum();
    let annual_it_mwh = (daily_load_mwh * 365.0) / effective_pue;
    let lcoe_it_usd_per_mwh = if passed && annual_it_mwh > 1.0 {
        total_annual_cost / annual_it_mwh
    } else {
        9999.0
    };
    let fuel_usd_per_mwh_it = if annual_it_mwh > 1.0 { fuel_yr / annual_it_mwh } else { 0.0 };
    let co2_t_per_year = cfg.core_thermal_mw * 8760.0 * cfg.source.co2_t_per_mwh_th();

    IslandResult {
        tpv_eff: tpv_eff_res,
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
        capex_total_usd,
        build_years: cfg.source.build_years(),
        co2_t_per_year,
        fuel_usd_per_mwh_it,
        annual_cost_usd: total_annual_cost,
    }
}
