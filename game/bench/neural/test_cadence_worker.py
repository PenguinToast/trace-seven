"""E1304. Same order head, distinct paired schedules and checked restart state."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_gate import _adapt
import queue_cadence as worker
import queue_sequence as first
from span_window import _bind
import test_sequence_worker as fixtures


class CadenceWorker(unittest.TestCase):
    setUp = _bind(fixtures.SequenceWorker.setUp, worker=worker)
    row = _bind(_adapt(fixtures.SequenceWorker.row, 'sequence-a', 'cadence-a'), worker=worker)

    def test_replicate_recipe_with_new_games_and_the_same_reach_parents(self):
        first_pins = first._fixed()
        self.assertEqual({k for k, v in first_pins.items() if worker._fixed()[k] != v}, {'native_audit.py'})
        self.assertEqual(worker.SEEDS, {'cadence-a': (1993, 1993), 'cadence-b': (1997, 1997)})
        self.assertTrue(set(worker.WORKLOADS.values()).isdisjoint(first.WORKLOADS.values()))
        for old, job in zip(first.SEEDS, worker.SEEDS, strict=True):
            self.assertEqual(worker.parents.STREAMS[job], first.parents.STREAMS[old])
            self.assertEqual(worker.TREATMENT[job], first.TREATMENT[old])
            for smoke in (True, False):
                root = Path('.neural')/job
                commands = [worker.command(root, i, seed, worker.EXE, smoke)
                            for i, seed in enumerate(worker.SEEDS[job])]
                self.assertEqual(commands[0][2:], commands[1][2:])
                self.assertEqual(Path(commands[0][commands[0].index('--checkpoint')+1]), root/'scratch.pt')
                for slot, lane in enumerate(worker.LANES):
                    row = self.row(slot, job=job, smoke=smoke)
                    tag = worker.CROSSOVER.verify_marker(row, job, lane, 0, smoke=smoke)
                    self.assertEqual((tag['backwards'], tag['steps']), (4, 4))
                    log = row['log']
                    record = log[-1]['warm_rate']
                    self.assertEqual(record['forecast'], first.mode(old, slot))
                    with self.assertRaises(ValueError):
                        first.verify(log)
                    wrong_deal = (first.SMOKE if smoke else first.WORKLOADS)[old+'-0']
                    for field, change in ((record, dict(seed=first.SEEDS[old][0])),
                                          (record, dict(workload=wrong_deal)),
                                          (row['referee'], dict(seed=old+'-0/0/0')),
                                          (record, dict(forecast=first.mode(old, 1-slot)))):
                        with self.subTest(job=job, change=change), patch.dict(field, change), self.assertRaises(ValueError):
                            worker.CROSSOVER.verify_marker(row, job, lane, 0, smoke=smoke)

    def test_restart_matches_ages_and_first_labels_on_fresh_workloads(self):
        check = fixtures.SequenceWorker.test_resumed_prefix_rechecks_both_optimizer_ages_and_paired_first_labels
        _bind(_adapt(check, 'sequence-a', 'cadence-a'), worker=worker)(self)


if __name__ == '__main__':
    unittest.main()
