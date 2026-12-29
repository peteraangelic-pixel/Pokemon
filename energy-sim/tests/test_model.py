import math
import unittest

from energy_sim.cost import crf
from energy_sim.dispatch import simulate
from energy_sim.evolution import caps_to_genome, evolve, genome_to_caps
from energy_sim.optimize import _neighbors, evaluate
from energy_sim.parallel import evaluate_batch
from energy_sim.profiles import make_profiles
from energy_sim.techs import TECHS


class ModelTests(unittest.TestCase):
    def setUp(self):
        self.profiles = {
            "solar": [1.0, 0.0, 0.4, 0.0],
            "wind": [0.0, 0.2, 0.1, 0.0],
            "load_mw": [0.5, 0.5, 0.4, 0.3],
            "load_mw_base": 0.425,
        }
        self.caps = {
            "pv": 1.0, "wind": 0.5, "nuclear": 0.0, "geo": 0.0,
            "gas": 0.2, "li_p": 0.4, "li_e": 0.8,
            "fe_p": 0.1, "fe_e": 2.0,
        }

    def test_profiles_are_deterministic_and_normalized(self):
        first = make_profiles(load_mw=100.0, seed=7)
        second = make_profiles(load_mw=100.0, seed=7)
        self.assertEqual(first, second)
        self.assertEqual(len(first["load_mw"]), 8760)
        self.assertAlmostEqual(sum(first["solar"]) / 8760, 0.20, places=10)
        self.assertAlmostEqual(sum(first["wind"]) / 8760, 0.35, places=10)
        self.assertAlmostEqual(sum(first["load_mw"]) / 8760, 100.0, places=8)

    def test_annual_energy_balance(self):
        result = evaluate(self.profiles, self.caps, TECHS,
                          {"cyclic": False}, )
        sim = result["sim"]
        trace = simulate(self.profiles, self.caps, TECHS,
                         {"cyclic": False}, trace=True)["trace"]
        self.assertIsNotNone(trace)
        generated = sum(sim["gen"].values())
        stored_out = sum(item["out_mwh"] for item in sim["storage"].values())
        stored_in = sum(item["in_mwh"] for item in sim["storage"].values())
        left = generated + stored_out + sim["unserved_mwh"]
        right = sim["load_mwh"] + sim["curtail_mwh"] + stored_in
        self.assertAlmostEqual(left, right, places=7)
        for key in ("li_soc", "fe_soc"):
            self.assertTrue(all(value >= -1e-8 for value in trace[key]))

    def test_multiprocessing_matches_sequential(self):
        params = {"cyclic": False}
        sequential = evaluate_batch(
            self.profiles, [self.caps, self.caps], TECHS, params,
            backend="python", workers=1,
        )
        parallel = evaluate_batch(
            self.profiles, [self.caps, self.caps], TECHS, params,
            backend="python", workers=2,
        )
        self.assertEqual(len(parallel), 2)
        for expected, actual in zip(sequential, parallel):
            self.assertAlmostEqual(expected["objective_usd"], actual["objective_usd"], places=6)
            self.assertAlmostEqual(expected["sim"]["unserved_mwh"],
                                   actual["sim"]["unserved_mwh"], places=8)

    def test_coordinate_neighbors_can_add_and_remove_storage(self):
        empty = {key: 0.0 for key in self.caps}
        empty["gas"] = 1.0
        neighbors = _neighbors(empty, 100.0)
        self.assertTrue(any(item["li_p"] > 0.0 and item["li_e"] > 0.0
                            for item in neighbors))
        with_storage = dict(self.caps)
        neighbors = _neighbors(with_storage, 100.0)
        self.assertTrue(any(item["li_p"] == 0.0 and item["li_e"] == 0.0
                            for item in neighbors))

    def test_evolution_is_deterministic_across_backends(self):
        kwargs = dict(
            population=8, generations=3, elite=2, seed=7,
            co2_limit=50.0, backend="python",
        )
        sequential = evolve(self.profiles, TECHS, {"cyclic": False},
                            workers=1, **kwargs)
        parallel = evolve(self.profiles, TECHS, {"cyclic": False},
                          workers=2, **kwargs)
        self.assertEqual(sequential.evaluations, 24)
        self.assertEqual(len(sequential.history), 3)
        self.assertEqual(sequential.history, parallel.history)
        if sequential.best is None:
            self.assertIsNone(parallel.best)
        else:
            self.assertEqual(sequential.best["caps"], parallel.best["caps"])
            self.assertAlmostEqual(sequential.best["objective_usd"],
                                   parallel.best["objective_usd"], places=6)

    def test_genome_storage_duration_roundtrip(self):
        genome = caps_to_genome({"pv": 1.0, "li_p": 2.0, "li_e": 8.0}, 1.0)
        caps = genome_to_caps(genome)
        self.assertAlmostEqual(caps["li_e"], 8.0)
        self.assertAlmostEqual(caps["li_p"], 2.0)

    def test_crf_zero_rate(self):
        self.assertAlmostEqual(crf(0.0, 30.0), 1.0 / 30.0)
        self.assertTrue(math.isfinite(crf(0.07, 30.0)))


if __name__ == "__main__":
    unittest.main()
