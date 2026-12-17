"""CPU checks for hidden assignment training, deployment and evaluation."""
from contextlib import redirect_stdout
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from generative import (PRINTS, Generative, batch, check_split, evaluate, fit, group,
                        load_data, loss)


def print_id(kind):
    return next(i for i, c in enumerate(PRINTS, 1) if c['type'] == kind)


ice, agenda, asset, op, event = map(print_id, ('ice', 'agenda', 'asset', 'operation', 'event'))


def example(age=0):
    def row(*values):
        return [*values, *([0] * (32-len(values)))]
    board = [row(i, 1, 0, 0, 3) for i in (agenda, op, asset, ice)]
    board += [row(event, 2, 0, 0, 3), row(0, 14, 4, 0, 1, 1), row(0, 15, 4, 1),
              row(0, 16, 4, 1), row(op, 29, 0, 1, 3, -1)]
    hand = [3] + [0]*14 + [2]
    slots = [[1, 7, 6, 4, 1, 0, 0, 0, 1, 1, 0, 1, 0, 0, 0, 0],
             [2, 8, 6, 4, 1, age, 0, 0, 1, 1, 0, 1, 0, 0, 0, 0],
             hand, hand, [4] + [0]*14 + [15], [5] + [0]*14 + [22]]
    a = [ice, agenda, op, asset, op, event]
    b = [ice, asset, op, agenda, op, event]
    return dict(game=age, decision='run', state=[1, 1, 4] + [0]*45, board=board,
                slots=slots, truth=b if age else a, alternatives=[a, b])


def data_file(root, seed):
    path = root / f'{seed}.jsonl'
    rows = [dict(example(i % 2), game=f'{seed}/{i}') for i in range(4)]
    path.write_text(''.join(json.dumps(r) + '\n' for r in rows), encoding='utf8')
    info = dict(checkpoint='a'*64, teacher_free=True, seed=seed, games=4, version=1,
                observations=4, proposals=2, digest=hashlib.sha256(path.read_bytes()).hexdigest())
    Path(str(path) + '.manifest.json').write_text(json.dumps(info), encoding='utf8')
    return path, info


class TestGenerative(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.threads = torch.get_num_threads()
        torch.set_num_threads(1)

    @classmethod
    def tearDownClass(cls):
        torch.set_num_threads(cls.threads)

    def setUp(self):
        torch.manual_seed(3)

    def test_learns_age_conditioning_with_duplicates_and_ragged_batches(self):
        net = Generative(16)
        rows = [group(example(i)) for i in (0, 2)]
        inputs = batch(rows, 'cpu')
        optimizer = torch.optim.AdamW(net.parameters(), lr=.005)
        for _ in range(60):
            optimizer.zero_grad(set_to_none=True)
            objective = loss(net, inputs)
            objective.backward()
            optimizer.step()
        scores, _ = net(*inputs)
        self.assertTrue(torch.equal(scores[:, 0], scores[[0, 1], [1, 2]]))
        self.assertTrue((scores[:, 0] > scores[[0, 1], [2, 1]] + 1).all())
        self.assertGreater(net.mix.weight.grad.norm().item(), 0)
        more = example()
        more['slots'] = more['slots'][:2]
        more['truth'] = more['truth'][:2]
        more['alternatives'] = [more['alternatives'][1][:2]]
        more['board'].pop()
        short = group(more)
        mixed = batch([short, *rows], 'cpu')
        actual = net(*mixed)[0]
        self.assertTrue(torch.isneginf(actual[0, 2]))
        torch.testing.assert_close(actual[:1, :2], net(*batch([short], 'cpu'))[0])
        self.assertTrue(torch.isfinite(loss(net, mixed)))

    def test_heldout_provenance_and_typescript_inference(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            train, training = data_file(root, 'train')
            valid, validation = data_file(root, 'test')
            output = root / 'model.json'
            args = SimpleNamespace(data=train, validation=valid, output=output, seed=1,
                                   width=16, epochs=3, lr=.01, batch=2, device='cpu', breakdown=False)
            with redirect_stdout(io.StringIO()):
                fit(args)
            model = json.loads(output.read_text(encoding='utf8'))
            self.assertEqual(model['training'], training)
            self.assertEqual(model['validation'], validation)
            net = Generative.restore(model)
            sample = example()
            a, b = sample['alternatives']
            swapped = [*a[:2], a[3], a[2], *a[4:]]
            sample['alternatives'] = [b, swapped]
            expected = net(*batch([group(sample)], 'cpu'))[0].tolist()[0]
            description = {k: sample[k] for k in ('state', 'board', 'slots')}
            script = """
                import {readFileSync} from 'node:fs'
                import {loadModel, score} from './generative.ts'
                const [d, worlds] = JSON.parse(readFileSync(0, 'utf8'))
                const m = loadModel(process.argv[1])
                console.log(JSON.stringify(score(m, d, worlds)))
            """
            result = subprocess.check_output(
                ['node', '--experimental-strip-types', '--input-type=module', '-e', script, str(output)],
                input=json.dumps([description, [a, b, swapped]]), cwd=HERE, text=True)
            actual = json.loads(result)
            np.testing.assert_allclose(actual, expected, rtol=1e-5, atol=1e-5)
            self.assertEqual(actual[0], actual[2])
            self.assertNotEqual(actual[0], actual[1])
            for key in ('seed', 'digest'):
                with self.assertRaises(ValueError):
                    check_split(training, {**validation, key: training[key]})
            manifest = Path(str(valid) + '.manifest.json')
            manifest.write_text(json.dumps(dict(validation, proposals=3)), encoding='utf8')
            with self.assertRaisesRegex(ValueError, 'proposal count'):
                load_data(valid)
            train.write_bytes(train.read_bytes().replace(b'run', b'draw'))
            with self.assertRaisesRegex(ValueError, 'digest'):
                load_data(train)

    def test_metrics_exclude_truth_and_share_tie_credit(self):
        net = Generative(8)
        x = example()
        # Truth has an agenda in the remote. Neither proposal does.
        x['alternatives'] = [x['alternatives'][1]]*2
        with torch.no_grad():
            for p in net.parameters():
                p.zero_()
        result = evaluate(net, [group(x)], 1, 'cpu', breakdown=True)
        self.assertAlmostEqual(result['joint']['all']['top1'], 1/3)
        self.assertAlmostEqual(result['joint']['all']['gain_nats'], 0.)
        self.assertEqual(result['zones']['new_remote']['agenda_brier'], 1.)
        self.assertEqual(result['zones']['hq']['agenda_brier'], 1.)
        self.assertEqual(result['zones']['hq']['n'], 1)
        self.assertEqual(result['zones']['rd']['brier'], 0.)
        self.assertEqual(result['zones']['new_ice'], result['zones']['ice'])
        self.assertEqual(result['zones']['new_remote']['target_coverage'], 0.)
        self.assertEqual(result['breakdown']['decision/run']['new_ice']['n'], 1)
        self.assertEqual(result['breakdown']['history/no_remembered_cards']['hq']['n'], 1)
        x['slots'][0][5] = 1
        x['board'][-1][4] = 2
        result = evaluate(net, [group(x)], 1, 'cpu', breakdown=True)
        self.assertEqual(result['zones']['older_ice'], result['zones']['ice'])
        self.assertEqual(result['breakdown']['recent/install']['older_ice']['n'], 1)


if __name__ == '__main__':
    unittest.main()
