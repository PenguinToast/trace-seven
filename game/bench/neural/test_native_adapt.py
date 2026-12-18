"""Synthetic development panels and registration lists. No simulations or optimizer steps."""
from contextlib import redirect_stderr
from copy import deepcopy
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_trial as trial
from profile_trial import checked
from scorecard import FINAL
from test_scorecard import fixtures


def panel(arm, checkpoint, loss=False):
    profile = {} if arm == 'full' else {'profiles': {'net': trial.ARMS[arm]}}
    rows = [dict(r, manual=True, temperature=.6, deterministic=True, checkpoint=checkpoint, **profile)
            for r in fixtures(6, FINAL, cached=True, transfer_loss=loss)]
    return checked(rows, 6, arm, checkpoint)


class AdaptTest(unittest.TestCase):
    def setUp(self):
        self.common = ['out', '--past', 'past', '--exe', 'exe', '--seed', 's', '--deals', 'example',
                       '--iterations', '1', '--slots', '2', '--device', 'cpu', '--run-history']
        self.pairs = [[dict(identity='c', cards={}), dict(identity='r', cards={str(i): 1})] for i in range(3)]
        self.raw = json.dumps(dict(rounds=[dict(seed='s/0/0', games=3, parallel=2, pairs=self.pairs)])).encode()
        self.cards = ['c', 'r', '0', '1', '2']

    def test_parent_requirement_follows_only_the_requested_lane(self):
        for mode, lane in (('--adapt', 'scratch'), ('--study', 'imitation')):
            args = trial.arguments(self.common + [mode, lane, '--' + lane, 'source'])
            self.assertEqual(trial.trial_lanes(args), (lane,))
        both = ['--scratch', 's.pt', '--imitation', 'i.pt']
        self.assertEqual(trial.trial_lanes(trial.arguments(self.common + both)), ('scratch', 'imitation'))
        for bad in (both[:2], ['--adapt', 'scratch', *both[2:]],
                    ['--adapt', 'scratch', '--study', 'imitation', *both],
                    ['--adapt', 'scratch', '--compare-dense', '1', '--packed-rollout', *both]):
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments(self.common + bad)

    def test_reuse_control_prefix_is_a_whole_number_of_updates(self):
        single = self.common + ['--reuse', 'scratch', '--scratch', 'source']
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            trial.arguments(single)
        valid = single + ['--iterations', '12']
        self.assertEqual(trial.trial_lanes(trial.arguments(valid)), ('scratch',))
        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            trial.arguments(valid + ['--study', 'scratch'])

    def test_complete_registration_before_smoke_and_disjoint_deals(self):
        args = trial.arguments(self.common + ['--adapt', 'scratch', '--scratch', 'source'])
        raw, rounds = trial.registration_rounds(self.raw, args, self.cards)
        self.assertEqual(raw, self.raw)
        self.assertEqual(rounds[0]['pairs'], self.pairs)
        args.smoke = True
        raw, rounds = trial.registration_rounds(self.raw, args, self.cards)
        self.assertEqual(rounds, json.loads(raw)['rounds'])
        self.assertEqual(rounds[0]['pairs'], self.pairs[::2])
        with self.assertRaisesRegex(ValueError, 'full-pool'):
            trial.registration_rounds(self.raw, args, self.cards + ['missing'])
        args.deals = 's/0/0'
        with self.assertRaisesRegex(ValueError, 'overlap'):
            trial.registration_rounds(self.raw, args, self.cards)

    def test_changed_transfer_aborts_before_evaluation_and_unused_parent_is_ignored(self):
        args = trial.arguments(self.common + ['--adapt', 'scratch', '--scratch', 's.pt',
                                              '--imitation', 'missing.pt'])
        with TemporaryDirectory() as tmp:
            args.directory = Path(tmp) / 'trial'
            for key in ('scratch', 'past', 'exe'):
                file = Path(tmp) / key
                file.write_bytes(key.encode())
                setattr(args, key, file)
            direct = args.directory / 'scratch.pt'
            with (patch.object(trial, 'schema', return_value={'cardIds': self.cards}),
                  patch.object(trial, 'load'), patch.object(trial.subprocess, 'check_output', return_value=self.raw),
                  patch.object(trial, 'transfer', side_effect=lambda *_: direct.write_bytes(b'direct')),
                  patch.object(trial.subprocess, 'run', side_effect=lambda *a, **kw: direct.write_bytes(b'changed')),
                  patch.object(trial, 'evaluate_candidate') as evaluate):
                with self.assertRaisesRegex(ValueError, 'frozen input'):
                    trial.run(args)
                evaluate.assert_not_called()
                args.past = args.scratch
                with self.assertRaisesRegex(ValueError, 'distinct frozen Past'):
                    trial.run(args)
            plan = json.loads((args.directory / 'experiment.json').read_bytes())
            self.assertEqual(set(plan['frozen']), {'scratch', 'past', 'exe'})
            self.assertEqual(set(plan['transferred']), {'scratch'})
            self.assertNotIn('imitation', plan['arguments'])

    def test_three_paired_contrasts_and_no_pass_for_recovering_the_conversion_loss(self):
        hashes = dict(full='2'*64, direct='4'*64, adapted='5'*64)
        panels = dict(full=panel('full', hashes['full']), direct=panel('v6-pass', hashes['direct'], True),
                      adapted=panel('v6-pass', hashes['adapted']))

        def report(panels):
            return trial.adaptation('scratch', 'v6-pass', panels, hashes, 'example', '3'*64)

        result = report(panels)
        self.assertEqual(result['screen']['status'], 'inconclusive')
        for change, delta in zip(result['comparisons'], (-2/3, 2/3, 0), strict=True):
            self.assertEqual(len(change['rows']), 10)
            for row in change['rows']:
                self.assertAlmostEqual(row['delta'], 0 if row['opponent'] == 'hard' else delta)
        changed = deepcopy(panels)
        changed['full'][1][0].winners['hard', 'hard'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'Mismatched'):
            report(changed)
        for field, value in (('pool', 'confirm'), ('deals', 'other'), ('past', '9'*64), ('sample', False)):
            changed = deepcopy(panels)
            for settings, _ in changed.values():
                settings[field] = value
            with self.assertRaisesRegex(ValueError, 'development protocol'):
                report(changed)

    def test_screen_is_strict_on_both_transfer_bounds_only(self):
        rows = [dict(seat=seat, opponent='transfer', paired95=[-.049, .1]) for seat in trial.SIDES]
        rows.append(dict(seat='runner', opponent='hard', paired95=[-.99, -.8]))
        self.assertEqual(trial.noninferiority(rows)['status'], 'pass')
        for seat in range(2):
            for ci, expected in (([-.05, 0], 'not_met'), ([-.2, 0], 'not_met'),
                                 ([.1, .1], 'inconclusive'), (None, 'inconclusive')):
                changed = deepcopy(rows)
                changed[seat]['paired95'] = ci
                self.assertEqual(trial.noninferiority(changed)['status'], expected)


if __name__ == '__main__':
    unittest.main()
