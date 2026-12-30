//! Analiza wrażliwości ekonomicznej.
//! Dla każdego scenariusza: mini-ewolucja (20 pokoleń × 800, top 10) z wymogiem
//! min SoC baterii >= 20% (margines N-1). Źródło jest ustalone przez scenariusz.
//!
//! Scenariusze:
//! - GAS-TPV-sCO2: cena gazu {5,10,15,22,30} $/MWh_th × cena CO2 {0,50,100,150} $/t
//! - HTGR-TPV-sCO2: mnożnik CAPEX {0.8,1.0,1.3,1.6}

#[path = "../physics.rs"]
mod physics;
#[path = "../sim.rs"]
mod sim;

use physics::TpvParams;
use rayon::prelude::*;
use sim::{simulate_island_24h, IslandConfig, IslandResult, PrimarySource, BATTERY_CHEMS};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

#[derive(Clone, Copy)]
struct Scenario {
    name: &'static str,
    source: PrimarySource,
    gas: f64,
    co2: f64,
    capex: f64,
}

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
        (self.f64() + self.f64() + self.f64()) * 2.0 / 3.0 - 1.0
    }
}

#[derive(Clone)]
struct Genome {
    core: f64,
    share: f64,
    t_em: f64,
    t_cell: f64,
    eg: f64,
    r_sub: f64,
    tes: f64,
    bat: f64,
    c_rate: f64,
    chem: usize,
}

impl Genome {
    fn random(rng: &mut Rng) -> Self {
        let chem = (rng.next_u64() as usize) % BATTERY_CHEMS.len();
        Self {
            core: rng.range(300.0, 1100.0),
            share: rng.range(0.10, 0.90),
            t_em: rng.range(1300.0, 1800.0),
            t_cell: rng.range(330.0, 470.0),
            eg: rng.range(0.50, 0.78),
            r_sub: rng.range(0.90, 0.985),
            tes: rng.range(20.0, 600.0),
            bat: rng.range(30.0, 350.0),
            c_rate: rng.range(0.5, BATTERY_CHEMS[chem].max_c_rate),
            chem,
        }
    }

    fn mutate(&self, rng: &mut Rng, s: f64) -> Self {
        let mut g = self.clone();
        if rng.f64() < 0.15 {
            g.chem = (rng.next_u64() as usize) % BATTERY_CHEMS.len();
        }
        g.core = (g.core + rng.normal_approx() * 80.0 * s).clamp(250.0, 1400.0);
        g.share = (g.share + rng.normal_approx() * 0.15 * s).clamp(0.10, 0.95);
        g.t_em = (g.t_em + rng.normal_approx() * 80.0 * s).clamp(1250.0, 1850.0);
        g.t_cell = (g.t_cell + rng.normal_approx() * 25.0 * s).clamp(320.0, 480.0);
        g.eg = (g.eg + rng.normal_approx() * 0.05 * s).clamp(0.48, 0.80);
        g.r_sub = (g.r_sub + rng.normal_approx() * 0.015 * s).clamp(0.88, 0.985);
        g.tes = (g.tes + rng.normal_approx() * 60.0 * s).clamp(20.0, 800.0);
        g.bat = (g.bat + rng.normal_approx() * 40.0 * s).clamp(20.0, 400.0);
        let max_c = BATTERY_CHEMS[g.chem].max_c_rate;
        g.c_rate = (g.c_rate + rng.normal_approx() * 0.3 * s).clamp(0.4, max_c);
        g
    }

    fn to_config(&self, sc: &Scenario) -> IslandConfig {
        IslandConfig {
            source: sc.source,
            core_thermal_mw: self.core,
            tpv_heat_share: self.share,
            tpv: TpvParams {
                t_emitter_k: self.t_em,
                t_cell_k: self.t_cell,
                bandgap_ev: self.eg,
                r_sub_bandgap: self.r_sub,
                eqe: 0.92,
                emissivity_above: 0.90,
                fill_factor: 0.82,
            },
            orc_carnot_fraction: 0.60,
            t_amb_k: 298.0,
            tes_capacity_mwh: self.tes,
            battery_capacity_mwh: self.bat,
            battery_max_power_mw: self.bat * self.c_rate,
            battery_chem: BATTERY_CHEMS[self.chem],
            ai_peak_load_mw: 250.0,
            gas_usd_mwh_th: sc.gas,
            co2_usd_t: sc.co2,
            capex_factor: sc.capex,
            min_soc_req: 0.20,
        }
    }
}

fn run_scenario(idx: usize, sc: &Scenario) -> (Genome, IslandResult) {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ ((idx as u64 + 1).wrapping_mul(0x0000_0100_0000_01B3)));
    let pop_n = 800usize;
    let gens = 20usize;
    let top = 10usize;

    let mut pop: Vec<Genome> = (0..pop_n).map(|_| Genome::random(&mut rng)).collect();
    let mut best: Option<(Genome, IslandResult)> = None;

    for gen in 0..gens {
        let mut ev: Vec<(Genome, IslandResult)> = pop
            .iter()
            .map(|g| (g.clone(), simulate_island_24h(&g.to_config(sc))))
            .collect();
        ev.sort_by(|a, b| {
            a.1.lcoe_it_usd_per_mwh
                .partial_cmp(&b.1.lcoe_it_usd_per_mwh)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let better = match &best {
            None => true,
            Some((_, r)) => ev[0].1.lcoe_it_usd_per_mwh < r.lcoe_it_usd_per_mwh,
        };
        if better {
            best = Some(ev[0].clone());
        }

        let s = (1.0 - gen as f64 / gens as f64).max(0.12);
        let parents: Vec<Genome> = ev.iter().take(top).map(|e| e.0.clone()).collect();
        let mut next = parents.clone();
        while next.len() < pop_n {
            let p = (rng.next_u64() as usize) % top;
            next.push(parents[p].mutate(&mut rng, s));
        }
        pop = next;
    }

    best.expect("ewolucja zwróciła wynik")
}

fn main() {
    let t0 = Instant::now();

    let mut scenarios: Vec<Scenario> = Vec::new();
    for &gas in &[5.0, 10.0, 15.0, 22.0, 30.0] {
        for &co2 in &[0.0, 50.0, 100.0, 150.0] {
            scenarios.push(Scenario {
                name: "GAS-TPV-sCO2",
                source: PrimarySource::GasTpvSco2,
                gas,
                co2,
                capex: 1.0,
            });
        }
    }
    for &capex in &[0.8, 1.0, 1.3, 1.6] {
        scenarios.push(Scenario {
            name: "HTGR-TPV-sCO2",
            source: PrimarySource::HtgrTpvSco2,
            gas: 0.0,
            co2: 0.0,
            capex,
        });
    }

    let results: Vec<(Scenario, Genome, IslandResult)> = scenarios
        .par_iter()
        .enumerate()
        .map(|(i, sc)| {
            let (g, r) = run_scenario(i, sc);
            (*sc, g, r)
        })
        .collect();

    let f = File::create("sensitivity.csv").expect("sensitivity.csv");
    let mut w = BufWriter::new(f);
    writeln!(
        w,
        "scenario,source,gas_usd_mwh_th,co2_usd_t,capex_factor,lcoe_it_usd_mwh,combined_eff,core_mw,bat_chem,bat_mwh,min_soc,passed,capex_musd,fuel_usd_mwh_it,annual_cost_musd,co2_t_yr"
    )
    .unwrap();

    for (sc, g, r) in &results {
        writeln!(
            w,
            "{},{},{:.1},{:.1},{:.2},{:.2},{:.4},{:.1},{},{:.1},{:.3},{},{:.1},{:.2},{:.1},{:.0}",
            sc.name,
            sc.source.name(),
            sc.gas,
            sc.co2,
            sc.capex,
            r.lcoe_it_usd_per_mwh,
            r.combined_eff,
            g.core,
            BATTERY_CHEMS[g.chem].name,
            g.bat,
            r.min_battery_soc,
            r.passed,
            r.capex_total_usd / 1e6,
            r.fuel_usd_per_mwh_it,
            r.annual_cost_usd / 1e6,
            r.co2_t_per_year
        )
        .unwrap();
    }

    println!(
        "Analiza wrażliwości: {} scenariuszy w {:.1}s",
        results.len(),
        t0.elapsed().as_secs_f64()
    );
    for (sc, g, r) in &results {
        println!(
            "{:<14} gaz={:>5.1} CO2={:>5.1} CAPEX×{:.2} -> LCOE {:>7.2} $/MWh_IT | eff {:>5.1}% | {} {:>5.0} MWh | minSoC {:.2} | passed {}",
            sc.name,
            sc.gas,
            sc.co2,
            sc.capex,
            r.lcoe_it_usd_per_mwh,
            r.combined_eff * 100.0,
            BATTERY_CHEMS[g.chem].name,
            g.bat,
            r.min_battery_soc,
            r.passed
        );
    }
}
