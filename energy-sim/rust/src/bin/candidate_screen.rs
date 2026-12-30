use std::fs;
use std::io::Write;
use std::path::PathBuf;

use energy_sim_engine::candidate_screen::{screen, Candidate, CandidateRow};

const HEADER: &str = "candidate,equation,target_mw,temperature_k,pressure_bar,external_power_mw,delta_h_release_kj_mol,energy_density_kwh_kg,electric_efficiency,chemical_input_mw,total_input_mw,overall_efficiency,fuel_kg_h,co2_kg_h,water_kg_h,toxic_product_kg_h,toxic,hazard";
const SUMMARY_HEADER: &str = "candidate,equation,delta_h_release_kj_mol,energy_density_kwh_kg,electric_efficiency,fuel_kg_h_at_1mw,co2_kg_h_at_1mw,water_kg_h_at_1mw,toxic_product_kg_h_at_1mw,toxic,hazard";
const ELECTRIC_EFFICIENCY: f64 = 0.35;

fn csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn base_row<'a>(output: &'a energy_sim_engine::candidate_screen::ScreenOutput, index: usize) -> &'a CandidateRow {
    output
        .rows
        .iter()
        .find(|row| {
            row.candidate_index == index
                && (row.target_mw - 1.0).abs() < 1.0e-9
                && (row.temperature_k - 298.15).abs() < 1.0e-9
                && (row.pressure_bar - 1.0).abs() < 1.0e-9
                && row.external_power_mw == 0.0
        })
        .expect("base scenario must exist")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = screen().map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    let mut out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    out_dir.pop();
    out_dir.push("results");
    fs::create_dir_all(&out_dir)?;

    let mut full = fs::File::create(out_dir.join("candidate-screen.csv"))?;
    writeln!(full, "{HEADER}")?;
    for row in &output.rows {
        let candidate = &output.candidates[row.candidate_index];
        writeln!(
            full,
            "{},{},{},{},{},{},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{},{}",
            candidate.key,
            csv_field(&candidate.equation),
            row.target_mw,
            row.temperature_k,
            row.pressure_bar,
            row.external_power_mw,
            candidate.delta_h_release_kj_mol,
            candidate.energy_density_kwh_kg,
            ELECTRIC_EFFICIENCY,
            row.chemical_input_mw,
            row.total_input_mw,
            row.overall_efficiency,
            row.fuel_kg_h,
            row.co2_kg_h,
            row.water_kg_h,
            row.toxic_product_kg_h,
            candidate.toxic,
            csv_field(&candidate.hazard),
        )?;
    }

    let mut summary = fs::File::create(out_dir.join("candidate-screen-summary.csv"))?;
    writeln!(summary, "{SUMMARY_HEADER}")?;
    for (index, candidate) in output.candidates.iter().enumerate() {
        let row = base_row(&output, index);
        writeln!(
            summary,
            "{},{},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{},{}",
            candidate.key,
            csv_field(&candidate.equation),
            candidate.delta_h_release_kj_mol,
            candidate.energy_density_kwh_kg,
            ELECTRIC_EFFICIENCY,
            row.fuel_kg_h,
            row.co2_kg_h,
            row.water_kg_h,
            row.toxic_product_kg_h,
            candidate.toxic,
            csv_field(&candidate.hazard),
        )?;
    }

    println!(
        "candidate-screen cases={} candidates={}",
        output.rows.len(),
        output.candidates.len()
    );
    let mut ranked: Vec<&Candidate> = output.candidates.iter().filter(|candidate| !candidate.toxic).collect();
    ranked.sort_by(|left, right| {
        right
            .energy_density_kwh_kg
            .partial_cmp(&left.energy_density_kwh_kg)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for candidate in ranked.iter().take(10) {
        println!(
            "{} energy_density_kwh_kg={:.3} equation={}",
            candidate.key, candidate.energy_density_kwh_kg, candidate.equation
        );
    }
    println!("results={}", out_dir.display());
    Ok(())
}
