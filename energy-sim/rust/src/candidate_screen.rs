//! Combinatorial screening of mixed-element reaction hypotheses.
//!
//! The generator enumerates atom-balanced reactions; it does not search the
//! literature and does not claim that a generated reaction is feasible or new
//! to science. Formation enthalpies are explicit screening constants from the
//! adjacent CSV catalog. Temperature and pressure are scenario context, while
//! radiation/external power is an input energy cost, never free reaction energy.

use std::collections::{BTreeMap, BTreeSet};

pub const ELEMENTS: [&str; 13] = [
    "H", "C", "N", "O", "Mg", "Al", "Si", "S", "Ca", "Fe", "Zn", "Li", "B",
];

const FUEL_KEYS: [&str; 12] = [
    "H2", "C", "N2", "Mg", "Al", "Si", "S", "Ca", "Fe", "Zn", "Li", "B",
];
const PRODUCT_KEYS: [&str; 12] = [
    "H2O_g", "CO2", "MgO", "Al2O3", "SiO2", "ZnO", "CaO", "Fe2O3", "Li2O",
    "B2O3", "SO2", "SO3",
];
const ELECTRIC_EFFICIENCY: f64 = 0.35;
const MIN_ENERGY_DENSITY_KWH_KG: f64 = 0.05;

#[derive(Clone, Debug, PartialEq)]
pub struct Species {
    pub key: String,
    pub formula: String,
    /// (element index, atom count), using ELEMENTS as the index space.
    pub composition: Vec<(usize, u32)>,
    pub molar_mass_kg_mol: f64,
    /// Standard formation enthalpy in kJ/mol; elements in their reference state are zero.
    pub delta_hf_kj_mol: f64,
    pub hazard: String,
    pub toxic: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub key: String,
    pub equation: String,
    pub reactants: Vec<(usize, u32)>,
    pub products: Vec<(usize, u32)>,
    /// Positive released enthalpy for the normalized reaction, kJ/mol reaction.
    pub delta_h_release_kj_mol: f64,
    /// Mass of all non-O2 reactants per normalized reaction, kg/mol reaction.
    pub fuel_mass_kg_mol: f64,
    pub energy_density_kwh_kg: f64,
    /// Immediate CO2 product mass per normalized reaction, kg/mol reaction.
    pub co2_kg_mol: f64,
    /// Immediate water product mass per normalized reaction, kg/mol reaction.
    pub water_kg_mol: f64,
    /// Mass of products flagged toxic per normalized reaction, kg/mol reaction.
    pub toxic_product_kg_mol: f64,
    pub toxic: bool,
    pub hazard: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CandidateCase {
    pub candidate_index: usize,
    pub target_mw: f64,
    pub temperature_k: f64,
    pub pressure_bar: f64,
    pub external_power_mw: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CandidateRow {
    pub candidate_index: usize,
    pub target_mw: f64,
    pub temperature_k: f64,
    pub pressure_bar: f64,
    pub external_power_mw: f64,
    pub chemical_input_mw: f64,
    pub total_input_mw: f64,
    pub overall_efficiency: f64,
    pub fuel_kg_h: f64,
    pub co2_kg_h: f64,
    pub water_kg_h: f64,
    pub toxic_product_kg_h: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScreenOutput {
    pub candidates: Vec<Candidate>,
    pub rows: Vec<CandidateRow>,
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

fn normalize(
    mut reactants: Vec<(usize, u32)>,
    mut products: Vec<(usize, u32)>,
) -> (Vec<(usize, u32)>, Vec<(usize, u32)>) {
    let divisor = reactants
        .iter()
        .chain(products.iter())
        .fold(0_u32, |acc, (_, coefficient)| gcd(acc, *coefficient));
    if divisor > 1 {
        for (_, coefficient) in reactants.iter_mut().chain(products.iter_mut()) {
            *coefficient /= divisor;
        }
    }
    (reactants, products)
}

fn atom_count(species: &Species, element: usize) -> u64 {
    species
        .composition
        .iter()
        .filter(|(index, _)| *index == element)
        .map(|(_, count)| u64::from(*count))
        .sum()
}

fn balanced(reactants: &[(usize, u32)], products: &[(usize, u32)], species: &[Species]) -> bool {
    for element in 0..ELEMENTS.len() {
        let left: u64 = reactants
            .iter()
            .map(|(index, coefficient)| {
                u64::from(*coefficient) * atom_count(&species[*index], element)
            })
            .sum();
        let right: u64 = products
            .iter()
            .map(|(index, coefficient)| {
                u64::from(*coefficient) * atom_count(&species[*index], element)
            })
            .sum();
        if left != right {
            return false;
        }
    }
    true
}

fn canonical_signature(terms: &[(usize, u32)], species: &[Species]) -> String {
    let mut parts: Vec<String> = terms
        .iter()
        .map(|(index, coefficient)| format!("{}:{}", species[*index].key, coefficient))
        .collect();
    parts.sort();
    parts.join(",")
}

fn reaction_signature(
    reactants: &[(usize, u32)],
    products: &[(usize, u32)],
    species: &[Species],
) -> String {
    format!(
        "{}|{}",
        canonical_signature(reactants, species),
        canonical_signature(products, species)
    )
}

/// Exclude the four chemistry signatures already present in the benchmark module.
fn is_benchmark(
    reactants: &[(usize, u32)],
    products: &[(usize, u32)],
    species: &[Species],
) -> bool {
    let left = canonical_signature(reactants, species);
    let right = canonical_signature(products, species);
    let benchmarks = [
        ("H2:2,O2:1", "H2O_g:2"),
        ("CH4:1,O2:2", "CO2:1,H2O_g:2"),
        ("CO:2,O2:1", "CO2:2"),
        ("O2:1,Zn:2", "ZnO:2"),
    ];
    benchmarks
        .iter()
        .any(|(benchmark_left, benchmark_right)| left == *benchmark_left && right == *benchmark_right)
}

fn format_side(terms: &[(usize, u32)], species: &[Species]) -> String {
    terms
        .iter()
        .map(|(index, coefficient)| {
            let prefix = if *coefficient == 1 {
                String::new()
            } else {
                format!("{} ", coefficient)
            };
            format!("{}{}", prefix, species[*index].formula)
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn format_equation(
    reactants: &[(usize, u32)],
    products: &[(usize, u32)],
    species: &[Species],
) -> String {
    format!(
        "{} -> {}",
        format_side(reactants, species),
        format_side(products, species)
    )
}

fn add_candidate(
    found: &mut BTreeMap<String, Candidate>,
    species: &[Species],
    reactants: Vec<(usize, u32)>,
    products: Vec<(usize, u32)>,
) {
    if !balanced(&reactants, &products, species) {
        return;
    }
    let (reactants, products) = normalize(reactants, products);
    let signature = reaction_signature(&reactants, &products, species);
    if found.contains_key(&signature) || is_benchmark(&reactants, &products, species) {
        return;
    }

    let mut release = 0.0;
    for (index, coefficient) in &reactants {
        release += f64::from(*coefficient) * species[*index].delta_hf_kj_mol;
    }
    for (index, coefficient) in &products {
        release -= f64::from(*coefficient) * species[*index].delta_hf_kj_mol;
    }
    if release <= 1.0e-9 {
        return;
    }

    let mut fuel_mass = 0.0;
    for (index, coefficient) in &reactants {
        if species[*index].key != "O2" {
            fuel_mass += f64::from(*coefficient) * species[*index].molar_mass_kg_mol;
        }
    }
    if fuel_mass <= 0.0 {
        return;
    }
    let energy_density = release * 1000.0 / fuel_mass / 3.6e6;
    if energy_density <= MIN_ENERGY_DENSITY_KWH_KG {
        return;
    }

    let mut co2 = 0.0;
    let mut water = 0.0;
    let mut toxic_product = 0.0;
    let mut toxic = false;
    let mut hazards = BTreeSet::new();
    for (index, coefficient) in reactants.iter().chain(products.iter()) {
        let item = &species[*index];
        if item.toxic {
            toxic = true;
        }
        if item.hazard != "none" {
            hazards.insert(item.hazard.clone());
        }
    }
    for (index, coefficient) in &products {
        let item = &species[*index];
        let mass = f64::from(*coefficient) * item.molar_mass_kg_mol;
        if item.key == "CO2" {
            co2 += mass;
        }
        if item.key == "H2O_g" {
            water += mass;
        }
        if item.toxic {
            toxic_product += mass;
        }
    }

    found.insert(
        signature,
        Candidate {
            key: String::new(),
            equation: format_equation(&reactants, &products, species),
            reactants,
            products,
            delta_h_release_kj_mol: release,
            fuel_mass_kg_mol: fuel_mass,
            energy_density_kwh_kg: energy_density,
            co2_kg_mol: co2,
            water_kg_mol: water,
            toxic_product_kg_mol: toxic_product,
            toxic,
            hazard: if hazards.is_empty() {
                "none".to_string()
            } else {
                hazards.into_iter().collect::<Vec<_>>().join(";")
            },
        },
    );
}

fn species_index(species: &[Species], key: &str) -> Result<usize, String> {
    species
        .iter()
        .position(|item| item.key == key)
        .ok_or_else(|| format!("missing species in catalog: {}", key))
}

/// Generate only mixed-element hypotheses: two different elemental fuels,
/// oxygen, and two different oxide products. No single-fuel benchmark is screened.
pub fn generate_candidates(species: &[Species]) -> Result<Vec<Candidate>, String> {
    let oxygen = species_index(species, "O2")?;
    let fuels = FUEL_KEYS
        .iter()
        .map(|key| species_index(species, key))
        .collect::<Result<Vec<_>, _>>()?;
    let products = PRODUCT_KEYS
        .iter()
        .map(|key| species_index(species, key))
        .collect::<Result<Vec<_>, _>>()?;
    let mut found = BTreeMap::new();

    for first_fuel in 0..fuels.len() {
        for second_fuel in first_fuel + 1..fuels.len() {
            for first_product in 0..products.len() {
                for second_product in first_product + 1..products.len() {
                    for a in 1..=3_u32 {
                        for b in 1..=3_u32 {
                            for c in 1..=3_u32 {
                                for d in 1..=3_u32 {
                                    for e in 1..=3_u32 {
                                        add_candidate(
                                            &mut found,
                                            species,
                                            vec![
                                                (fuels[first_fuel], a),
                                                (fuels[second_fuel], b),
                                                (oxygen, c),
                                            ],
                                            vec![(products[first_product], d), (products[second_product], e)],
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut candidates: Vec<Candidate> = found.into_iter().map(|(_, candidate)| candidate).collect();
    candidates.sort_by(|left, right| left.equation.cmp(&right.equation));
    for (index, candidate) in candidates.iter_mut().enumerate() {
        candidate.key = format!("candidate_{:05}", index);
    }
    Ok(candidates)
}

fn parse_composition(text: &str) -> Result<Vec<(usize, u32)>, String> {
    let mut result = Vec::new();
    for item in text.split(';') {
        let mut parts = item.split(':');
        let element = parts.next().ok_or_else(|| "missing element".to_string())?;
        let count = parts
            .next()
            .ok_or_else(|| format!("missing atom count for {}", element))?
            .parse::<u32>()
            .map_err(|_| format!("invalid atom count for {}", element))?;
        let index = ELEMENTS
            .iter()
            .position(|candidate| *candidate == element)
            .ok_or_else(|| format!("unknown element: {}", element))?;
        result.push((index, count));
    }
    Ok(result)
}

pub fn parse_catalog(text: &str) -> Result<Vec<Species>, String> {
    let mut lines = text.lines();
    lines.next().ok_or_else(|| "empty species catalog".to_string())?;
    let mut result = Vec::new();
    for (line_index, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != 7 {
            return Err(format!("catalog line {} has {} fields", line_index + 2, fields.len()));
        }
        let toxic = match fields[6] {
            "true" => true,
            "false" => false,
            _ => return Err(format!("invalid toxic flag on line {}", line_index + 2)),
        };
        result.push(Species {
            key: fields[0].to_string(),
            formula: fields[1].to_string(),
            composition: parse_composition(fields[2])?,
            molar_mass_kg_mol: fields[3]
                .parse()
                .map_err(|_| format!("invalid molar mass on line {}", line_index + 2))?,
            delta_hf_kj_mol: fields[4]
                .parse()
                .map_err(|_| format!("invalid formation enthalpy on line {}", line_index + 2))?,
            hazard: fields[5].to_string(),
            toxic,
        });
    }
    Ok(result)
}

pub fn species_catalog() -> Result<Vec<Species>, String> {
    parse_catalog(include_str!("../../candidate_data/species.csv"))
}

/// 180 scenarios per candidate: 3 powers × 5 temperatures × 4 pressures × 3 external inputs.
pub fn build_cases(candidate_count: usize) -> Vec<CandidateCase> {
    const TARGETS_MW: [f64; 3] = [0.5, 1.0, 5.0];
    const TEMPERATURES_K: [f64; 5] = [298.15, 373.15, 573.15, 773.15, 1073.15];
    const PRESSURES_BAR: [f64; 4] = [1.0, 10.0, 50.0, 100.0];
    const EXTERNAL_POWER_MW: [f64; 3] = [0.0, 0.1, 1.0];
    let mut cases = Vec::with_capacity(candidate_count * 3 * 5 * 4 * 3);
    for candidate_index in 0..candidate_count {
        for target_mw in TARGETS_MW.iter().copied() {
            for temperature_k in TEMPERATURES_K.iter().copied() {
                for pressure_bar in PRESSURES_BAR.iter().copied() {
                    for external_power_mw in EXTERNAL_POWER_MW.iter().copied() {
                        cases.push(CandidateCase {
                            candidate_index,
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

pub fn evaluate_case(candidate: &Candidate, case: CandidateCase) -> CandidateRow {
    let chemical_input_mw = case.target_mw / ELECTRIC_EFFICIENCY;
    let reaction_flow_mol_s =
        chemical_input_mw * 1.0e6 / (candidate.delta_h_release_kj_mol * 1000.0);
    let total_input_mw = chemical_input_mw + case.external_power_mw;
    let overall_efficiency = if total_input_mw > 0.0 {
        case.target_mw / total_input_mw
    } else {
        0.0
    };
    CandidateRow {
        candidate_index: case.candidate_index,
        target_mw: case.target_mw,
        temperature_k: case.temperature_k,
        pressure_bar: case.pressure_bar,
        external_power_mw: case.external_power_mw,
        chemical_input_mw,
        total_input_mw,
        overall_efficiency,
        fuel_kg_h: reaction_flow_mol_s * candidate.fuel_mass_kg_mol * 3600.0,
        co2_kg_h: reaction_flow_mol_s * candidate.co2_kg_mol * 3600.0,
        water_kg_h: reaction_flow_mol_s * candidate.water_kg_mol * 3600.0,
        toxic_product_kg_h: reaction_flow_mol_s * candidate.toxic_product_kg_mol * 3600.0,
    }
}

/// Evaluate the candidate grid sequentially or with Rayon, preserving case order.
pub fn screen() -> Result<ScreenOutput, String> {
    let species = species_catalog()?;
    let candidates = generate_candidates(&species)?;
    let cases = build_cases(candidates.len());
    #[cfg(feature = "rayon")]
    let rows: Vec<CandidateRow> = {
        use rayon::prelude::*;
        cases
            .par_iter()
            .map(|case| evaluate_case(&candidates[case.candidate_index], *case))
            .collect()
    };
    #[cfg(not(feature = "rayon"))]
    let rows: Vec<CandidateRow> = cases
        .iter()
        .map(|case| evaluate_case(&candidates[case.candidate_index], *case))
        .collect();
    Ok(ScreenOutput { candidates, rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_only_stable_element_species() {
        let species = species_catalog().unwrap();
        for forbidden in ["U", "Pu", "U238", "Pu239"] {
            assert!(!species.iter().any(|item| item.key == forbidden));
        }
    }

    #[test]
    fn generated_candidates_are_balanced_and_not_benchmarks() {
        let species = species_catalog().unwrap();
        let candidates = generate_candidates(&species).unwrap();
        assert!(!candidates.is_empty());
        for candidate in candidates {
            assert!(balanced(&candidate.reactants, &candidate.products, &species));
            assert!(!is_benchmark(&candidate.reactants, &candidate.products, &species));
            assert!(candidate.delta_h_release_kj_mol > 0.0);
            assert!(candidate.energy_density_kwh_kg > MIN_ENERGY_DENSITY_KWH_KG);
        }
    }

    #[test]
    fn scenario_grid_has_three_powers_five_temperatures_four_pressures_and_three_inputs() {
        let output = screen().unwrap();
        assert_eq!(output.rows.len(), output.candidates.len() * 180);
        assert_eq!(build_cases(output.candidates.len()).len(), output.rows.len());
    }

    #[test]
    fn external_energy_is_not_free_reaction_energy() {
        let species = species_catalog().unwrap();
        let candidates = generate_candidates(&species).unwrap();
        let base = CandidateCase {
            candidate_index: 0,
            target_mw: 1.0,
            temperature_k: 298.15,
            pressure_bar: 1.0,
            external_power_mw: 0.0,
        };
        let with_external = CandidateCase {
            external_power_mw: 1.0,
            ..base
        };
        let without = evaluate_case(&candidates[0], base);
        let with = evaluate_case(&candidates[0], with_external);
        assert_eq!(without.fuel_kg_h, with.fuel_kg_h);
        assert!((with.total_input_mw - without.total_input_mw - 1.0).abs() < 1.0e-9);
        assert!(with.overall_efficiency < without.overall_efficiency);
    }

    #[test]
    fn screen_is_deterministic() {
        let first = screen().unwrap();
        let second = screen().unwrap();
        assert_eq!(first, second);
    }
}
