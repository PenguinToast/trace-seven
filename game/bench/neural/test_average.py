"""CPU fixtures for verified, lane-local checkpoint averaging."""
import json
from pathlib import Path
import tempfile
import unittest

import torch

from average import accumulate, assignments, average, window
from model import Policy, load
from panel import digest
from scale import schedule, stats


class AverageTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.output = self.root / 'mean.pt'
        self.spec = dict(version=2, dimensions=dict(state=48, board=32, actions=36), cardIds=['sure_gamble'])
        self.net = Policy(self.spec, width=8, depth=1, mechanics=True)
        self.fixed = dict(config=self.net.config, games=2, training='fixture', progress=0., fade=8,
                          source='1' * 64, rival='2' * 64, imitation='3' * 64)
        self.experiment = dict(fixed=self.fixed, steps=list(schedule(8, 2)))
        (self.root / 'experiment.json').write_text(json.dumps(self.experiment), encoding='utf8')

    def write(self, end, value, *, pure=True, prior=None, schedule_digest=None):
        step = next(s for s in self.experiment['steps'] if s['end'] == end and s['lane'] == 'scratch')
        start = step['start']
        file = self.root / f'scratch-{end:06d}.pt'
        log = file.with_suffix('.100.log')
        history = dict(teacher_free=pure, games=start, belief_mode='shared',
                       progress_schedule=dict(initial=0., fade=8, start=0))
        prior = start * 3 if prior is None else prior
        records = [
            dict(prior_choices=prior), history,
            dict(scheduled=2, completed=2, practice=0, actor_gae=.8, value_lambda=.95,
                 ordinary_finishes={'corp/points': 2}, learner={'runner': 5, 'corp': 5},
                 ordinary_by_pilot={}, advantage_rms={'corp': .1, 'runner': .2},
                 schedule=schedule_digest or assignments(self.fixed, step)[0]),
            dict(ppo=dict(choices=6, behavior_kl=.01)), dict(seconds=1., peak_MiB=10)]
        lines = list(map(json.dumps, records))
        log.write_text('\n'.join(lines), encoding='utf8')
        weights = {k: torch.full_like(x, value) for k, x in self.net.state_dict().items()}
        torch.save(dict(schema=self.spec, config=self.net.config, catalog_hash=self.net.catalog_hash,
                        model=weights, metadata=dict(history, games=end), step=prior + 6,
                        optimizer={'param_groups': [1]}), file)
        metrics = dict(**step, **stats(lines, .8), log=log.name, sha256=digest(file))
        file.with_suffix('.json').write_text(json.dumps(metrics), encoding='utf8')
        return file

    def build(self):
        return average(self.root, self.output, 'scratch', 8, 2, spec=self.spec)

    def test_trailing_window_loads_for_inference_with_full_provenance(self):
        files = [self.write(6, 1.), self.write(8, 4.)]
        result = self.build()
        self.assertEqual(result['sha256'], digest(self.output))
        net, saved = load(self.output, self.spec, 'cpu')
        self.assertTrue(all(torch.all(t == 2.5) for t in net.parameters()))
        self.assertNotIn('optimizer', saved)
        self.assertIs(saved['metadata']['inference_only'], True)
        self.assertIs(saved['metadata']['teacher_free'], True)
        self.assertEqual(saved['step'], 24)
        source = saved['metadata']['average']
        self.assertEqual(source['experiment'], self.experiment)
        self.assertEqual(source['experiment_sha256'], digest(self.root / 'experiment.json'))
        self.assertEqual([i['sha256'] for i in source['inputs']], list(map(digest, files)))
        self.assertEqual([i['step'] for i in source['inputs']], [18, 24])
        self.assertEqual([i['games'] for i in source['inputs']], [6, 8])
        with self.assertRaises(FileExistsError):
            self.build()

    def test_rejects_mixed_lane_history_and_rewritten_assignments(self):
        self.write(6, 1.)
        for bad in [dict(pure=False), dict(prior=2), dict(schedule_digest='f' * 64)]:
            with self.subTest(bad=bad):
                self.write(8, 4., **bad)
                with self.assertRaises(ValueError):
                    self.build()
                self.assertFalse(self.output.exists())

    def test_rejects_corrupt_checkpoint_and_metrics(self):
        self.write(6, 1.)
        file = self.write(8, 4.)
        file.write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'digest'):
            self.build()
        sidecar = self.write(8, 4.).with_suffix('.json')
        record = json.loads(sidecar.read_bytes())
        sidecar.write_text(json.dumps(dict(record, scheduled=1)), encoding='utf8')
        with self.assertRaisesRegex(ValueError, 'metrics'):
            self.build()
        self.assertFalse(self.output.exists())

    def test_window_requires_all_consecutive_same_lane_blocks(self):
        with self.assertRaises(ValueError):
            window(self.experiment, 'scratch', 7, 2)
        self.experiment['steps'] = [s for s in self.experiment['steps']
                                    if s['lane'] != 'scratch' or s['end'] != 6]
        with self.assertRaises(ValueError):
            window(self.experiment, 'scratch', 8, 2)

    def test_rejects_rehashed_weights_with_different_encoder_or_prints(self):
        self.write(6, 1.)
        for key, changed in [('schema', dict(self.spec, encoder='other')), ('catalog_hash', 'c' * 64)]:
            with self.subTest(key=key):
                file = self.write(8, 4.)
                ck = torch.load(file, weights_only=True, map_location='cpu')
                torch.save(dict(ck, **{key: changed}), file)
                sidecar = file.with_suffix('.json')
                metrics = json.loads(sidecar.read_bytes())
                sidecar.write_text(json.dumps(dict(metrics, sha256=digest(file))), encoding='utf8')
                with self.assertRaisesRegex(ValueError, 'schema'):
                    self.build()

    def test_preserves_buffers_and_rejects_layout_or_buffer_drift(self):
        layout = dict(weight=torch.tensor([2.]), table=torch.tensor([.5]), ids=torch.tensor([8]))
        sums = {}
        for _ in range(2):
            accumulate(sums, layout, layout, {'weight'})
        self.assertEqual(sums['weight'].item(), 4.)
        self.assertEqual(sums['table'].item(), .5)
        self.assertEqual(sums['ids'].dtype, torch.int64)
        for change in [dict(table=torch.tensor([1.])), dict(ids=torch.tensor([7])),
                       dict(weight=torch.tensor([float('nan')])), dict(weight=torch.ones(2)),
                       dict(weight=torch.ones(1).double()), dict(other=torch.tensor([1.]))]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                accumulate(sums, dict(layout, **change), layout, {'weight'})


if __name__ == '__main__':
    unittest.main()
