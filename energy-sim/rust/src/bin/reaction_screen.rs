use std::fs;
use std::io::Write;
use std::path::PathBuf;

use energy_sim_engine::reaction_screen::{screen, REACTIONS};

const HEADER: &str = "reaction,equation,hazard,conditional_low_emissions,target_mw,temperature_k,pressure_bar,external_power_mw,energy_density_kwh_kg,electric_efficiency,chemical_input_mw,total_input_mw,overall_efficiency,fuel_kg_h,co2_kg_h,water_kg_h,solid_waste_kg_h";
const SUMMARY_HEADER: &str = "reaction,energy_density_kwh_kg,electric_efficiency,fuel_kg_h_at_1mw,co2_kg_h_at_1mw,conditional_low_emissions,hazard";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rows = screen();
    let mut out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    out_dir.pop();
    out_dir.push("results");
    fs::create_dir_all(&out_dir)?;

    let mut full = fs::File::create(out_dir.join("reaction-screen.csv"))?;
    writeln!(full, "{HEADER}")?;
    for row in &rows {
        writeln!(
            full,
            "{},{},{},{},{},{},{},{},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9}",
            row.reaction,
            row.equation,
            row.hazard,
            row.conditional_low_emissions,
            row.target_mw,
            row.temperature_k,
            row.pressure_bar,
            row.external_power_mw,
            row.energy_density_kwh_kg,
            row.electric_efficiency,
            row.chemical_input_mw,
            row.total_input_mw,
            row.overall_efficiency,
            row.fuel_kg_h,
            row.co2_kg_h,
            row.water_kg_h,
            row.solid_waste_kg_h,
        )?;
    }

    let mut summary = fs::File::create(out_dir.join("reaction-screen-summary.csv"))?;
    writeln!(summary, "{SUMMARY_HEADER}")?;
    println!(
        "reaction-screen cases={} reactions={}",
        rows.len(),
        REACTIONS.len()
    );
    for reaction in REACTIONS.iter() {
        let row = rows
            .iter()
            .find(|row| {
                row.reaction == reaction.key
                    && (row.target_mw - 1.0).abs() < 1.0e-9
                    && (row.temperature_k - 298.15).abs() < 1.0e-9
                    && (row.pressure_bar - 1.0).abs() < 1.0e-9
                    && row.external_power_mw == 0.0
            })
            .expect("base scenario must exist");
        writeln!(
            summary,
            "{},{:.9},{:.9},{:.9},{:.9},{},{}",
            row.reaction,
            row.energy_density_kwh_kg,
            row.electric_efficiency,
            row.fuel_kg_h,
            row.co2_kg_h,
            row.conditional_low_emissions,
            row.hazard,
        )?;
        println!(
            "{} energy_density_kwh_kg={:.3} fuel_kg_h_at_1mw={:.3} co2_kg_h={:.3} conditional_low_emissions={}",
            row.reaction,
            row.energy_density_kwh_kg,
            row.fuel_kg_h,
            row.co2_kg_h,
            row.conditional_low_emissions,
        );
    }
    println!("results={}", out_dir.display());
    Ok(())
}
