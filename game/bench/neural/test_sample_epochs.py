"""Stdlib checks for sampled PPO receipts, separate from ordinary pass checks."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from sample_epochs import check_sample_epochs, validate_sample_passes
from selfplay_cost import check_epochs


def padding(live, allocated):
    return dict(live=live, allocated=allocated, multiple=round(allocated/live, 3))


def sample(mode, tag, blocks, population_steps, population_choices, steps, choices, board, actions):
    selected = (blocks+1)//2
    return dict(steps=steps, choices=choices, policy_loss=-.00957, value_mse=.06599, entropy=.48878,
                change_loss=.04038, behavior_kl=.000137, clip_fraction=0.,
                block_sample=dict(mode=mode, batches=(blocks+63)//64, population_blocks=blocks,
                                  selected_blocks=selected, population_steps=population_steps,
                                  population_choices=population_choices, selection_sha256=tag*64),
                padding=dict(steps=padding(steps, selected*16), board=padding(*board), actions=padding(*actions)))


def records(mode='uniform', iteration=0):
    # E338 round 0. Both draws select 55 blocks but the tails, singleton menus
    # and voluntary actions have different counts. All 1499 choices earned credit.
    a = sample(mode, 'a', 109, 1679, 1499, 858, 771, (74679, 99216), (4670, 34816))
    b = sample(mode, 'b', 109, 1679, 1499, 837, 745, (72053, 100320), (4718, 38496))
    return [dict(verified=4), dict(iteration=iteration, decisions=1499, games=4, forced_passes=1390),
            dict(ppo=a), dict(ppo=b), dict(total_s=6.5, epochs_s=[1.98, 1.89])]


def passes(rows):
    return [r['ppo'] for r in rows if 'ppo' in r]


class SampleEpochTest(unittest.TestCase):
    def test_full_rollout_accounting_and_separate_ordinary_gate(self):
        for mode in ('uniform', 'priority'):
            rows = records(mode) + records(mode, 1)
            original = deepcopy(rows)
            updates, timings = check_sample_epochs(rows, mode)
            self.assertEqual(rows, original)
            self.assertEqual(updates, [rows[1], rows[6]])
            self.assertEqual(sum(u['decisions'] for u in updates), 2998)
            self.assertEqual(timings, [rows[4], rows[9]])
            with self.assertRaises(ValueError):
                check_epochs(rows, 2)

    def test_audit_binding_is_independent_of_matching_receipts(self):
        epochs = passes(records())
        validate_sample_passes(epochs, 'uniform', steps=1679, choices=1499)
        for mode, n, c in [('uniform', 3069, 1499), ('uniform', 1679, 1498), ('priority', 1679, 1499),
                           ('control', 1679, 1499), ('uniform', 1679., 1499)]:
            with self.subTest(mode=mode, steps=n, choices=c), self.assertRaises(ValueError):
                validate_sample_passes(epochs, mode, steps=n, choices=c)
        rows = records()
        rows[1]['decisions'] = 771
        with self.assertRaises(ValueError):
            check_sample_epochs(rows, 'uniform')

    def test_shape_bucket_boundary_and_unpaired_tail(self):
        for blocks, batches, kept in [(63, 1, 32), (64, 1, 32), (65, 2, 33), (128, 2, 64), (129, 3, 65)]:
            with self.subTest(blocks=blocks):
                epochs = [sample('priority', tag, blocks, blocks*16, blocks*8, kept*16, kept*8,
                                 (kept*32, kept*32), (kept*24, kept*32)) for tag in 'ac']
                validate_sample_passes(epochs, 'priority', steps=blocks*16, choices=blocks*8)
                receipt = epochs[0]['block_sample']
                self.assertEqual(receipt['batches'], batches)
                self.assertEqual(receipt['selected_blocks'], kept)
                receipt['selected_blocks'] -= 1
                with self.assertRaises(ValueError):
                    validate_sample_passes(epochs, 'priority', steps=blocks*16, choices=blocks*8)

    def test_strict_receipt_schema_and_full_population(self):
        for key, value in [('batches', 1), ('population_blocks', 110), ('selected_blocks', 54),
                           ('population_steps', 1678), ('population_choices', 1499.), ('mode', 'priority'),
                           ('selection_sha256', 'a'*64), ('selection_sha256', 'B'*64),
                           ('selection_sha256', 'b'*63), ('extra', True)]:
            epochs = passes(records())
            epochs[1]['block_sample'][key] = value
            with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                validate_sample_passes(epochs, 'uniform', steps=1679, choices=1499)

    def test_impossible_omitted_population_and_too_many_short_histories(self):
        # 1679 - 858 = 821 omitted rows. At most 821 voluntary decisions fit.
        rows = records()
        rows[2]['ppo']['choices'] = 677
        with self.assertRaises(ValueError):
            check_sample_epochs(rows, 'uniform')
        rows = records()
        # Even with all 54 discarded blocks full, at most 864 rows can be omitted.
        rows[2]['ppo'].update(steps=814)
        rows[2]['ppo']['padding']['steps'] = padding(814, 880)
        with self.assertRaises(ValueError):
            check_sample_epochs(rows, 'uniform')
        rows = records()
        rows[1]['games'] = 2  # four tails cannot contain 65 padding rows
        with self.assertRaises(ValueError):
            check_sample_epochs(rows, 'uniform')

    def test_nonfinite_metrics_and_false_coverage(self):
        for field, value in [('behavior_kl', float('nan')), ('entropy', -1), ('clip_fraction', 1.1),
                             ('change_loss', True), ('value_mse', float('inf')), ('steps', 0)]:
            rows = records()
            rows[2]['ppo'][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                check_sample_epochs(rows, 'uniform')
        for field, value in [('steps', padding(858, 896)), ('board', padding(74679, 99217)),
                             ('actions', padding(858+770, 34816)),
                             ('actions', dict(padding(4670, 34816), multiple=1.))]:
            rows = records()
            rows[2]['ppo']['padding'][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                check_sample_epochs(rows, 'uniform')

    def test_refuse_unsealed_repeated_or_malformed_updates(self):
        rows = records()
        for bad in [[], rows[:-1], rows[2:], rows[:3] + rows[4:], rows[:4]+rows[3:],
                    rows + rows, rows[:-1]+[dict(total_s=4., epochs_s=[2.])],
                    rows[:3]+[dict(rows[3], total_s=4.)]+rows[4:]]:
            with self.assertRaises(ValueError):
                check_sample_epochs(bad, 'uniform')
        for key in ('padding', 'block_sample', 'policy_loss'):
            bad = records()
            del bad[2]['ppo'][key]
            with self.assertRaises(ValueError):
                check_sample_epochs(bad, 'uniform')


if __name__ == '__main__':
    unittest.main()
