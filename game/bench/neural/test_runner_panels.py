"""Keep E726 paired within each lineage and separate from the old E657 field."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import runner_panels as trial
from scorecard import Deal


class RunnerPanelsTest(unittest.TestCase):
    def test_descendants_share_only_their_parent_grid(self):
        grid = trial.Parents(trial.plan())
        controls = set()
        for arm in 'ab':
            for source in (grid, trial.Endpoint(trial.BASE/'runner'/'graph', 23, {})):
                cmd = trial.panels.command(source, arm, grid=grid)
                self.assertEqual(cmd[cmd.index('--deals')+1], f'runner-e726-{arm}-dev')
                cache = Path(cmd[cmd.index('--control-cache')+1])
                self.assertEqual(cache, (trial.BASE/(arm+'-controls')).resolve())
                controls.add(cache)
            self.assertIn(f'stretch-e657-{arm}-dev', trial.panels.command(grid, arm))
        self.assertEqual(len(controls), 2)

    def test_parent_rejects_foreign_checkpoint_deals_or_controls(self):
        grid = trial.Parents(trial.plan())
        pins = {name: str(i)*64 for i, name in enumerate(trial.FINAL)}
        spec = dict(checkpoint=grid.fingerprint('a'), reference=trial.REFERENCE, version=2, search=0,
                    pool='dev', deals=grid.deals('a'), seed=17, sample=True, manual=True, selective=False,
                    refinement=None, max_steps=6000, routes=False, runtime='bun', groups=1, binary=True,
                    temperature=.6, deterministic=True, workers=6, parallel=144, split_controls=True,
                    headless=True, profiles={'net': 'manual-compact-9-pass'}, past=trial.PAST_SHA,
                    start=0, games=144, controls=pins)
        grid.validate('a', spec)
        for change in (dict(checkpoint=grid.fingerprint('b')), dict(deals='stretch-e657-a-dev'),
                       dict(pool='confirm'), dict(past=grid.fingerprint('a')), dict(split_controls=False),
                       dict(controls=dict(pins, past=pins['hard']))):
            with self.subTest(change=change), self.assertRaises(ValueError):
                grid.validate('a', dict(spec, **change))

    def test_direct_contrast_pairs_gains_and_losses_within_grids(self):
        def rows(winner):
            outcomes = {pair: 'corp' for rival in trial.FINAL for pilot in ('net', 'hard')
                        for pair in ((pilot, rival), (rival, pilot))}
            outcomes['hard', 'net'] = winner
            return [Deal(('c', 'r'), ('a', 'b'), (f'dev-corp-{i}-a', f'dev-runner-{j}-a'), outcomes)
                    for i in range(1, 13) for j in range(1, 13)]

        data = dict(control=dict(a=rows('runner'), b=rows('corp')),
                    runner=dict(a=rows('corp'), b=rows('runner')))
        result = trial.compare(data, 'control', 'runner')
        combined = result['combined']['rows']['runner']
        self.assertEqual((combined['hard']['gained'], combined['hard']['lost']), (144, 144))
        self.assertEqual(combined['transfer']['games'], 864)
        self.assertEqual(result['a']['rows']['runner']['hard']['delta'], -1)
        self.assertEqual(result['b']['rows']['runner']['hard']['delta'], 1)


if __name__ == '__main__':
    unittest.main()
