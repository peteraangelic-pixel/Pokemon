import unittest

from energy_sim import ffi
from energy_sim.evolution import evolve
from energy_sim.optimize import CAP_KEYS, evaluate
from energy_sim.profiles import make_profiles
from energy_sim.techs import TECHS


class FfiTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not ffi.available():
            raise unittest.SkipTest("Rust library is not built; run cargo build --release first")

    def assert_result_close(self, left, right, label):
        for key in CAP_KEYS:
            a = float(left["caps"].get(key, 0.0))
            b = float(right["caps"].get(key, 0.0))
            self.assertAlmostEqual(a, b, delta=max(1e-6, abs(a) * 1e-7),
                                   msg=f"{label}: caps.{key}")
        for key in ("annual_cost_usd", "objective_usd", "lcoe_usd_mwh",
                    "eue_frac", "co2_g_kwh", "curtail_mwh", "unserved_mwh",
                    "materials_t", "land_km2"):
            a, b = left[key], right[key]
            self.assertAlmostEqual(a, b, delta=max(1e-6, abs(a) * 1e-7),
                                   msg=f"{label}: {key}")

    def test_full_evolution_ffi_matches_python(self):
        profiles = make_profiles(load_mw=100.0, seed=1)
        params = {"wacc": 0.07, "unserved_usd_mwh": 1000.0}
        for co2_limit in (None, 50.0, 20.0):
            label = "no-CO2-limit" if co2_limit is None else f"CO2<={int(co2_limit)}"
            ffi_run = evolve(
                profiles, TECHS, params, population=48, generations=6, elite=8,
                seed=1, eue_target=0.001, co2_limit=co2_limit,
                backend="ffi", workers=2,
            )
            python_run = evolve(
                profiles, TECHS, params, population=48, generations=6, elite=8,
                seed=1, eue_target=0.001, co2_limit=co2_limit,
                backend="python", workers=1,
            )
            self.assertEqual(ffi_run.evaluations, python_run.evaluations, label)
            self.assertEqual(len(ffi_run.history), len(python_run.history), label)
            for generation, (ffi_row, python_row) in enumerate(
                    zip(ffi_run.history, python_run.history)):
                self.assertEqual(ffi_row["evaluated"], python_row["evaluated"],
                                 f"{label} generation {generation}")
                self.assertEqual(ffi_row["feasible_count"], python_row["feasible_count"],
                                 f"{label} generation {generation}")
                for key in ("best_objective_usd", "best_lcoe_usd_mwh",
                            "best_eue_frac", "best_co2_g_kwh",
                            "best_feasible_objective_usd", "best_feasible_lcoe_usd_mwh"):
                    a, b = ffi_row[key], python_row[key]
                    if a is None or b is None:
                        self.assertEqual(a, b, f"{label} generation {generation}: {key}")
                    else:
                        self.assertAlmostEqual(a, b, delta=max(1e-5, abs(a) * 1e-7),
                                               msg=f"{label} generation {generation}: {key}")
            if ffi_run.best is None or python_run.best is None:
                self.assertIsNone(ffi_run.best, label)
                self.assertIsNone(python_run.best, label)
            else:
                self.assert_result_close(ffi_run.best, python_run.best, label + ": best")
            self.assertEqual(len(ffi_run.top), len(python_run.top), label)
            for rank, (ffi_result, python_result) in enumerate(
                    zip(ffi_run.top, python_run.top), start=1):
                self.assert_result_close(ffi_result, python_result,
                                         f"{label}: top {rank}")

    def test_batch_matches_python_reference(self):
        profiles = {
            "solar": [1.0, 0.0, 0.4, 0.0],
            "wind": [0.0, 0.2, 0.1, 0.0],
            "load_mw": [0.5, 0.5, 0.4, 0.3],
            "load_mw_base": 0.425,
        }
        caps_list = [
            {"pv": 1.0, "wind": 0.5, "nuclear": 0.1, "geo": 0.05,
             "gas": 0.2, "li_p": 0.4, "li_e": 0.8, "fe_p": 0.1, "fe_e": 2.0},
            {"pv": 0.0, "wind": 0.0, "nuclear": 0.0, "geo": 0.0,
             "gas": 1.0, "li_p": 0.0, "li_e": 0.0, "fe_p": 0.0, "fe_e": 0.0},
        ]
        params = {"cyclic": False, "wacc": 0.07, "unserved_usd_mwh": 1000.0}
        metrics = ffi.simulate_batch(profiles, caps_list, TECHS, params)
        self.assertEqual(len(metrics), 2)
        for caps, metric in zip(caps_list, metrics):
            expected = evaluate(profiles, caps, TECHS, params)
            actual = ffi.metrics_to_result(metric, caps, params)
            for key in ("annual_cost_usd", "objective_usd", "lcoe_usd_mwh",
                        "co2_g_kwh", "materials_t", "land_km2", "curtail_mwh",
                        "unserved_mwh"):
                self.assertAlmostEqual(expected[key], actual[key],
                                       delta=max(1e-7, abs(expected[key]) * 1e-8), msg=key)
            for key in expected["sim"]["gen"]:
                self.assertAlmostEqual(expected["sim"]["gen"][key],
                                       actual["sim"]["gen"][key], places=7, msg=key)
            for key in ("liion", "ironair"):
                for field in ("in_mwh", "out_mwh", "cycles"):
                    self.assertAlmostEqual(expected["sim"]["storage"][key][field],
                                           actual["sim"]["storage"][key][field],
                                           places=7, msg=f"{key}.{field}")


if __name__ == "__main__":
    unittest.main()
