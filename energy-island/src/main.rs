mod physics;
mod sim;

use physics::TpvParams;
use rayon::prelude::*;
use sim::{simulate_island_24h, IslandConfig};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

struct SweepRow {
    t_emitter_k: f64,
    t_cell_k: f64,
    bandgap_ev: f64,
    r_sub: f64,
    bat_mwh: f64,
    tes_mwh: f64,
    tpv_eff: f64,
    orc_eff: f64,
    combined_eff: f64,
    base_el_mw: f64,
    unserved_mwh: f64,
    efc_day: f64,
    min_soc: f64,
    passed: bool,
}

fn main() {
    let t0 = Instant::now();

    let t_emitters = [1350.0, 1450.0, 1550.0, 1650.0, 1750.0];
    let t_cells = [340.0, 380.0, 420.0, 460.0];
    let bandgaps = [0.55, 0.60, 0.65, 0.70, 0.75];
    let r_subs = [0.92, 0.95, 0.97, 0.985];
    let bat_caps = [50.0, 100.0, 150.0, 200.0, 300.0];
    let tes_caps = [100.0, 250.0, 500.0];

    let mut params = Vec::new();
    for &te in &t_emitters {
        for &tc in &t_cells {
            for &eg in &bandgaps {
                for &rs in &r_subs {
                    for &bat in &bat_caps {
                        for &tes in &tes_caps {
                            params.push((te, tc, eg, rs, bat, tes));
                        }
                    }
                }
            }
        }
    }

    let total = params.len();
    println!("Start sweepu energy-island: {} konfiguracji (Rayon threads: {})", total, rayon::current_num_threads());

    let mut rows: Vec<SweepRow> = params
        .par_iter()
        .map(|&(te, tc, eg, rs, bat, tes)| {
            let cfg = IslandConfig {
                core_thermal_mw: 380.0, // ~380 MW_th stałomocowy rdzeń HTGR/MMR dla klastra AI 250 MW peak
                tpv: TpvParams {
                    t_emitter_k: te,
                    t_cell_k: tc,
                    bandgap_ev: eg,
                    r_sub_bandgap: rs,
                    eqe: 0.92,
                    emissivity_above: 0.90,
                    fill_factor: 0.82,
                },
                orc_carnot_fraction: 0.52,
                t_amb_k: 298.0,
                tes_capacity_mwh: tes,
                battery_capacity_mwh: bat,
                battery_max_power_mw: bat * 1.5, // 1.5C zoptymalizowane pod szybkie piki GPU
                battery_one_way_eff: 0.96,       // ~92.2% round-trip DC-DC
                ai_peak_load_mw: 250.0,
            };

            let res = simulate_island_24h(&cfg);
            SweepRow {
                t_emitter_k: te,
                t_cell_k: tc,
                bandgap_ev: eg,
                r_sub: rs,
                bat_mwh: bat,
                tes_mwh: tes,
                tpv_eff: res.tpv_eff,
                orc_eff: res.orc_eff,
                combined_eff: res.combined_eff,
                base_el_mw: res.base_electric_mw,
                unserved_mwh: res.unserved_energy_mwh,
                efc_day: res.battery_efc_per_day,
                min_soc: res.min_battery_soc,
                passed: res.passed,
            }
        })
        .collect();

    // Sortuj: najpierw passed=true, potem najwyższa sprawność całkowita
    rows.sort_by(|a, b| {
        b.passed
            .cmp(&a.passed)
            .then_with(|| b.combined_eff.partial_cmp(&a.combined_eff).unwrap())
    });

    let file = File::create("results.csv").expect("Nie mozna utworzyc results.csv");
    let mut w = BufWriter::new(file);
    writeln!(
        w,
        "t_emitter_k,t_cell_k,bandgap_ev,r_sub,bat_mwh,tes_mwh,tpv_eff,orc_eff,combined_eff,base_el_mw,unserved_mwh,efc_day,min_soc,passed"
    )
    .unwrap();

    for r in &rows {
        writeln!(
            w,
            "{:.1},{:.1},{:.2},{:.3},{:.1},{:.1},{:.4},{:.4},{:.4},{:.2},{:.4},{:.3},{:.3},{}",
            r.t_emitter_k,
            r.t_cell_k,
            r.bandgap_ev,
            r.r_sub,
            r.bat_mwh,
            r.tes_mwh,
            r.tpv_eff,
            r.orc_eff,
            r.combined_eff,
            r.base_el_mw,
            r.unserved_mwh,
            r.efc_day,
            r.min_soc,
            r.passed
        )
        .unwrap();
    }

    let passed_count = rows.iter().filter(|r| r.passed).count();
    println!(
        "Zakonczono w {:.2}s | Passed: {}/{} | Top 5 konfiguracji:",
        t0.elapsed().as_secs_f64(),
        passed_count,
        total
    );

    for (i, r) in rows.iter().take(5).enumerate() {
        println!(
            "#{}: T_emit={:.0}K T_cell={:.0}K Eg={:.2}eV R_sub={:.3} | Bat={:.0}MWh TES={:.0}MWh | eff_TPV={:.1}% eff_ORC={:.1}% TOTAL={:.1}% | P_base={:.1}MW EFC/d={:.2} passed={}",
            i + 1,
            r.t_emitter_k,
            r.t_cell_k,
            r.bandgap_ev,
            r.r_sub,
            r.bat_mwh,
            r.tes_mwh,
            r.tpv_eff * 100.0,
            r.orc_eff * 100.0,
            r.combined_eff * 100.0,
            r.base_el_mw,
            r.efc_day,
            r.passed
        );
    }
}
