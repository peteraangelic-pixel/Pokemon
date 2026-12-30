use rayon::prelude::*;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

/// Baza realnych, nietoksycznych lub zamknięto-obiegowych składników chemicznych
/// (enthalpia tworzenia dH_f [kJ/mol], masa molowa [g/mol], gęstość [g/cm3], potencjał redoks [V], czy czysty produkt)
#[derive(Clone, Copy, Debug)]
struct Species {
    name: &'static str,
    role: Role,
    molar_mass: f64,     // g/mol
    density: f64,        // g/cm^3
    energy_mj_kg: f64,   // efektywna gęstość energii w reakcji utleniania/redoks [MJ/kg]
    temp_k: f64,         // typowa temperatura pracy [K]
    clean_score: f64,    // 1.0 = całkowicie czysty (H2O, N2, stały tlenek do recyklingu)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Fuel,
    Oxidizer,
    Mediator, // katalizator / nośnik jonów / elektrolit
}

const SPECIES_DB: [Species; 14] = [
    // Paliwa wysokoenergetyczne (bez CO2)
    Species { name: "Li",    role: Role::Fuel,     molar_mass: 6.94,  density: 0.534, energy_mj_kg: 43.0,  temp_k: 850.0,  clean_score: 0.95 },
    Species { name: "B",     role: Role::Fuel,     molar_mass: 10.81, density: 2.34,  energy_mj_kg: 58.9,  temp_k: 1400.0, clean_score: 0.98 },
    Species { name: "Al",    role: Role::Fuel,     molar_mass: 26.98, density: 2.70,  energy_mj_kg: 31.0,  temp_k: 1100.0, clean_score: 1.00 },
    Species { name: "Mg",    role: Role::Fuel,     molar_mass: 24.31, density: 1.74,  energy_mj_kg: 24.7,  temp_k: 950.0,  clean_score: 1.00 },
    Species { name: "Si",    role: Role::Fuel,     molar_mass: 28.09, density: 2.33,  energy_mj_kg: 32.4,  temp_k: 1300.0, clean_score: 1.00 },
    Species { name: "Fe",    role: Role::Fuel,     molar_mass: 55.85, density: 7.87,  energy_mj_kg: 7.4,   temp_k: 900.0,  clean_score: 1.00 },
    Species { name: "NH3",   role: Role::Fuel,     molar_mass: 17.03, density: 0.68,  energy_mj_kg: 18.6,  temp_k: 750.0,  clean_score: 0.92 },
    Species { name: "NaBH4", role: Role::Fuel,     molar_mass: 37.83, density: 1.07,  energy_mj_kg: 25.0,  temp_k: 360.0,  clean_score: 0.96 },
    // Utleniacze / akceptory
    Species { name: "O2_air",role: Role::Oxidizer, molar_mass: 32.00, density: 0.0014,energy_mj_kg: 0.0,   temp_k: 300.0,  clean_score: 1.00 },
    Species { name: "H2O_st",role: Role::Oxidizer, molar_mass: 18.02, density: 1.00,  energy_mj_kg: 0.0,   temp_k: 450.0,  clean_score: 1.00 },
    Species { name: "H2O2",  role: Role::Oxidizer, molar_mass: 34.01, density: 1.45,  energy_mj_kg: 2.9,   temp_k: 350.0,  clean_score: 1.00 },
    // Mediatory / katalizatory / nośniki (poprawiają kinetykę i obniżają barierę aktywacji)
    Species { name: "Ga_In", role: Role::Mediator, molar_mass: 80.0,  density: 6.20,  energy_mj_kg: 0.0,   temp_k: 310.0,  clean_score: 1.00 }, // ciekły metal rozbijający warstwę pasywną Al!
    Species { name: "Ni_CeO2",role:Role::Mediator, molar_mass: 100.0, density: 6.50,  energy_mj_kg: 0.0,   temp_k: 800.0,  clean_score: 1.00 },
    Species { name: "KOH_aq",role: Role::Mediator, molar_mass: 56.11, density: 1.45,  energy_mj_kg: 0.0,   temp_k: 350.0,  clean_score: 0.95 },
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
struct ChemGenome {
    /// 3 do 8 składników (indeksy w SPECIES_DB) + ich ułamki masowe
    n_comp: usize,
    indices: [usize; 8],
    weights: [f64; 8],
}

impl ChemGenome {
    fn random(rng: &mut Rng) -> Self {
        let n_comp = 3 + ((rng.next_u64() as usize) % 6); // 3..=8
        let mut indices = [0usize; 8];
        let mut weights = [0.0f64; 8];
        for i in 0..n_comp {
            indices[i] = (rng.next_u64() as usize) % SPECIES_DB.len();
            weights[i] = 0.05 + rng.f64();
        }
        Self { n_comp, indices, weights }
    }

    fn mutate(&self, rng: &mut Rng) -> Self {
        let mut g = self.clone();
        if rng.f64() < 0.20 {
            g.n_comp = 3 + ((rng.next_u64() as usize) % 6);
        }
        let pos = (rng.next_u64() as usize) % g.n_comp;
        if rng.f64() < 0.45 {
            g.indices[pos] = (rng.next_u64() as usize) % SPECIES_DB.len();
        } else {
            g.weights[pos] = (g.weights[pos] * (0.7 + 0.6 * rng.f64())).clamp(0.02, 2.0);
        }
        g
    }
}

#[derive(Clone, Debug)]
struct ChemEval {
    genome: ChemGenome,
    energy_mj_kg: f64,
    energy_mj_l: f64,
    cabinet_kw_for_72h: f64, // moc ciągła z 1 szafy (~1000 L) przez 72h
    clean_score: f64,
    synergy_bonus: f64,
    score: f64,
}

fn evaluate(g: &ChemGenome) -> ChemEval {
    // Wymóg 1: wszystkie składniki w mieszaninie muszą być unikalne
    for i in 0..g.n_comp {
        for j in (i + 1)..g.n_comp {
            if g.indices[i] == g.indices[j] {
                return ChemEval {
                    genome: g.clone(),
                    energy_mj_kg: 0.0,
                    energy_mj_l: 0.0,
                    cabinet_kw_for_72h: 0.0,
                    clean_score: 0.0,
                    synergy_bonus: 1.0,
                    score: 0.0,
                };
            }
        }
    }

    let mut sum_w = 0.0;
    for i in 0..g.n_comp {
        sum_w += g.weights[i];
    }

    let mut fuel_mass_frac = 0.0;
    let mut ox_mass_frac = 0.0;
    let mut med_mass_frac = 0.0;
    let mut has_al = false;
    let mut has_gain = false;
    let mut has_h2o = false;

    let mut e_fuel_mj_kg = 0.0;
    let mut inv_density = 0.0;
    let mut clean = 1.0;

    for i in 0..g.n_comp {
        let sp = SPECIES_DB[g.indices[i]];
        let w = g.weights[i] / sum_w;
        match sp.role {
            Role::Fuel => {
                fuel_mass_frac += w;
                e_fuel_mj_kg += w * sp.energy_mj_kg;
            }
            Role::Oxidizer => ox_mass_frac += w,
            Role::Mediator => med_mass_frac += w,
        }
        if sp.name == "Al" && w >= 0.05 { has_al = true; }
        if sp.name == "Ga_In" && w >= 0.02 { has_gain = true; }
        if (sp.name == "H2O_st" || sp.name == "H2O2") && w >= 0.15 { has_h2o = true; }

        inv_density += w / sp.density.max(0.1);
        clean *= sp.clean_score.powf(w);
    }

    // Wymóg 2: realny bilans stechiometryczny (utleniacz musi stanowić min. ~35% masy, inaczej paliwo nie spali się w całości)
    if fuel_mass_frac < 0.10 || ox_mass_frac < 0.25 {
        return ChemEval {
            genome: g.clone(),
            energy_mj_kg: 0.0,
            energy_mj_l: 0.0,
            cabinet_kw_for_72h: 0.0,
            clean_score: 0.0,
            synergy_bonus: 1.0,
            score: 0.0,
        };
    }

    // Limit stechiometryczny: nadmiar paliwa bez utleniacza nie daje energii
    let stoich_util = (ox_mass_frac / (fuel_mass_frac * 0.9)).min(1.0);
    let e_mj_kg = e_fuel_mj_kg * stoich_util;

    // Realistyczna synergia: mediator >= 2% masy poprawia kinetykę
    let mut synergy = if med_mass_frac >= 0.02 { 1.10 } else { 0.92 };
    if has_al && has_gain && has_h2o {
        synergy *= 1.15;
    }

    let eff_mj_kg = e_mj_kg * synergy;
    let avg_density = 1.0 / inv_density.max(0.1);
    let eff_mj_l = eff_mj_kg * avg_density;

    // Szafa wielkości lodówki: ~800 L objętości roboczej (reszta to wymiennik/ogniwo)
    // Sprawność konwersji na prąd (SOFC / TPV / ogniwo): ~55%
    let cabinet_kwh_el = (eff_mj_l * 800.0 * 0.55) / 3.6;
    let cabinet_kw_for_72h = cabinet_kwh_el / 72.0;

    let score = if clean >= 0.95 {
        eff_mj_l * clean * synergy
    } else {
        0.0
    };

    ChemEval {
        genome: g.clone(),
        energy_mj_kg: eff_mj_kg,
        energy_mj_l: eff_mj_l,
        cabinet_kw_for_72h,
        clean_score: clean,
        synergy_bonus: synergy,
        score,
    }
}

fn main() {
    let t0 = Instant::now();
    let generations = 50;
    let pop_size = 2000;
    let top_k = 20;

    let mut rng = Rng(0xCAFE_BABE_2026_1229);
    let mut pop: Vec<ChemGenome> = (0..pop_size).map(|_| ChemGenome::random(&mut rng)).collect();
    let mut final_evals = Vec::new();

    for gen in 0..generations {
        let mut evals: Vec<ChemEval> = pop.par_iter().map(evaluate).collect();
        evals.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());

        if gen == generations - 1 {
            final_evals = evals;
            break;
        }

        let parents: Vec<ChemGenome> = evals.iter().take(top_k).map(|e| e.genome.clone()).collect();
        let mut next_pop = parents.clone();
        while next_pop.len() < pop_size {
            let p = &parents[(rng.next_u64() as usize) % parents.len()];
            next_pop.push(p.mutate(&mut rng));
        }
        pop = next_pop;
    }

    let f = File::create("chem_top_solutions.csv").expect("chem_top_solutions.csv");
    let mut w = BufWriter::new(f);
    writeln!(w, "rank,n_comp,energy_mj_kg,energy_mj_l,cabinet_kw_72h,clean_score,synergy,mixture").unwrap();

    for (i, e) in final_evals.iter().take(15).enumerate() {
        let mut sum_w = 0.0;
        for k in 0..e.genome.n_comp { sum_w += e.genome.weights[k]; }
        let mix: Vec<String> = (0..e.genome.n_comp)
            .map(|k| format!("{}:{:.0}%", SPECIES_DB[e.genome.indices[k]].name, 100.0 * e.genome.weights[k] / sum_w))
            .collect();
        writeln!(
            w,
            "{},{},{:.2},{:.2},{:.1},{:.3},{:.2},\"{}\"",
            i + 1,
            e.genome.n_comp,
            e.energy_mj_kg,
            e.energy_mj_l,
            e.cabinet_kw_for_72h,
            e.clean_score,
            e.synergy_bonus,
            mix.join(" + ")
        ).unwrap();
    }

    println!("Chem discovery zakonczone w {:.2}s", t0.elapsed().as_secs_f64());
}
