use rayon::prelude::*;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

const R_GAS: f64 = 8.314462618; // J/(mol·K)

#[derive(Clone, Copy, Debug)]
struct GasSpecies {
    name: &'static str,
    is_fuel: bool,
    is_oxidizer: bool,
    /// Mole gazu powstające z 1 kg tego składnika po reakcji [mol/kg]
    gas_mol_per_kg: f64,
    /// Energia reakcji [MJ/kg]
    heat_mj_kg: f64,
    /// Średnie ciepło właściwe produktów [kJ/(kg·K)]
    cp_kj_kg_k: f64,
    /// Szacowany koszt przemysłowy [$/kg]
    cost_usd_kg: f64,
}

const DB: [GasSpecies; 16] = [
    // Tanie paliwa bez wodoru H2
    GasSpecies { name: "CH4",     is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 124.7, heat_mj_kg: 50.0,  cp_kj_kg_k: 2.1, cost_usd_kg: 0.35 },
    GasSpecies { name: "CH3OH",   is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 93.6,  heat_mj_kg: 22.7,  cp_kj_kg_k: 1.7, cost_usd_kg: 0.40 },
    GasSpecies { name: "C_coal",  is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 83.3,  heat_mj_kg: 32.8,  cp_kj_kg_k: 1.1, cost_usd_kg: 0.12 },
    GasSpecies { name: "NH3",     is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 117.6, heat_mj_kg: 18.6,  cp_kj_kg_k: 1.9, cost_usd_kg: 0.45 },
    GasSpecies { name: "Urea",    is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 66.6,  heat_mj_kg: 10.5,  cp_kj_kg_k: 1.4, cost_usd_kg: 0.35 },
    GasSpecies { name: "NaBH4",   is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 54.2,  heat_mj_kg: 25.0,  cp_kj_kg_k: 1.5, cost_usd_kg: 12.0 },
    GasSpecies { name: "Al",      is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 0.0,   heat_mj_kg: 31.0,  cp_kj_kg_k: 1.1, cost_usd_kg: 2.40 },
    GasSpecies { name: "Mg",      is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 0.0,   heat_mj_kg: 24.7,  cp_kj_kg_k: 1.1, cost_usd_kg: 3.20 },
    GasSpecies { name: "Si",      is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 0.0,   heat_mj_kg: 32.4,  cp_kj_kg_k: 1.0, cost_usd_kg: 2.00 },
    GasSpecies { name: "S",       is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 31.2,  heat_mj_kg: 9.3,   cp_kj_kg_k: 1.0, cost_usd_kg: 0.15 },
    GasSpecies { name: "Zn",      is_fuel: true,  is_oxidizer: false, gas_mol_per_kg: 0.0,   heat_mj_kg: 5.3,   cp_kj_kg_k: 0.8, cost_usd_kg: 2.80 },
    // Utleniacze
    GasSpecies { name: "NH4NO3",  is_fuel: false, is_oxidizer: true,  gas_mol_per_kg: 43.7,  heat_mj_kg: 1.5,   cp_kj_kg_k: 1.4, cost_usd_kg: 0.35 },
    GasSpecies { name: "KNO3",    is_fuel: false, is_oxidizer: true,  gas_mol_per_kg: 14.8,  heat_mj_kg: 0.0,   cp_kj_kg_k: 1.0, cost_usd_kg: 0.80 },
    GasSpecies { name: "H2O2",    is_fuel: false, is_oxidizer: true,  gas_mol_per_kg: 44.1,  heat_mj_kg: 2.9,   cp_kj_kg_k: 1.8, cost_usd_kg: 1.10 },
    GasSpecies { name: "H2O",     is_fuel: false, is_oxidizer: true,  gas_mol_per_kg: 55.5,  heat_mj_kg: 0.0,   cp_kj_kg_k: 2.0, cost_usd_kg: 0.001 },
    GasSpecies { name: "O2_air",  is_fuel: false, is_oxidizer: true,  gas_mol_per_kg: 31.2,  heat_mj_kg: 0.0,   cp_kj_kg_k: 1.0, cost_usd_kg: 0.05 },
];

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
}

#[derive(Clone, Debug)]
struct Genome {
    n_comp: usize, // 3..=5
    indices: [usize; 5],
    weights: [f64; 5],
}

impl Genome {
    fn random(rng: &mut Rng) -> Self {
        let n_comp = 3 + ((rng.next_u64() as usize) % 3);
        let mut indices = [0usize; 5];
        let mut weights = [0.0f64; 5];
        for i in 0..n_comp {
            indices[i] = (rng.next_u64() as usize) % DB.len();
            weights[i] = 0.05 + rng.f64();
        }
        Self { n_comp, indices, weights }
    }

    fn mutate(&self, rng: &mut Rng) -> Self {
        let mut g = self.clone();
        if rng.f64() < 0.20 {
            g.n_comp = 3 + ((rng.next_u64() as usize) % 3);
        }
        let pos = (rng.next_u64() as usize) % g.n_comp;
        if rng.f64() < 0.45 {
            g.indices[pos] = (rng.next_u64() as usize) % DB.len();
        } else {
            g.weights[pos] = (g.weights[pos] * (0.7 + 0.6 * rng.f64())).clamp(0.02, 2.0);
        }
        g
    }
}

#[derive(Clone)]
struct Eval {
    genome: Genome,
    gas_mol_kg: f64,
    t_adiab_k: f64,
    pv_mj_kg: f64, // P*V / m = n_gas * R * T_ad [MJ/kg]
    cost_usd_kg: f64,
    score: f64,
}

fn evaluate(g: &Genome) -> Eval {
    for i in 0..g.n_comp {
        for j in (i + 1)..g.n_comp {
            if g.indices[i] == g.indices[j] {
                return Eval { genome: g.clone(), gas_mol_kg: 0.0, t_adiab_k: 300.0, pv_mj_kg: 0.0, cost_usd_kg: 999.0, score: 0.0 };
            }
        }
    }

    let mut sum_w = 0.0;
    for i in 0..g.n_comp { sum_w += g.weights[i]; }

    let mut fuel_w = 0.0;
    let mut ox_w = 0.0;
    let mut gas_mol = 0.0;
    let mut heat_mj = 0.0;
    let mut cp = 0.0;
    let mut cost = 0.0;

    for i in 0..g.n_comp {
        let sp = DB[g.indices[i]];
        let w = g.weights[i] / sum_w;
        if sp.is_fuel { fuel_w += w; }
        if sp.is_oxidizer { ox_w += w; }
        gas_mol += w * sp.gas_mol_per_kg;
        heat_mj += w * sp.heat_mj_kg;
        cp += w * sp.cp_kj_kg_k;
        cost += w * sp.cost_usd_kg;
    }

    if fuel_w < 0.15 || ox_w < 0.30 {
        return Eval { genome: g.clone(), gas_mol_kg: 0.0, t_adiab_k: 300.0, pv_mj_kg: 0.0, cost_usd_kg: 999.0, score: 0.0 };
    }

    let stoich_util = (ox_w / (fuel_w * 1.5)).min(1.0);
    let eff_heat_mj = heat_mj * stoich_util;
    let t_adiab_k = (300.0 + (eff_heat_mj * 1000.0) / cp.max(0.5)).min(3600.0);
    let pv_mj_kg = (gas_mol * R_GAS * t_adiab_k) / 1e6;
    let score = pv_mj_kg / cost.max(0.05);

    Eval { genome: g.clone(), gas_mol_kg: gas_mol, t_adiab_k, pv_mj_kg, cost_usd_kg: cost, score }
}

fn main() {
    let t0 = Instant::now();
    let mut rng = Rng(0x9988_7766_5544_3322);
    let mut pop: Vec<Genome> = (0..2000).map(|_| Genome::random(&mut rng)).collect();
    let mut final_evals = Vec::new();

    for gen in 0..50 {
        let mut evals: Vec<Eval> = pop.par_iter().map(evaluate).collect();
        evals.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        if gen == 49 {
            final_evals = evals;
            break;
        }
        let parents: Vec<Genome> = evals.iter().take(20).map(|e| e.genome.clone()).collect();
        let mut next_pop = parents.clone();
        while next_pop.len() < 2000 {
            let p = &parents[(rng.next_u64() as usize) % parents.len()];
            next_pop.push(p.mutate(&mut rng));
        }
        pop = next_pop;
    }

    let f = File::create("gas_pressure_top.csv").expect("gas_pressure_top.csv");
    let mut w = BufWriter::new(f);
    writeln!(w, "rank,n_comp,gas_mol_kg,t_adiab_k,pv_mj_kg,cost_usd_kg,pv_per_usd,mixture").unwrap();
    for (i, e) in final_evals.iter().take(10).enumerate() {
        let mut sum_w = 0.0;
        for k in 0..e.genome.n_comp { sum_w += e.genome.weights[k]; }
        let mix: Vec<String> = (0..e.genome.n_comp)
            .map(|k| format!("{}:{:.0}%", DB[e.genome.indices[k]].name, 100.0 * e.genome.weights[k] / sum_w))
            .collect();
        writeln!(w, "{},{},{:.1},{:.0},{:.2},{:.3},{:.2},\"{}\"", i + 1, e.genome.n_comp, e.gas_mol_kg, e.t_adiab_k, e.pv_mj_kg, e.cost_usd_kg, e.score, mix.join(" + ")).unwrap();
    }
    println!("Gas pressure discovery zakonczone w {:.2}s", t0.elapsed().as_secs_f64());
}
