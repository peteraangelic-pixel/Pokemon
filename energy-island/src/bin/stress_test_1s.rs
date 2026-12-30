use std::fs::File;
use std::io::{BufWriter, Write};

fn main() {
    // Parametry zwycięzcy (Rank #1 z 240k symulacji: HTGR-TPV-sCO2 + LFP-Ind)
    let core_mw = 474.3_f64;
    let combined_eff = 0.3986_f64;
    let base_el_mw = core_mw * combined_eff; // ~189.06 MW

    let bat_cap_mwh = 346.3_f64;
    let bat_max_mw = bat_cap_mwh * 1.31; // ~453.6 MW
    let bat_eff = 0.955_f64;

    let tes_cap_mwh = 503.6_f64;
    let orc_eff = 0.4013_f64;

    let mut bat_mwh = bat_cap_mwh * 0.60;
    let mut tes_mwh = tes_cap_mwh * 0.50;
    let mut min_soc = 0.60_f64;
    let mut unserved_mwh = 0.0_f64;
    let mut max_ramp_mw_s = 0.0_f64;
    let mut prev_load = 75.0_f64;

    let dt_h = 1.0 / 3600.0; // 1 sekunda!

    let f = File::create("stress_test_1s.csv").expect("stress_test_1s.csv");
    let mut w = BufWriter::new(f);
    writeln!(w, "sec,load_mw,gen_mw,bat_mw,soc,tes_mwh,unserved_mwh").unwrap();

    for sec in 0..86400 {
        // Profil 1-sekundowy z gwałtownymi skokami 75 MW <-> 250 MW (1s ramp)
        let cycle = sec % 5400; // co 90 min
        let load_mw = if cycle < 600 {
            75.0 // 30% checkpoint
        } else if cycle < 4500 {
            200.0 // 80% trening
        } else {
            250.0 // 100% burst
        };

        let ramp = (load_mw - prev_load).abs();
        if ramp > max_ramp_mw_s {
            max_ramp_mw_s = ramp;
        }
        prev_load = load_mw;

        // Awaria N-1: między 12:00 a 14:00 (sekundy 43200..50400) wypada 25% mocy wytwórczej
        let gen_mw = if (43200..50400).contains(&sec) {
            base_el_mw * 0.75
        } else {
            base_el_mw
        };

        let net_mw = gen_mw - load_mw;
        let mut bat_mw = 0.0;

        if net_mw >= 0.0 {
            let space = (bat_cap_mwh - bat_mwh).max(0.0);
            let ch = net_mw.min(bat_max_mw).min(space / (dt_h * bat_eff));
            bat_mwh += ch * dt_h * bat_eff;
            bat_mw = -ch;
            let rem = net_mw - ch;
            if rem > 0.0 {
                tes_mwh = (tes_mwh + rem * dt_h).min(tes_cap_mwh);
            }
        } else {
            let def = -net_mw;
            let dis = def.min(bat_max_mw).min((bat_mwh * bat_eff) / dt_h);
            bat_mwh -= (dis * dt_h) / bat_eff;
            bat_mw = dis;
            let rem = def - dis;
            if rem > 0.0 {
                let from_tes = rem.min((tes_mwh * orc_eff) / dt_h);
                tes_mwh -= (from_tes * dt_h) / orc_eff;
                unserved_mwh += (rem - from_tes) * dt_h;
            }
        }

        let soc = bat_mwh / bat_cap_mwh;
        if soc < min_soc {
            min_soc = soc;
        }

        // Zapisujemy co 600s (co 10 min) dla czytelności CSV
        if sec % 600 == 0 {
            writeln!(w, "{},{:.1},{:.1},{:.1},{:.3},{:.1},{:.4}", sec, load_mw, gen_mw, bat_mw, soc, tes_mwh, unserved_mwh).unwrap();
        }
    }

    println!(
        "Stress test 1s (86400 krokow + awaria N-1 -25% przez 2h): max_ramp={:.0} MW/s | min_soc={:.1}% | unserved={:.4} MWh",
        max_ramp_mw_s,
        min_soc * 100.0,
        unserved_mwh
    );
}
