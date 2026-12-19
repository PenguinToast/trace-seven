"""Safety checks for E383 compact memory comparisons."""
from pathlib import Path, PurePosixPath
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_recent_results as results
import recent_worker
from scorecard import FINAL, load
from test_scorecard import fixtures


class CompactMemoryResults(unittest.TestCase):
    def test_only_treatment_has_separate_history_and_shared_gru_digests(self):
        protocol = results.PROTOCOL
        queue = dict(args=['.neural/recent-i'], worker='sha', torch='torch')
        hashes = {f: f for f in ('experiment.json', 'workload.json', 'scratch.pt')}
        shared = dict(behavior_sha256='1'*64)
        memory = dict(behavior_sha256='2'*64, baseline_behavior_sha256='1'*64)
        for arm, update in [('control', shared), ('recent', memory)]:
            identity, settings = results.bounded.worker(queue, hashes, arm, 503, protocol=protocol)
            cmd = recent_worker.command(PurePosixPath(queue['args'][0]), arm, 503, protocol.exe, False)
            self.assertEqual(identity['args'], cmd)
            self.assertEqual(settings['initial_sha256'], hashes['scratch.pt'])
            self.assertEqual(settings['start_iteration'], 0)
            self.assertEqual(results.bounded.raw_behavior(protocol, update, arm, []), '1'*64)
        for arm, bad in [('control', memory), ('recent', shared),
                         ('recent', dict(memory, behavior_sha256='1'*64)),
                         ('recent', dict(memory, runner_critic={}))]:
            with self.assertRaises(ValueError):
                results.bounded.raw_behavior(protocol, bad, arm, [])

    def test_reversed_pair_reports_recent_minus_gru_and_withholds_restored_rates(self):
        def panel(loss):
            opts, games, _ = load(list(fixtures(12, FINAL, transfer_loss=loss)), 0, 12, False)
            return opts, games

        good, weak = panel(False), panel(True)
        panels = {'direct': weak, 'recent-32': good, 'control-32': weak}
        paired = list(results.heads.compare(weak, good))
        recorded = dict(recent=paired, control=list(results.heads.compare(weak, weak)), paired=paired)
        clocks = dict(control={32: 900}, recent={32: 1800})
        for resumed in [False, True]:
            rows = list(results.compare(panels, 32, recorded, clocks, resumed))
            runner = {r['opponent']: r for r in rows if r['seat'] == 'runner'}
            self.assertEqual(runner['hard']['pp'], 0)
            row = runner['medium+guarded']
            self.assertEqual((row['games'], row['control'], row['recent']), (24, 0, 16))
            self.assertAlmostEqual(row['pp'], 200/3)
            rates = row['change_from_initial_pp_per_training_hour']
            if resumed:
                self.assertIsNone(rates)
            else:
                self.assertAlmostEqual(rates['recent'], 400/3)
        with self.assertRaises(ValueError):
            list(results.compare(panels, 32, dict(recorded, paired=[]), clocks, False))
