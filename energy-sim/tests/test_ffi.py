import unittest

from energy_sim import ffi
from energy_sim.optimize import evaluate
from energy_sim.techs import TECHS


class FfiTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not ffi.available():
            raise unittest.SkipTest("Rust library is not built; run cargo build --release first")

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
