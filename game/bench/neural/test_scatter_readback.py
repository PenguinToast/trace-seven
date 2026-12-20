"""An aborted collector may cost time but cannot add training or change deals."""
import sys
from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import learning
import scatter_readback as trial


def trace_and_lanes():
    stamps, t, lanes = [], 0, [[], []]
    for i in range(16):
        mode = 'ABBA'[i//4]
        t += 200 if i%4 == 0 else 6 if mode == 'B' else 8
        stamps.append(dict(event='saved', index=17+2*i, clock=t))
        for lane in lanes:
            lane.append(dict(voluntary=7, repairs=int(i == 10), arena_s=1.))
    return stamps, lanes


class ScatterReadback(unittest.TestCase):
    def test_only_complete_ppo_and_timed_updates_are_counted(self):
        complete = [{key: 1} for key in ('arena', 'verified', 'replays', 'iteration', 'ppo', 'ppo', 'total_s')]
        tail = ('arena', 'verified', 'replays')
        log = complete*8 + complete[:3]
        self.assertEqual(trial.completed(log, 8, tail), [complete]*8)
        for bad in (log[:-1], log+[dict(iteration=8)], complete+log, log[:4]+log[5:], log+[dict(ppo={})]):
            with self.assertRaises(ValueError):
                trial.completed(bad, 8, tail)

    def test_shuffle_witness_matches_real_learner_through_next_update(self):
        actual, witness = (np.random.default_rng(1201) for _ in range(2))
        for blocks in (1070, 1088):
            rows = SimpleNamespace(rows=[[20, 4]]*(blocks*16-1))
            passes = []
            for _ in range(2):
                groups = list(learning.batches([rows], 16, 1024, actual, bucket=True))
                passes.append(dict(batches=len(groups), padding=dict(steps=dict(allocated=16*blocks))))
            trial.advance(witness, passes)
            self.assertEqual(witness.bit_generator.state, actual.bit_generator.state)
        passes[1]['batches'] -= 1
        with self.assertRaisesRegex(ValueError, 'batch coverage'):
            trial.advance(witness, passes)

    def test_resume_reproduces_every_available_action_and_finished_audit(self):
        for slot in (0, 1):
            old = trial.checkpoint(slot).parent/'0008'
            new = trial.ROOT/'graph'/old.parent.name/'0008'
            tapes = [[3, 2] for _ in range(432)]
            paths = {new.with_suffix('.choices.json'): tapes,
                     old.with_suffix('.failed.json' if slot else '.choices.json'):
                     [[3] if slot else [3, 2] for _ in range(432)]}
            for p in (old, new):
                paths[p.with_suffix('.json')] = dict(seed=12)
                paths[p.with_suffix('.audit.json')] = dict(checked=[1]*432, streamed=True, replayed=[], disputed=[])
            with patch.object(trial, 'read', side_effect=paths.__getitem__):
                self.assertEqual(trial.compare_abort(slot)['matched_actions'], 432 if slot else 864)
                tapes[23][0] = 1
                with self.assertRaisesRegex(ValueError, 'actions'):
                    trial.compare_abort(slot)
                tapes[23][0] = 3
                if not slot:
                    paths[old.with_suffix('.audit.json')]['checked'][1] = 2
                    with self.assertRaisesRegex(ValueError, 'audit'):
                        trial.compare_abort(slot)

    def test_delivery_accounts_for_replaced_frames_and_only_accepted_choices(self):
        audit = dict(checked=[dict(steps=2, passes=1)]*432, replayed=[5])
        proof = dict(frames=[8, 0, 1], before=[4, 0, 0], guard_s=.01, discarded=[2, 1],
                     ordered=[431, 290], wide=[0, 0], dynamic=[1, 1])
        calls = [dict(games=432, batches=8, neural_steps=433), dict(games=1, batches=1, neural_steps=1)]
        clock = dict(replays=12, dynamic=1)
        self.assertEqual(trial.check_delivery(proof, audit, calls, clock, 291, [4, 0, 0]), [12, 0, 1])
        for bad in (dict(before=[0, 0, 0]), dict(discarded=[0, 0]), dict(ordered=[431, 291])):
            with self.assertRaises(ValueError):
                trial.check_delivery(proof | bad, audit, calls, clock, 291, [4, 0, 0])

    def test_abba_excludes_first_update_of_each_four_and_never_sums_concurrent_clocks(self):
        trace, lanes = trace_and_lanes()
        result = trial.measure(trace, lanes)
        self.assertEqual([(b['first'], b['last']) for b in result['blocks']], [(9, 11), (13, 15), (17, 19), (21, 23)])
        for key, elapsed, repairs in [('ordinary', 48, 0), ('scatter', 36, 2)]:
            row = result[key]
            self.assertEqual((row['games'], row['repairs'], row['seconds']), (5184, repairs, elapsed))
        trace[2]['index'] = 3
        with self.assertRaisesRegex(ValueError, 'save clock'):
            trial.measure(trace, lanes)

    def test_whole_run_charges_failed_interval_and_restart_once_but_excludes_idle(self):
        trace, lanes = trace_and_lanes()
        before = dict(seconds=300., unix_end=1000.)
        after = dict(seconds=900., unix_start=1500., runs=[{}, dict(events=trace)])
        pair = [(dict(games=10368, decisions=500, checkpoints=[f'{i}/{n}' for n in range(24)],
                      suffix=dict(games=6912)), v)
                for i, v in enumerate(lanes)]
        with patch.object(trial, 'clock', side_effect=[before, after]), patch.object(trial, 'learner', side_effect=pair):
            result = trial.report()
        self.assertEqual((result['games'], result['seconds'], result['idle_excluded_s']), (20736, 1200, 500))
        self.assertEqual(result['games_h'], 62208)
        self.assertEqual(result['timeline']['games'], 13824)


if __name__ == '__main__':
    unittest.main()
