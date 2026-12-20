"""Keep the E726 baseline fixed even though play exploration changes trajectory lengths."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import offer_trial as trial


class OfferTrial(unittest.TestCase):
    def test_replication_uses_the_other_two_parents_and_their_dispatch_order(self):
        schedule = trial.training.schedule
        baseline = dict(dispatch=True, two_step=False)
        replica = dict(baseline, play_prior='common')
        self.assertEqual(schedule(replica), schedule(baseline))
        source = schedule(trial.config('common'))
        for field in ('seeds', 'pins', 'fingerprints'):
            self.assertTrue(set(getattr(schedule(replica), field).values()).isdisjoint(
                getattr(source, field).values()))
        for extra in (dict(dispatch=False), dict(two_step=True), dict(dispatch=1),
                      dict(play_prior='offer'), dict(self_clone='positive'), dict(runner_trial=True)):
            with self.assertRaises(ValueError):
                schedule(replica | extra)

    def test_exact_recipe_only(self):
        base = trial.config('control')
        self.assertEqual(base, trial.runner_trial.config('control'))
        for mode in trial.MODES:
            config = trial.config(mode)
            self.assertEqual(trial.training.schedule(config), trial.training.schedule(base))
            for extra in (dict(two_step=True), dict(dispatch=True), dict(two_step=0), dict(after=True),
                          dict(self_clone='uniform'), dict(play_prior='other')):
                with self.assertRaises(ValueError):
                    trial.training.schedule(dict(config, **extra))

    def test_reuse_baseline_allows_different_shuffles_but_not_different_settings(self):
        def read(root, config):
            name = config.get('play_prior', 'control')
            self.assertEqual(root, trial.folder(name))
            opts = dict(workload=str(root), seed=1, **config)
            checks = {a: dict(checkpoints=[name+a, name+a+'-end']) for a in 'ab'}
            return dict(learners=checks), {a: (None, name, opts) for a in 'ab'}

        def mismatch(root, config):
            total, data = read(root, config)
            if config.get('play_prior') == 'common':
                data['a'][2]['seed'] = 2
            return total, data

        with patch.object(trial.training, 'report', side_effect=read) as reports:
            self.assertEqual(set(trial.report()), {'control', *trial.MODES})
            self.assertEqual(reports.call_count, 3)
            self.assertEqual(reports.call_args_list[0].args[0], trial.runner_trial.BASE/'control')
        with patch.object(trial.training, 'report', side_effect=mismatch):
            with self.assertRaisesRegex(ValueError, 'Changed training settings'):
                trial.report()
