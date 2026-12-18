"""An ABBA timing run must change only its named optimization."""
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from submission_bench import check_update, phase_totals
import test_native_resume as fixture


class SubmissionTest(unittest.TestCase):
    setUp = fixture.NativeResumeTest.setUp
    args = fixture.NativeResumeTest.args
    play = fixture.NativeResumeTest.play
    simulate = fixture.NativeResumeTest.simulate

    def test_padding_checks_weights_moments_and_resumable_recipe(self):
        dense = self.args('baseline', '--resumable')
        padded = self.args('padded', '--resumable', '--catalogue-padding')
        self.simulate(dense)
        self.simulate(padded)
        source = dense.output / '0000.pt'
        candidate = padded.output / '0000.pt'
        check_update(source, candidate, False, catalogue_padding=True)
        with self.assertRaisesRegex(ValueError, 'Unexpected catalogue_padding'):
            check_update(source, candidate, False)
        with self.assertRaisesRegex(ValueError, 'Missing catalogue_padding'):
            check_update(source, source, False, catalogue_padding=True)
        changed = self.folder / 'changed.pt'
        for field in ('recipe', 'model', 'optimizer'):
            with self.subTest(field=field):
                state = torch.load(candidate, map_location='cpu', weights_only=True)
                if field == 'recipe':
                    del state['metadata']['resume']['config']['catalogue_padding']
                elif field == 'model':
                    next(t for t in state['model'].values() if t.is_floating_point()).add_(1.)
                else:
                    next(iter(state['optimizer']['state'].values()))['exp_avg_sq'].add_(1)
                torch.save(state, changed)
                with self.assertRaises(ValueError):
                    check_update(source, changed, False, catalogue_padding=True)

    def test_costs_use_accepted_counts_and_distinct_timing_boundaries(self):
        stats = dict(games=8, decisions=2600, replayed=1, disputed=2,
                     iterations_s=20., wall_s=24.)
        totals = phase_totals(stats, [
            dict(rollout_s=3., credit_s=.1, staging_s=.3, save_s=.6, epochs_s=[2., 3.], peak_MiB=110),
            dict(rollout_s=4., credit_s=.2, staging_s=.4, save_s=.4, epochs_s=[5., 1.], peak_MiB=100)])
        self.assertEqual(totals['epochs_s'], [7., 4.])
        self.assertEqual(totals['ppo_s'], 11.)
        self.assertEqual(totals['rollout_s'], 7.)
        self.assertEqual(totals['peak_MiB'], 110)
        self.assertEqual(totals['wall_games_h'], 1200.)
        self.assertEqual(totals['iteration_games_h'], 1440.)
        self.assertEqual(totals['iteration_decisions_s'], 130.)
