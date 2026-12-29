use std::f64::consts::PI;

/// Stałe fizyczne (SI)
const H_PLANCK: f64 = 6.626_070_15e-34; // J·s
const C_LIGHT: f64 = 2.997_924_58e8;   // m/s
const K_BOLTZMANN: f64 = 1.380_649e-23; // J/K
const Q_ELECTRON: f64 = 1.602_176_634e-19; // C
const SIGMA_SB: f64 = 5.670_374_419e-8; // W/(m^2·K^4)

#[derive(Clone, Debug)]
pub struct TpvParams {
    /// Temperatura emitera [K] (np. 1373 - 1773 K -> 1100 - 1500 C)
    pub t_emitter_k: f64,
    /// Temperatura ogniwa TPV [K] (np. 320 - 450 K)
    pub t_cell_k: f64,
    /// Przerwa energetyczna ogniwa [eV] (np. 0.55 - 0.75 eV dla InGaAs/GaSb)
    pub bandgap_ev: f64,
    /// Odbicie fotonów podprogowych (sub-bandgap reflectance) [0..1] (np. 0.92 - 0.98)
    pub r_sub_bandgap: f64,
    /// Zewnętrzna sprawność kwantowa powyżej Eg [0..1] (np. 0.85 - 0.95)
    pub eqe: f64,
    /// Efektywna emisyjność emitera powyżej Eg [0..1]
    pub emissivity_above: f64,
    /// Współczynnik wypełnienia (Fill Factor) [0..1]
    pub fill_factor: f64,
}

#[derive(Clone, Debug)]
pub struct TpvOutput {
    /// Gęstość mocy elektrycznej DC [W/m^2]
    pub power_density_w_m2: f64,
    /// Sprawność konwersji TPV (elektryczna DC / ciepło pochłonięte z emitera) [0..1]
    pub efficiency: f64,
    /// Gęstość strumienia ciepła odrzutowego do kaskady dolnej [W/m^2]
    pub waste_heat_w_m2: f64,
}

/// Całkowanie widma Plancka dla fotonów powyżej E_g:
/// Zwraca (strumień energii całkowitej powyżej Eg [W/m^2], maksymalna moc fotonów o energii Eg [W/m^2])
fn planck_above_bandgap(t_k: f64, bandgap_ev: f64) -> (f64, f64) {
    let eg_j = bandgap_ev * Q_ELECTRON;
    let x_g = eg_j / (K_BOLTZMANN * t_k);

    // Całkujemy x = h*nu / (k_B * T) od x_g do x_max metodą Simpsona/trapezów
    // Powyżej x = x_g + 30 wkład jest pomijalny (< 1e-10)
    let steps = 200;
    let x_max = x_g + 28.0;
    let dx = (x_max - x_g) / (steps as f64);

    let mut sum_energy = 0.0; // int x^3 / (e^x - 1) dx
    let mut sum_photon = 0.0; // int x^2 / (e^x - 1) dx

    for i in 0..=steps {
        let x = x_g + (i as f64) * dx;
        let w = if i == 0 || i == steps { 0.5 } else { 1.0 };
        let denom = x.exp() - 1.0;
        if denom > 0.0 && denom.is_finite() {
            let f_p = (x * x) / denom;
            let f_e = x * f_p;
            sum_photon += w * f_p;
            sum_energy += w * f_e;
        }
    }

    sum_photon *= dx;
    sum_energy *= dx;

    // Prefaktor Plancka dla półprzestrzeni (pi * 2 * k^4 * T^4 / (h^3 * c^2))
    let k_t = K_BOLTZMANN * t_k;
    let prefactor_e = (2.0 * PI * k_t.powi(4)) / (H_PLANCK.powi(3) * C_LIGHT.powi(2));
    let prefactor_p = (2.0 * PI * k_t.powi(3)) / (H_PLANCK.powi(3) * C_LIGHT.powi(2));

    let energy_above_w_m2 = prefactor_e * sum_energy;
    let photon_flux_m2_s = prefactor_p * sum_photon;
    let ideal_bandgap_power_w_m2 = photon_flux_m2_s * eg_j;

    (energy_above_w_m2, ideal_bandgap_power_w_m2)
}

pub fn simulate_tpv(p: &TpvParams) -> TpvOutput {
    let total_bb = SIGMA_SB * p.t_emitter_k.powi(4);
    let (e_above, p_ideal_eg) = planck_above_bandgap(p.t_emitter_k, p.bandgap_ev);
    let e_below = (total_bb - e_above).max(0.0);

    // Ciepło netto pochłonięte z emitera:
    // Powyżej Eg: emisyjność * e_above
    // Poniżej Eg: tylko (1 - R_sub) * e_below jest tracone jako ciepło pasożytnicze
    let q_above = p.emissivity_above * e_above;
    let q_below_loss = (1.0 - p.r_sub_bandgap) * e_below;
    let q_in = (q_above + q_below_loss).max(1.0);

    // Napięcie obwodu otwartego spada wraz z temperaturą ogniwa (model Shockleya-Queissera przybliżony)
    // Dla T_cell = 300 K: V_oc / (Eg/q) ~ 0.72 - 0.78; spadek ~ 1.8 mV/K
    let voc_ratio_300 = 0.75;
    let voc_drop = 0.0018 * (p.t_cell_k - 300.0) / p.bandgap_ev.max(0.2);
    let voc_ratio = (voc_ratio_300 - voc_drop).clamp(0.25, 0.85);

    let p_elec = p.emissivity_above * p_ideal_eg * p.eqe * voc_ratio * p.fill_factor;
    let eff = (p_elec / q_in).clamp(0.0, 0.85);
    let waste = (q_in - p_elec).max(0.0);

    TpvOutput {
        power_density_w_m2: p_elec,
        efficiency: eff,
        waste_heat_w_m2: waste,
    }
}

/// Sprawność dolnego stopnia (ORC / Brayton) z ciepła odrzutowego TPV
pub fn bottoming_orc_efficiency(t_hot_k: f64, t_amb_k: f64, carnot_fraction: f64) -> f64 {
    if t_hot_k <= t_amb_k + 20.0 {
        return 0.0;
    }
    let eta_carnot = 1.0 - (t_amb_k / t_hot_k);
    (carnot_fraction * eta_carnot).clamp(0.0, 0.45)
}
