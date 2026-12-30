mod physics;
mod sim;

use physics::TpvParams;
use rayon::prelude::*;
use sim::{simulate_island_24h, IslandConfig, IslandResult, PrimarySource, BATTERY_CHEMS};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

/// Szybki, deterministyczny PRNG (Xorshift64*)
struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }
    fn normal_approx(&mut self) -> f64 {
        // Suma 3 zmiennych U(-1, 1) daje przybliżenie rozkładu normalnego
        (self.f64() + self.f64() + self.f64()) * 2.0 / 3.0 - 1.0
    }
}

#[derive(Clone, Debug)]
struct Genome {
    source_idx: usize,
    core_thermal_mw: f64,
    tpv_heat_share: f64,
    t_emitter_k: f64,
    t_cell_k: f64,
    bandgap_ev: f64,
    r_sub: f64,
    tes_mwh: f64,
    bat_mwh: f64,
    bat_c_rate: f64,
    chem_idx: usize,
}

impl Genome {
    fn random(rng: &mut Rng) -> Self {
        let chem_idx = (rng.next_u64() as usize) % BATTERY_CHEMS.len();
        let source_idx = (rng.next_u64() as usize) % 4;
        Self {
            source_idx,
            core_thermal_mw: rng.range(300.0, 1100.0),
            tpv_heat_share: rng.range(0.10, 0.90),
            t_emitter_k: rng.range(1300.0, 1800.0),
            t_cell_k: rng.range(330.0, 470.0),
            bandgap_ev: rng.range(0.50, 0.78),
            r_sub: rng.range(0.90, 0.985),
            tes_mwh: rng.range(20.0, 600.0),
            bat_mwh: rng.range(30.0, 350.0),
            bat_c_rate: rng.range(0.5, BATTERY_CHEMS[chem_idx].max_c_rate),
            chem_idx,
        }
    }

    fn mutate(&self, rng: &mut Rng, scale: f64) -> Self {
        let mut g = self.clone();
        if rng.f64() < 0.10 {
            g.source_idx = (rng.next_u64() as usize) % 4;
        }
        if rng.f64() < 0.15 {
            g.chem_idx = (rng.next_u64() as usize) % BATTERY_CHEMS.len();
        }
        g.core_thermal_mw = (g.core_thermal_mw + rng.normal_approx() * 80.0 * scale).clamp(250.0, 1400.0);
        g.tpv_heat_share = (g.tpv_heat_share + rng.normal_approx() * 0.15 * scale).clamp(0.10, 0.95);
        g.t_emitter_k = (g.t_emitter_k + rng.normal_approx() * 80.0 * scale).clamp(1250.0, 1850.0);
        g.t_cell_k = (g.t_cell_k + rng.normal_approx() * 25.0 * scale).clamp(320.0, 480.0);
        g.bandgap_ev = (g.bandgap_ev + rng.normal_approx() * 0.05 * scale).clamp(0.48, 0.80);
        g.r_sub = (g.r_sub + rng.normal_approx() * 0.015 * scale).clamp(0.88, 0.985);
        g.tes_mwh = (g.tes_mwh + rng.normal_approx() * 60.0 * scale).clamp(20.0, 800.0);
        g.bat_mwh = (g.bat_mwh + rng.normal_approx() * 40.0 * scale).clamp(20.0, 400.0);
        let max_c = BATTERY_CHEMS[g.chem_idx].max_c_rate;
        g.bat_c_rate = (g.bat_c_rate + rng.normal_approx() * 0.3 * scale).clamp(0.4, max_c);
        g
    }

    fn to_config(&self) -> IslandConfig {
        let chem = BATTERY_CHEMS[self.chem_idx];
        IslandConfig {
            source: PrimarySource::from_idx(self.source_idx),
            core_thermal_mw: self.core_thermal_mw,
            tpv_heat_share: self.tpv_heat_share,
            tpv: TpvParams {
                t_emitter_k: self.t_emitter_k,
                t_cell_k: self.t_cell_k,
                bandgap_ev: self.bandgap_ev,
                r_sub_bandgap: self.r_sub,
                eqe: 0.92,
                emissivity_above: 0.90,
                fill_factor: 0.82,
            },
            orc_carnot_fraction: 0.60,
            t_amb_k: 298.0,
            tes_capacity_mwh: self.tes_mwh,
            battery_capacity_mwh: self.bat_mwh,
            battery_max_power_mw: self.bat_mwh * self.bat_c_rate,
            battery_chem: chem,
            ai_peak_load_mw: 250.0,
            // Wartości zgodne z poprzednimi runami (cena gazu 22, bez CO2, CAPEX 1.0, min SoC 5%)
            gas_usd_mwh_th: 22.0,
            co2_usd_t: 0.0,
            capex_factor: 1.0,
            min_soc_req: 0.05,
        }
    }
}

#[derive(Clone)]
struct Evaluated {
    genome: Genome,
    res: IslandResult,
}

fn main() {
    let t0 = Instant::now();
    let num_islands = 4;
    let island_pop = 1000;
    let generations = 60;
    let top_k = 15;

    let mut rng = Rng(0xDEAD_BEEF_CAFE_2026);
    let mut islands: Vec<Vec<Genome>> = (0..num_islands)
        .map(|_| (0..island_pop).map(|_| Genome::random(&mut rng)).collect())
        .collect();

    let hist_file = File::create("evolution_history.csv").expect("evolution_history.csv");
    let mut hist_w = BufWriter::new(hist_file);
    writeln!(hist_w, "gen,passed_count,best_lcoe_it,best_combined_eff,best_core_mw,best_bat_mwh").unwrap();

    println!(
        "Start 4-wyspowej ewolucji energy-island: {} wysp x {} osobnikow x {} pokolen = {} symulacji (Rayon threads: {})",
        num_islands,
        island_pop,
        generations,
        num_islands * island_pop * generations,
        rayon::current_num_threads()
    );

    let mut final_evals: Vec<Evaluated> = Vec::new();

    for gen in 0..generations {
        let mut all_evals: Vec<Vec<Evaluated>> = islands
            .iter()
            .map(|pop| {
                let mut ev: Vec<Evaluated> = pop
                    .par_iter()
                    .map(|g| Evaluated {
                        genome: g.clone(),
                        res: simulate_island_24h(&g.to_config()),
                    })
                    .collect();
                ev.sort_by(|a, b| {
                    b.res
                        .passed
                        .cmp(&a.res.passed)
                        .then_with(|| a.res.lcoe_it_usd_per_mwh.partial_cmp(&b.res.lcoe_it_usd_per_mwh).unwrap())
                });
                ev
            })
            .collect();

        // Globalnie najlepszy w tym pokoleniu
        let mut global_flat: Vec<Evaluated> = all_evals.iter().flat_map(|v| v.iter().cloned()).collect();
        global_flat.sort_by(|a, b| {
            b.res
                .passed
                .cmp(&a.res.passed)
                .then_with(|| a.res.lcoe_it_usd_per_mwh.partial_cmp(&b.res.lcoe_it_usd_per_mwh).unwrap())
        });

        let passed_count = global_flat.iter().filter(|e| e.res.passed).count();
        let best = &global_flat[0];
        writeln!(
            hist_w,
            "{},{},{:.2},{:.4},{:.1},{:.1}",
            gen,
            passed_count,
            best.res.lcoe_it_usd_per_mwh,
            best.res.combined_eff,
            best.genome.core_thermal_mw,
            best.genome.bat_mwh
        )
        .unwrap();

        if gen % 15 == 0 || gen == generations - 1 {
            println!(
                "Gen {:2}: passed={:4}/{} | Best={} LCOE_IT=${:.2}/MWh | eff={:.1}% | bat={} ({:.0}MWh)",
                gen,
                passed_count,
                num_islands * island_pop,
                PrimarySource::from_idx(best.genome.source_idx).name(),
                best.res.lcoe_it_usd_per_mwh,
                best.res.combined_eff * 100.0,
                BATTERY_CHEMS[best.genome.chem_idx].name,
                best.genome.bat_mwh
            );
        }

        if gen == generations - 1 {
            final_evals = global_flat;
            break;
        }

        let scale = (1.0 - (gen as f64) / (generations as f64)).max(0.12);
        for isl in 0..num_islands {
            let mut parents: Vec<Genome> = all_evals[isl].iter().take(top_k).map(|e| e.genome.clone()).collect();
            // Migracja co 10 pokoleń: wstrzykujemy globalnego lidera na każdą wyspę
            if gen % 10 == 0 && gen > 0 {
                parents[top_k - 1] = best.genome.clone();
            }
            let mut next_pop = parents.clone();
            while next_pop.len() < island_pop {
                let p_idx = (rng.next_u64() as usize) % parents.len();
                next_pop.push(parents[p_idx].mutate(&mut rng, scale));
            }
            islands[isl] = next_pop;
        }
    }

    // Zapis Top 20 rozwiązań końcowych
    let top_file = File::create("top_solutions.csv").expect("top_solutions.csv");
    let mut top_w = BufWriter::new(top_file);
    writeln!(
        top_w,
        "rank,source,lcoe_it_usd_mwh,combined_eff,tpv_eff,orc_eff,tpv_share,core_mw,t_emitter_k,t_cell_k,bandgap_ev,r_sub,tes_mwh,bat_chem,bat_mwh,bat_c_rate,efc_day,min_soc,passed,capex_musd,build_years,co2_t_yr,fuel_usd_mwh_it,annual_cost_musd"
    )
    .unwrap();

    for (i, e) in final_evals.iter().take(20).enumerate() {
        writeln!(
            top_w,
            "{},{},{:.2},{:.4},{:.4},{:.4},{:.3},{:.1},{:.1},{:.1},{:.3},{:.3},{:.1},{},{:.1},{:.2},{:.3},{:.3},{},{:.1},{:.1},{:.0},{:.2},{:.1}",
            i + 1,
            PrimarySource::from_idx(e.genome.source_idx).name(),
            e.res.lcoe_it_usd_per_mwh,
            e.res.combined_eff,
            e.res.tpv_eff,
            e.res.orc_eff,
            e.genome.tpv_heat_share,
            e.genome.core_thermal_mw,
            e.genome.t_emitter_k,
            e.genome.t_cell_k,
            e.genome.bandgap_ev,
            e.genome.r_sub,
            e.genome.tes_mwh,
            BATTERY_CHEMS[e.genome.chem_idx].name,
            e.genome.bat_mwh,
            e.genome.bat_c_rate,
            e.res.battery_efc_per_day,
            e.res.min_battery_soc,
            e.res.passed,
            e.res.capex_total_usd / 1e6,
            e.res.build_years,
            e.res.co2_t_per_year,
            e.res.fuel_usd_per_mwh_it,
            e.res.annual_cost_usd / 1e6
        )
        .unwrap();
    }

    // Zapis najlepszego rozwiązania dla KAŻDEGO źródła (porównanie 1:1 HTGR vs GAS vs AGS vs Fusion)
    let best_file = File::create("best_per_source.csv").expect("best_per_source.csv");
    let mut best_w = BufWriter::new(best_file);
    writeln!(
        best_w,
        "source,lcoe_it_usd_mwh,combined_eff,tpv_eff,orc_eff,tpv_share,core_mw,t_emitter_k,t_cell_k,bandgap_ev,r_sub,tes_mwh,bat_chem,bat_mwh,bat_c_rate,efc_day,min_soc,passed,capex_musd,build_years,co2_t_yr,fuel_usd_mwh_it,annual_cost_musd"
    )
    .unwrap();
    for src in PrimarySource::all() {
        if let Some(e) = final_evals.iter().find(|e| PrimarySource::from_idx(e.genome.source_idx) == src) {
            writeln!(
                best_w,
                "{},{:.2},{:.4},{:.4},{:.4},{:.3},{:.1},{:.1},{:.1},{:.3},{:.3},{:.1},{},{:.1},{:.2},{:.3},{:.3},{},{:.1},{:.1},{:.0},{:.2},{:.1}",
                src.name(),
                e.res.lcoe_it_usd_per_mwh,
                e.res.combined_eff,
                e.res.tpv_eff,
                e.res.orc_eff,
                e.genome.tpv_heat_share,
                e.genome.core_thermal_mw,
                e.genome.t_emitter_k,
                e.genome.t_cell_k,
                e.genome.bandgap_ev,
                e.genome.r_sub,
                e.genome.tes_mwh,
                BATTERY_CHEMS[e.genome.chem_idx].name,
                e.genome.bat_mwh,
                e.genome.bat_c_rate,
                e.res.battery_efc_per_day,
                e.res.min_battery_soc,
                e.res.passed,
                e.res.capex_total_usd / 1e6,
                e.res.build_years,
                e.res.co2_t_per_year,
                e.res.fuel_usd_per_mwh_it,
                e.res.annual_cost_usd / 1e6
            )
            .unwrap();
        }
    }

    println!("Zakonczono w {:.2}s!", t0.elapsed().as_secs_f64());
}
