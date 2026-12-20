"""E599. Verify only the second recurrent pass shifts on the matched opening."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest
import end_tiling
from test_span_results import panels
import tiling_results as results


def sample(slot):
    files = {}
    seed = (863, 877)[slot]
    # One 17-step sequence per seat, two blocks per sequence. The second
    # block starts at 16 in the ordinary pass and 1 in the shifted pass.
    sequences = 864
    live, allocated = 17*sequences, 32*sequences
    for j, lane in enumerate(results.base.LANES):
        raw = files[lane+'-workload.json'] = b'shared'
        assignment = end_tiling.assignment(seed, lane, digest(raw))
        enabled = j != slot
        tiling = dict(shifted=enabled, observations=live, sequences=sequences, blocks=2*sequences,
                      moved=sequences, base='a'*64, end='b'*64, applied=('b' if enabled else 'a')*64)
        counts = dict(forward=27, backward=27, board=2*allocated, actions=3*allocated)
        ordered = dict(observations=live, maxima=[2, 3], peaks=[1, 1], fallback='none', passes=[counts, counts])
        timer = dict(warm_rate=assignment, effective_lr=3e-6, effective_entropy=.003, total_s=1.,
                     ppo_no_prefill=True, ordered_ppo=ordered, tiling=tiling)
        padding = {k: dict(live=m*live, allocated=m*allocated)
                   for k, m in [('steps', 1), ('board', 2), ('actions', 3)]}
        epoch = dict(steps=live, choices=live, padding=padding, entropy=.1, behavior_kl=.01, clip_fraction=.05)
        for n in range(40):
            log = [dict(verified=432), dict(iteration=n, games=432, decisions=live),
                   dict(ppo=epoch), dict(ppo=dict(epoch, entropy=.2 if enabled else .1)), timer]
            files[f'{lane}/{n:04d}.ready.json'] = json.dumps(dict(log=log))
    return files


class TilingResults(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        scores, _ = panels()
        cls.grid = {k.replace('120', '16').replace('240', '40'): v for k, v in scores.items()}

    def test_opposite_lane_assignments_and_paired_outcomes(self):
        import bounded_replicates
        import retire_rounds

        spec = results.protocol()
        self.assertIn(spec.root, results.group_clock.ROOTS)
        self.assertEqual(results.base.study_for(results.plan.TARGET), spec)
        self.assertIs(retire_rounds.window_reader(spec.root), results)
        rows = []
        for i in range(2):
            files = sample(i)
            data = results.detail(files, self.grid, slot=i)
            rows.append(data['rows'])
            arm = data['training']['shifted']
            self.assertEqual(arm['lane'], f'lane{1-i}')
            timer = json.loads(files[arm['lane']+'/0039.ready.json'])['log'][-1]
            bounded_replicates.check_boost_timer(timer, arm['lane'], 39, spec,
                                                 seed=arm['seed'], workload=digest(b'shared'))
            with self.assertRaises(ValueError):
                bounded_replicates.check_boost_timer(timer, f'lane{i}', 39, spec,
                                                     seed=arm['seed'], workload=digest(b'shared'))
            self.assertEqual(arm['totals']['moved'], 864*40)
            self.assertEqual(arm['adam_steps']['40'], data['parent']['adam_steps'] + 54*40)
            self.assertAlmostEqual(arm['epoch2']['16']['entropy'], .2)
            self.assertEqual(len(data['families']['runner']['hard']['own']['families']), 12)
        for x, y in zip(*rows, strict=True):
            self.assertEqual((x['control'], x['shifted'], x['gains']), (y['shifted'], y['control'], y['losses']))
        self.assertTrue(any(x['pp'] != 0 for x in rows[0]))

    def test_reject_changed_counterfactual_and_first_epoch(self):
        files = sample(0)
        path = 'lane1/0000.ready.json'
        original = files[path]
        for field in ('base', 'entropy'):
            record = json.loads(original)
            log = record['log']
            if field == 'base':
                # The unused layout can pass the individual arm checks.
                log[-1]['tiling']['base'] = 'c'*64
            else:
                log[-3]['ppo']['entropy'] += .01
            files[path] = json.dumps(record)
            with self.assertRaisesRegex(ValueError, 'Changed opening'):
                results.detail(files, self.grid, slot=0)

    def test_bind_late_layout_to_applied_digest_and_both_passes(self):
        files = sample(1)
        path = 'lane0/0039.ready.json'
        original = files[path]
        for change in (dict(applied='a'*64), dict(observations=17*864-1), dict(sequences=862),
                       dict(blocks=1729), dict(shifted=False)):
            record = json.loads(original)
            record['log'][-1]['tiling'].update(change)
            files[path] = json.dumps(record)
            with self.assertRaises(ValueError):
                results.detail(files, self.grid, slot=1)


if __name__ == '__main__':
    unittest.main()
