"""The trust-region experiment must use logged menus and actor-visible features only."""
import json
from collections import Counter
from pathlib import Path
import random
import sys
import tempfile
import unittest

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _decide
from run_update import TARGETS, FIELDS, WIDTH, features, direction, step, apply_update, examples


def inputs():
    state = torch.zeros(2, 48, dtype=torch.long)
    state[0, :4] = torch.tensor([1, 1, 4, 2])
    state[1, :4] = torch.tensor([0, 0, 4, 2])
    board = torch.zeros(2, 4, 32, dtype=torch.long)
    # Pointers in the options are one-based and need not match a server index.
    board[:, 2, 1] = board[:, 1, 1] = 14
    board[:, 2, [10, 16, 17]] = 1
    board[:, 1, [13, 18]] = 1
    actions = torch.zeros(2, 4, 36, dtype=torch.long)
    actions[:, :, 1] = torch.tensor([3, 4, 3, 0])
    actions[:, :, 3] = torch.tensor([3, 2, 2, 0])
    return state, board, actions


class RunUpdateTests(unittest.TestCase):
    def test_recorded_menu_uses_chosen_index_and_omits_padding(self):
        class Net:
            spec = dict(dimensions=dict(board=32, actions=36))
            device, width = torch.device('cpu'), 8

            def __call__(self, state, board, actions, hidden):
                logits = torch.zeros_like(actions[:, :, 1], dtype=torch.float)
                return logits.masked_fill(actions[:, :, 1] == 0, -torch.inf), torch.zeros(2), None, hidden

        s, b, a = [t[0].numpy().astype('<i2') for t in inputs()]
        requests = []
        for i, n in enumerate([2, 3]):
            row = np.concatenate([np.asarray([4, n, -1, 0], dtype='<i2'), s, b.ravel(), a[:n].ravel(),
                                  np.full(4, -1, dtype='<i2')])
            requests.append(dict(i=i, pilot='net', side='runner', row=row.tobytes()))
        pending = {}
        # Identical .844... draws land on different final legal indices.
        draws = {(i, 'runner'): random.Random(0) for i in range(2)}
        answers = _decide(requests, {'net': Net()}, {}, pending, draws, True, Counter(), False, 1.,
                          record_menu=True)
        self.assertEqual(answers, [1, 2])
        sequences = list(pending.values())
        for t in sequences:
            t[0][0][3] = 1
        rows = list(examples(sequences, Net.spec))
        self.assertEqual([(len(m), i) for _, m, i, _ in rows], [(2, 1), (3, 2)])
        for _, logp, _, gain in rows:
            self.assertAlmostEqual(float(np.exp(logp).sum()), 1., places=6)
            self.assertEqual(gain, 1.)
        sequences[0][0][0][2] = -1
        with self.assertRaises(ValueError):
            list(examples(sequences, Net.spec))
        sequences[0][0][0][2] = 1
        sequences[0][0][-1][1] = -2.
        with self.assertRaises(ValueError):
            list(examples(sequences, Net.spec))

    def test_only_basic_runs_get_their_own_server_history(self):
        state, board, actions = inputs()
        rows = features(state, board, actions)
        self.assertEqual(rows.shape, (2, 4, WIDTH))
        self.assertFalse(rows[1].any())
        self.assertFalse(rows[0, [1, 3]].any())
        self.assertEqual(rows[0, 0].nonzero().flatten().tolist(), [0, 1, 2])
        self.assertEqual(rows[0, 2].nonzero().flatten().tolist(), [3*len(FIELDS)+k for k in (0, 3)])
        state[0, 24] = 1
        self.assertFalse(features(state, board, actions).any())

    def test_direction_uses_the_entire_categorical_distribution_and_actual_kl_bound(self):
        # The non-run alternative has features zero. The score gradient is
        # therefore .8 and the Fisher variance is .16 on the first menu.
        x = np.array([[1.], [0.], [0.], [1.], [0.]])
        p = np.array([.2, .8, .1, .3, .6])
        data = x, np.log(p), np.array([2, 3]), np.array([0, 2]), np.array([1., -1.])
        weights, _, _ = direction(*data, ridge=0.)
        self.assertAlmostEqual(weights[0], (0.8+0.3)/(.16+.21))
        update = step(*data)
        self.assertGreater(update['weights'][0], 0)
        delta = np.clip(x[:, 0]*update['weights'][0], -.8, .8)
        kl = 0.
        for s in [slice(0, 2), slice(2, 5)]:
            new = p[s]*np.exp(delta[s])
            kl += np.sum(p[s]*np.log(p[s]/(new/new.sum()))) / 2
        self.assertAlmostEqual(kl, update['kl'])
        self.assertLessEqual(kl, .02)
        with self.assertRaises(ValueError):
            direction(x, np.log(p*.7), *data[2:])

    def test_update_cannot_change_other_outputs_or_cross_checkpoint_boundaries(self):
        class Net(torch.nn.Module):
            spec, device = {'encoder':'test'}, 'cpu'

            def forward(self, *args):
                return torch.zeros(2, 4), 1, 2, 3

        d = dict(weights=[2.] * WIDTH, cap=.8, kl=.015, training=dict(checkpoint='base', schema='test',
                 fields=FIELDS, targets=TARGETS, config=dict(pool='varied', seed='training')))
        net = Net().eval()
        with tempfile.TemporaryDirectory() as folder:
            file = Path(folder) / 'update.json'
            file.write_text(json.dumps(d), encoding='utf8')
            with self.assertRaises(ValueError):
                apply_update(net, file, 'different', 'dev')
            for seed in ['training', 'confirm-a', '']:
                with self.assertRaises(ValueError):
                    apply_update(net, file, 'base', seed)
            apply_update(net, file, 'base', 'dev')
            logits, *others = net(*inputs())
            torch.testing.assert_close(logits, torch.tensor([[.8, 0, .8, 0], [0., 0, 0, 0]]))
            self.assertEqual(others, [1, 2, 3])

    def test_pairing_requires_intact_deal_indices_and_unchanged_corp_trace(self):
        from contextlib import redirect_stdout
        import io
        from types import SimpleNamespace
        from run_audit import OPPONENTS, jobs, candidate_index
        from run_update import compare

        with tempfile.TemporaryDirectory() as folder:
            args = SimpleNamespace(base=Path(folder)/'base', updated=Path(folder)/'updated')
            for dest in [args.base, args.updated]:
                dest.mkdir()
                plan = dict(opponents=OPPONENTS, games=2, start=4,
                            config=dict(deterministic=True, pool='dev', seed='test'),
                            checkpoints=dict(net='same'))
                if dest == args.updated:
                    plan['checkpoints']['run_update'] = 'test'
                (dest/'plan.json').write_text(json.dumps(plan), encoding='utf8')
                for rival in OPPONENTS:
                    lines = []
                    for i, job in enumerate(jobs(rival, 4, 2)):
                        outcome = dict(corp='c', runner='r', lists=['a', 'b'], schedule=['dev-a', 'dev-b'],
                                       winner='runner', i=candidate_index(rival, i))
                        row = dict(job, outcome=outcome, audit=dict(runs=[]), deal=f"test/{job['index']}", local=i)
                        lines.append(json.dumps(row))
                    (dest/f'{rival}.jsonl').write_text('\n'.join(lines), encoding='utf8')
            with redirect_stdout(io.StringIO()) as out:
                compare(args)
            self.assertEqual(json.loads(out.getvalue())['identical_corp'], 8)
            log = args.updated/'hard.jsonl'
            original = log.read_text(encoding='utf8').splitlines()
            for change in ['index', 'audit']:
                row = json.loads(original[0])
                if change == 'index':
                    row['outcome']['i'] += 1
                else:
                    row['audit']['runs'].append(dict(server='hq'))
                log.write_text('\n'.join([json.dumps(row), *original[1:]]), encoding='utf8')
                with self.assertRaises(ValueError):
                    compare(args)
