"""Guard E766's archived comparison and training-only intervention."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common_panels as trial


class CommonPanelsTest(unittest.TestCase):
    def test_preflight_needs_no_candidate_and_keeps_offsets_out_of_evaluation(self):
        parent = trial.Start()
        control = trial.panels.Endpoint(trial.CONTROL/'graph', 0,
                                        {a: dict(checkpoints=[a*64]) for a in 'ab'})
        with (patch.object(trial, 'archived', return_value=({}, {}, parent, control, {}, {})) as archive,
              patch.object(trial, 'candidate') as trained, patch.object(trial.panels, 'evaluate') as play):
            result = trial.main(check=True)
            archive.assert_called_once_with(preflight=True)
            trained.assert_not_called()
            play.assert_not_called()
        for arm, command in zip('ab', result['commands'], strict=True):
            reference = trial.panels.command(control, arm)
            self.assertEqual(command[command.index('--past'):], reference[reference.index('--past'):])
            self.assertEqual(command[command.index('--deals')+1], f'stretch-e657-{arm}-dev')
            self.assertNotIn('--play-prior', command)
            self.assertEqual(Path(command[command.index('--checkpoint')+1]),
                             (trial.BASE/'graph'/(arm+'-graph')/'0023.pt').resolve())

    def test_training_recipe_and_checkpoint_must_match_on_both_grids(self):
        control = trial.panels.Endpoint(trial.CONTROL/'graph', 23, {})
        run = dict(learners={a: dict(checkpoints=[a*64]*24) for a in 'ab'})
        common = dict(seed=17, shared_encoder=True, workload='new', play_prior='common')

        def read(path):
            if path.name == 'trained.json':
                return run
            if trial.CONTROL in path.parents:
                return dict(seed=17, shared_encoder=True, workload='archived')
            return common if path.parent.name == 'a-graph' else second

        def digest(path):
            return path.parent.name[0]*64

        with (patch.object(trial.training, 'report', return_value=(run, {})),
              patch.object(trial.growth, 'read', side_effect=read),
              patch.object(trial.panels.training, 'digest', side_effect=digest) as check):
            second = common
            trial.candidate(control)
            for mismatch in (dict(seed=19), dict(play_prior='offer'), dict(shared_encoder=False)):
                second = dict(common, **mismatch)
                with self.subTest(change=mismatch), self.assertRaisesRegex(ValueError, 'recipe'):
                    trial.candidate(control)
            second = common
            check.side_effect = lambda path: 'a'*64
            with self.assertRaisesRegex(ValueError, 'endpoint'):
                trial.candidate(control)


if __name__ == '__main__':
    unittest.main()
