"""Two-pass workload accounting and conservative collector boundaries."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve_contention import compare
from test_curve_phases import example


def fixture():
    clock, files, _ = example()
    for key, raw in files.items():
        marker = json.loads(raw)
        # Make the very last learner twice as large at the same elapsed time.
        steps = 16384 if key == 'lane1/0003.ready.json' else 8192
        board, actions = steps*32, steps*8
        counts = dict(board=board, actions=actions, forward=steps//1024, backward=steps//1024)
        padding = {k: dict(live=n, allocated=n)
                   for k, n in dict(steps=steps, board=board, actions=actions).items()}
        for row in marker['log'][-3:-1]:
            row['ppo'].update(steps=steps, padding=padding)
        record = dict(maxima=[32, 8], peaks=[1, 1], fallback='none',
                      observations=steps, passes=[counts, counts])
        marker['log'][-1].update(ppo_no_prefill=True, ordered_ppo=record)
        files[key] = json.dumps(marker).encode()
    return clock, files


class ContentionTest(unittest.TestCase):
    def test_interleaved_learners_and_both_passes_use_only_certain_interior_samples(self):
        clock, files = fixture()
        # PPO starts in [1012,1013] and ends in [1016,1017]. The guaranteed
        # overlap is [1013,1016], so use only [1014,1015) on this update.
        samples = [(t, 99) for t in (1013.99, 1015, 1083.99, 1085)]
        samples += [(1014, 40), (1024, 50), (1084, 80)]
        result = compare(clock, files, sorted(samples))
        earlier, drained = result['earlier'], result['drained']
        self.assertEqual(result['final_update'], 'lane1/0003')
        self.assertEqual(result['final_gate_after_collection_s'], 1.)
        self.assertEqual(earlier['seconds'], 7*4)
        self.assertEqual(earlier['minimum_overlap_s'], 7*3)
        self.assertEqual(earlier['updates_overlapping'], 7)
        self.assertEqual(earlier['minibatches'], 7*8*2)
        self.assertEqual(earlier['observations_s'], 8192/4)
        self.assertEqual(earlier['allocated_slots'], 7*8192*40*2)
        self.assertEqual(result['slots_s_ratio'], 2.)
        self.assertEqual(earlier['activity_pct'], 45.)
        self.assertEqual(drained['minimum_overlap_s'], 0.)
        self.assertEqual(drained['activity_pct'], 80.)

    def test_reject_misordered_final_gate_or_incomplete_second_pass(self):
        clock, files = fixture()
        clock['runs'][1]['events'][-2]['index'] -= 1
        with self.assertRaisesRegex(ValueError, 'duplex order'):
            compare(clock, files, [])
        clock, files = fixture()
        path = 'lane1/0003.ready.json'
        marker = json.loads(files[path])
        marker['log'][-1]['ordered_ppo']['passes'][1]['actions'] -= 16
        files[path] = json.dumps(marker).encode()
        with self.assertRaisesRegex(ValueError, 'coverage'):
            compare(clock, files, [])


if __name__ == '__main__':
    unittest.main()
