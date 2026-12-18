"""Exercise the paired launcher with real CPU PPO and synthetic audited seats."""
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import native_trial as trial
from test_belief_loss import SPEC
import test_uncertainty


class DecisionCriticTrial(unittest.TestCase):
    play = test_uncertainty.TrialTests.play
    common = ['--scratch', 'full.pt', '--past', 'past.pt', '--exe', 'sim', '--seed', 'training',
              '--deals', 'development', '--iterations', '2', '--slots', '2', '--device', 'cpu']
    flags = ['--training-seed', '47', '--current-links', '--decision-critic-order', 'control-first']

    def test_requires_compact_nine_seed_and_only_scratch(self):
        ordinary = trial.arguments(['out', *self.common, '--adapt', 'scratch'])
        self.assertNotIn('decision_critic_order', vars(ordinary))
        for invalid in (self.flags[2:], self.flags[:2] + self.flags[3:],
                        [*self.flags, '--imitation', 'other'], [*self.flags, '--bounded-order', 'bounded-first']):
            with self.subTest(invalid=invalid), redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments(['out', *self.common, *invalid])

    def prepare(self):
        self.seen = []
        root = Path(self.enterContext(TemporaryDirectory()))
        self.enterContext(torch.random.fork_rng(devices=[]))
        torch.manual_seed(42)
        for name in ('full.pt', 'past.pt'):
            net = native.Policy(SPEC, width=16, depth=2, mechanics=True)
            native.save(root/name, net, native.native_optimizer(net, .001), 0, teacher_free=True)
        (root/'sim').write_text('fixture')
        pair = [dict(identity=card, cards={SPEC['cardIds'][2]: 1}) for card in SPEC['cardIds'][:2]]
        schedule = dict(rounds=[dict(seed=f'training/{i}/0', games=2, parallel=2, pairs=[pair]*2)
                                for i in range(2)])
        self.enterContext(patch.object(trial, 'schema', return_value=SPEC))
        self.enterContext(patch.object(native, 'schema', return_value=SPEC))
        self.enterContext(patch.object(trial.subprocess, 'check_output', return_value=json.dumps(schedule).encode()))
        self.enterContext(patch.object(native, 'play', side_effect=self.play))
        audit = self.enterContext(patch('native_audit.StreamAudit'))
        audit.return_value.__enter__.return_value.finish.return_value = [
            dict(deal=i, winner='corp', steps=10, passes=0, digest='a'*64) for i in range(2)]
        self.panels = self.enterContext(patch.object(trial, 'evaluate_candidate'))
        self.enterContext(patch.object(trial, 'contrast', return_value=[]))
        self.enterContext(redirect_stdout(StringIO()))
        return root

    def paired(self, root, order='control-first', corrupt=None):
        args = trial.arguments([str(root/'out'), *self.common, *self.flags[:-1], order])
        for name in ('scratch', 'past', 'exe'):
            setattr(args, name, root/getattr(args, name))
        self.assertEqual(trial.trial_lanes(args), ('scratch',))

        def run(argv, stdout, **kw):
            worker = native.arguments(argv[4:])
            buf = StringIO()
            with redirect_stdout(buf):
                native.run(worker)
            log = [json.loads(line) for line in buf.getvalue().splitlines()]
            if corrupt and worker.output.name == 'focused':
                corrupt(worker.output, [r for r in log if 'iteration' in r])
            for row in log:
                stdout.write((json.dumps(row)+'\n').encode())

        with patch.object(trial.subprocess, 'run', side_effect=run):
            trial.run(args)
        return json.loads((args.directory/'study.json').read_bytes())

    def test_identical_starts_and_checkpoint_digests_in_both_orders(self):
        root = self.prepare()
        first = self.paired(root)
        (root/'out').rename(root/'first')
        reverse = self.paired(root, 'focused-first')
        expected = {'control': {}, 'focused': {'decision_critic': True}}
        self.assertEqual(first['treatments'], expected)
        self.assertEqual(list(first['treatments']), list(expected))
        self.assertEqual(list(reverse['treatments']), ['focused', 'control'])
        self.assertEqual(first['checkpoints'], reverse['checkpoints'])
        self.assertNotEqual(first['checkpoints']['control'], first['checkpoints']['focused'])
        self.assertEqual([(c.args[1], c.args[3]) for c in self.panels.call_args_list[4:]],
                         [('full', 'full'), ('direct', 'v9-pass'), ('focused-after', 'v9-pass'),
                          ('control-after', 'v9-pass')])
        self.assertEqual(len(first['comparisons']), 6)
        self.assertEqual(first['comparisons'][-1], dict(before='control', treatment='focused', rows=[]))
        self.assertEqual(first['comparisons'][-1], reverse['comparisons'][-1])
        self.assertEqual(len(first['performance']['focused']['epoch2']), 2)

    def test_rejects_changed_raw_credit_missing_metadata_or_bad_normalizer(self):
        root = self.prepare()

        def missing(folder, _):
            path = folder/'0001.pt'
            state = torch.load(path, weights_only=True)
            del state['metadata']['decision_critic']
            torch.save(state, path)

        def credit(_, rows):
            rows[0]['baseline_behavior_sha256'] = '0'*64

        def weights(_, rows):
            rows[1]['decision_critic']['runner']['scale'] = 1.

        for change, reason in ((missing, 'treatment'), (credit, 'PPO input'), (weights, 'normalization')):
            sub = root/change.__name__
            sub.mkdir()
            for name in ('full.pt', 'past.pt', 'sim'):
                (sub/name).write_bytes((root/name).read_bytes())
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                self.paired(sub, corrupt=change)


if __name__ == '__main__':
    unittest.main()
