//! Screening bilansu energii dla znanych reakcji benchmarkowych.
//!
//! To nie jest model kinetyki, wyszukiwanie nowych materiałów ani procedura
//! eksperymentalna. ΔH jest przyjmowane jako stała wartość standardowa, a
//! temperatura i ciśnienie są jedynie kontekstem scenariusza. Promieniowanie
//! jest modelowane wyłącznie jako dodatkowy nakład energii zewnętrznej; nie
//! jest zaliczane jako darmowe zwiększenie energii reakcji.

#[derive(Clone, Copy, Debug)]
pub struct Reaction {
    pub key: &'static str,
    pub equation: &'static str,
    pub fuel: &'static str,
    /// Dodatnia wartość entalpii reakcji w kJ/mol paliwa (LHV dla gazów).
    pub delta_h_kj_mol: f64,
    pub fuel_kg_mol: f64,
    pub co2_kg_mol: f64,
    pub water_kg_mol: f64,
    pub solid_waste_kg_mol: f64,
    /// Założenie sprawności przetwarzania na energię elektryczną.
    pub electric_efficiency: f64,
    pub hazard: &'static str,
    pub conditional_low_emissions: bool,
}

impl Reaction {
    pub fn energy_density_kwh_kg(&self) -> f64 {
        self.delta_h_kj_mol * 1000.0 / self.fuel_kg_mol / 3.6e6
    }
}

/// Znane reakcje służące jako benchmarki, nie jako gotowe rozwiązania.
pub const REACTIONS: [Reaction; 5] = [
    Reaction {
        key: "hydrogen_fuel_cell",
        equation: "H2 + 0.5 O2 -> H2O(g)",
        fuel: "hydrogen",
        delta_h_kj_mol: 241.8,
        fuel_kg_mol: 0.002016,
        co2_kg_mol: 0.0,
        water_kg_mol: 0.018015,
        solid_waste_kg_mol: 0.0,
        electric_efficiency: 0.60,
        hazard: "hydrogen_supply_and_storage",
        conditional_low_emissions: true,
    },
    Reaction {
        key: "hydrogen_combustion",
        equation: "H2 + 0.5 O2 -> H2O(g)",
        fuel: "hydrogen",
        delta_h_kj_mol: 241.8,
        fuel_kg_mol: 0.002016,
        co2_kg_mol: 0.0,
        water_kg_mol: 0.018015,
        solid_waste_kg_mol: 0.0,
        electric_efficiency: 0.40,
        hazard: "combustion_nox",
        conditional_low_emissions: false,
    },
    Reaction {
        key: "methane_combustion",
        equation: "CH4 + 2 O2 -> CO2 + 2 H2O(g)",
        fuel: "methane",
        delta_h_kj_mol: 802.3,
        fuel_kg_mol: 0.016043,
        co2_kg_mol: 0.04401,
        water_kg_mol: 0.036030,
        solid_waste_kg_mol: 0.0,
        electric_efficiency: 0.45,
        hazard: "co2_combustion",
        conditional_low_emissions: false,
    },
    Reaction {
        key: "carbon_monoxide_oxidation",
        equation: "CO + 0.5 O2 -> CO2",
        fuel: "carbon_monoxide",
        delta_h_kj_mol: 283.0,
        fuel_kg_mol: 0.028010,
        co2_kg_mol: 0.04401,
        water_kg_mol: 0.0,
        solid_waste_kg_mol: 0.0,
        electric_efficiency: 0.35,
        hazard: "toxic_co_and_co2",
        conditional_low_emissions: false,
    },
    Reaction {
        key: "zinc_oxidation",
        equation: "Zn + 0.5 O2 -> ZnO",
        fuel: "zinc",
        delta_h_kj_mol: 348.0,
        fuel_kg_mol: 0.065380,
        co2_kg_mol: 0.0,
        water_kg_mol: 0.0,
        solid_waste_kg_mol: 0.081380,
        electric_efficiency: 0.30,
        hazard: "consumable_metal_oxide",
        conditional_low_emissions: false,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub reaction: Reaction,
    pub target_mw: f64,
    pub temperature_k: f64,
    pub pressure_bar: f64,
    pub external_power_mw: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScreenRow {
    pub reaction: &'static str,
    pub equation: &'static str,
    pub hazard: &'static str,
    pub conditional_low_emissions: bool,
    pub target_mw: f64,
    pub temperature_k: f64,
    pub pressure_bar: f64,
    pub external_power_mw: f64,
    pub energy_density_kwh_kg: f64,
    pub electric_efficiency: f64,
    pub chemical_input_mw: f64,
    pub total_input_mw: f64,
    pub overall_efficiency: f64,
    pub fuel_kg_h: f64,
    pub co2_kg_h: f64,
    pub water_kg_h: f64,
    pub solid_waste_kg_h: f64,
}

pub fn evaluate_case(case: Case) -> ScreenRow {
    let reaction = case.reaction;
    let chemical_input_mw = case.target_mw / reaction.electric_efficiency;
    let delta_h_j_mol = reaction.delta_h_kj_mol * 1000.0;
    let molar_flow_mol_s = chemical_input_mw * 1.0e6 / delta_h_j_mol;
    let total_input_mw = chemical_input_mw + case.external_power_mw;
    let overall_efficiency = if total_input_mw > 0.0 {
        case.target_mw / total_input_mw
    } else {
        0.0
    };

    ScreenRow {
        reaction: reaction.key,
        equation: reaction.equation,
        hazard: reaction.hazard,
        conditional_low_emissions: reaction.conditional_low_emissions,
        target_mw: case.target_mw,
        temperature_k: case.temperature_k,
        pressure_bar: case.pressure_bar,
        external_power_mw: case.external_power_mw,
        energy_density_kwh_kg: reaction.energy_density_kwh_kg(),
        electric_efficiency: reaction.electric_efficiency,
        chemical_input_mw,
        total_input_mw,
        overall_efficiency,
        fuel_kg_h: molar_flow_mol_s * reaction.fuel_kg_mol * 3600.0,
        co2_kg_h: molar_flow_mol_s * reaction.co2_kg_mol * 3600.0,
        water_kg_h: molar_flow_mol_s * reaction.water_kg_mol * 3600.0,
        solid_waste_kg_h: molar_flow_mol_s * reaction.solid_waste_kg_mol * 3600.0,
    }
}

/// Siatka: 5 reakcji × 3 moce × 5 temperatur × 4 ciśnienia × 3 nakłady
/// energii zewnętrznej = 900 scenariuszy.
pub fn build_cases() -> Vec<Case> {
    const TARGETS_MW: [f64; 3] = [0.5, 1.0, 5.0];
    const TEMPERATURES_K: [f64; 5] = [298.15, 373.15, 573.15, 773.15, 1073.15];
    const PRESSURES_BAR: [f64; 4] = [1.0, 10.0, 50.0, 100.0];
    const EXTERNAL_POWER_MW: [f64; 3] = [0.0, 0.1, 1.0];

    let mut cases = Vec::with_capacity(5 * 3 * 5 * 4 * 3);
    for reaction in REACTIONS.iter().copied() {
        for target_mw in TARGETS_MW.iter().copied() {
            for temperature_k in TEMPERATURES_K.iter().copied() {
                for pressure_bar in PRESSURES_BAR.iter().copied() {
                    for external_power_mw in EXTERNAL_POWER_MW.iter().copied() {
                        cases.push(Case {
                            reaction,
                            target_mw,
                            temperature_k,
                            pressure_bar,
                            external_power_mw,
                        });
                    }
                }
            }
        }
    }
    cases
}

/// Ocenia siatkę równolegle z Rayonem albo sekwencyjnie bez feature'u.
pub fn screen() -> Vec<ScreenRow> {
    let cases = build_cases();
    #[cfg(feature = "rayon")]
    let rows: Vec<ScreenRow> = {
        use rayon::prelude::*;
        cases
            .par_iter()
            .map(|case| evaluate_case(*case))
            .collect()
    };
    #[cfg(not(feature = "rayon"))]
    let rows: Vec<ScreenRow> = cases.iter().map(|case| evaluate_case(*case)).collect();
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_case() -> Case {
        Case {
            reaction: REACTIONS[0],
            target_mw: 1.0,
            temperature_k: 298.15,
            pressure_bar: 1.0,
            external_power_mw: 0.0,
        }
    }

    #[test]
    fn hydrogen_energy_density_is_physical_scale() {
        let density = REACTIONS[0].energy_density_kwh_kg();
        assert!((density - 33.3).abs() < 0.2, "density={density}");
    }

    #[test]
    fn fuel_consumption_scales_linearly_with_power() {
        let one = evaluate_case(base_case());
        let five = evaluate_case(Case {
            target_mw: 5.0,
            ..base_case()
        });
        let ratio = five.fuel_kg_h / one.fuel_kg_h;
        assert!((ratio - 5.0).abs() < 1.0e-9, "ratio={ratio}");
    }

    #[test]
    fn external_energy_is_not_free_reaction_energy() {
        let without = evaluate_case(base_case());
        let with = evaluate_case(Case {
            external_power_mw: 1.0,
            ..base_case()
        });
        assert_eq!(without.fuel_kg_h, with.fuel_kg_h);
        assert!((with.total_input_mw - without.total_input_mw - 1.0).abs() < 1.0e-9);
        assert!(with.overall_efficiency < without.overall_efficiency);
    }

    #[test]
    fn screen_is_deterministic_in_both_backends() {
        let first = screen();
        let second = screen();
        assert_eq!(first.len(), 900);
        assert_eq!(first, second);
    }

    #[test]
    fn only_fuel_cell_is_conditional_low_emissions() {
        let count = REACTIONS
            .iter()
            .filter(|reaction| reaction.conditional_low_emissions)
            .count();
        assert_eq!(count, 1);
    }
}
