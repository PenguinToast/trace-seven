"""E772 comparison gates with synthetic logs and no game or learner processes."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange_panels
import runner_panels
import terminal_trial as trial


class TerminalOpening(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        self.enterContext(patch.multiple(trial, ROOT=root/'mix', CONTROL=root/'control'))
        self.mix = trial.ROOT/'graph/a-graph'
        self.control = trial.CONTROL/'graph/a-graph'
        for folder in (self.mix, self.control):
            folder.mkdir(parents=True)
            (folder/'0000.json').write_text('{}')
            (folder/'0000.choices.json').write_text('[[1,2]]')
            (folder/'0000.audit.json').write_text(json.dumps(dict(checked=[1], replayed=[], disputed=[])))
        rollout, behavior = trial.OPENINGS['a']
        old = dict(iteration=0, teacher_free=True, rollout_sha256=rollout,
                   behavior_sha256=behavior, games=432, decisions=4)
        self.control.with_suffix('.log').write_text(json.dumps(old))
        side = dict(rows=432, voluntary=2, active_games=1, changed=1, flips=0,
                    base_squared=1., mixed_squared=.81, terminal_squared=0., delta_squared=.01)
        self.row = dict(old, behavior_sha256='1'*64, baseline_behavior_sha256=behavior,
                        terminal_mix=dict(games=432, mass=.1, corp=side, runner=side.copy()))

    def verify(self, **changes):
        self.mix.with_suffix('.log').write_text(json.dumps(dict(self.row, **changes)))
        trial.compare_opening(self.mix)

    def test_changed_advantages_only_with_matching_rollout_and_ordinary_inputs(self):
        self.verify()
        for change in (dict(rollout_sha256='3'*64), dict(baseline_behavior_sha256='4'*64),
                       dict(behavior_sha256=self.row['baseline_behavior_sha256'])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.verify(**change)
        (self.mix/'0000.choices.json').write_text('[[2,1]]')
        with self.assertRaisesRegex(ValueError, 'decisions'):
            self.verify()

    def test_both_seats_must_receive_the_treatment(self):
        self.row['terminal_mix']['runner'].update(changed=0, mixed_squared=1., terminal_squared=1.,
                                                delta_squared=0.)
        with self.assertRaisesRegex(ValueError, 'one seat'):
            self.verify()


class TerminalPanels(unittest.TestCase):
    def setUp(self):
        grid = runner_panels.Parents(trial.runner_trial.plan())
        fields = {arm: dict(checkpoint=grid.fingerprint(arm)) for arm in 'ab'}
        runs, checkpoints, panels = {}, {}, {}
        for name, root in (('control', trial.CONTROL), ('mix', trial.ROOT)):
            learners = {}
            for arm in 'ab':
                digest = name+'-'+arm
                learners[arm] = dict(checkpoints=[digest]*grid.schedule.rounds)
                checkpoints[root/'graph'/(arm+'-graph')/'0023.pt'] = digest
                panels[root/'graph/panels'/(arm+'-graph')] = (
                    'checkpoint', dict(fields[arm], checkpoint=digest), fields[arm], [digest], [arm])
            runs[name] = dict(games_h=100, learners=learners)
        self.enterContext(patch.object(trial, 'report', return_value=runs))
        self.enterContext(patch.object(runner_panels, 'preflight'))
        self.enterContext(patch.object(runner_panels, 'seconds', return_value=1))
        self.enterContext(patch.object(runner_panels, 'parent_field', return_value=dict(fields=fields, panel_s={})))
        self.enterContext(patch.object(exchange_panels, 'settings', side_effect=lambda arm, **kw: fields[arm]))
        self.play = self.enterContext(patch.object(exchange_panels, 'evaluate'))
        self.enterContext(patch.multiple(exchange_panels.training, digest=checkpoints.__getitem__,
                         matched_panels=lambda folder, _: panels[folder], summary=lambda old, new: (old, new)))
        self.baseline = panels[trial.CONTROL/'graph/panels/b-graph']

    def test_reuse_old_controls_and_read_only_contrasts(self):
        result = trial.panels(play=False)
        self.play.assert_not_called()
        self.assertEqual(result['control_to_mix']['combined'], (['control-a', 'control-b'], ['mix-a', 'mix-b']))
        self.assertEqual(result['parent_to_mix']['combined'], (['a', 'b'], ['mix-a', 'mix-b']))
        self.assertEqual(trial.panels(play=True), result)
        self.play.assert_called_once()
        self.assertEqual(self.play.call_args.args[0].directory, trial.ROOT/'graph')

    def test_old_control_mismatch_aborts_before_play(self):
        self.baseline[1]['checkpoint'] = 'wrong'
        with self.assertRaisesRegex(ValueError, 'Unmatched'):
            trial.panels(play=True)
        self.play.assert_not_called()


if __name__ == '__main__':
    unittest.main()
