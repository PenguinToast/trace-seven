"""Paired credit on two matched, interleaved CPU rollouts and real PPO updates."""
from contextlib import redirect_stderr, redirect_stdout
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import Trajectory
import native
import native_audit
import native_trial as trial
import test_decision_critic_trial as fixture


class PairedTrial(unittest.TestCase):
    common = fixture.DecisionCriticTrial.common
    flags = ['--current-links', '--training-seed', '29', '--paired-actor-order', 'control-first']

    def test_requires_exclusive_scratch_profile_and_post_audit_credit(self):
        old = trial.arguments(['out', *self.common, '--adapt', 'scratch'])
        self.assertNotIn('paired_actor_order', vars(old))
        for invalid in (self.flags[1:], self.flags[:1]+self.flags[3:], [*self.flags, '--imitation', 'other'],
                        [*self.flags, '--overlap-credit'], [*self.flags, '--decision-critic-order', 'control-first'],
                        [*self.flags, '--bounded-order', 'bounded-first'], [*self.flags, '--compare-packed', '1']):
            with self.subTest(invalid=invalid), redirect_stderr(StringIO()), self.assertRaises(SystemExit):
                trial.arguments(['out', *self.common, *invalid])

    def play(self, *args, simulator, **kwargs):
        self.assertIs(kwargs['record_order'], True)
        results, paths = fixture.DecisionCriticTrial.play(self, *args, simulator=simulator, **kwargs)
        ordered = []
        for game in range(len(results)):
            digest = sha256()
            trace = []
            pair = [Trajectory(game), Trajectory(game)]
            for tape in pair:
                tape.prior_counts = []
            for turn in zip(*paths[2*game:2*game+2], strict=True):
                for side, step in enumerate(turn):
                    pair[side].prior_counts.append(len(pair[1-side]))
                    pair[side].append(step)
                    row = step[0].copy()
                    trace.append(int(row[2]))
                    row[2:4] = -1, 0
                    digest.update(row.nbytes.to_bytes(4, 'little'))
                    digest.update(row)
                    digest.update(trace[-1].to_bytes(4, 'little'))
            simulator.trace[game], simulator.digests[game] = trace, digest.hexdigest()
            ordered.extend(pair)
        return results, ordered

    def prepare(self):
        root = fixture.DecisionCriticTrial.prepare(self)
        audit = native_audit.StreamAudit.return_value.__enter__.return_value
        evidence = audit.finish.return_value
        audit.finish.side_effect = lambda results, choices, digests, **kw: [
            dict(r, digest=d) for r, d in zip(evidence, digests, strict=True)]
        return root

    def paired(self, root, output, order='control-first', corrupt=None):
        args = trial.arguments([str(root/output), *self.common, *self.flags[:-1], order])
        for name in ('scratch', 'past', 'exe'):
            setattr(args, name, root/getattr(args, name))
        self.assertEqual(trial.trial_lanes(args), ('scratch',))

        def execute(argv, stdout, **kw):
            worker = native.arguments(argv[4:])
            self.assertEqual(worker.paired_actor, worker.output.name)
            self.assertEqual(worker.epochs, 2)
            self.assertTrue(worker.stream_audit and worker.repair_mismatches)
            buf = StringIO()
            with redirect_stdout(buf):
                native.run(worker)
            logs = [json.loads(line) for line in buf.getvalue().splitlines()]
            if corrupt:
                corrupt(worker.output, [r for r in logs if 'iteration' in r])
            for row in logs:
                stdout.write((json.dumps(row)+'\n').encode())

        with patch.object(trial.subprocess, 'run', side_effect=execute):
            trial.run(args)
        return json.loads((args.directory/'study.json').read_bytes())

    def test_both_orders_match_unadjusted_credit_and_reproduce_updates(self):
        root = self.prepare()
        first = self.paired(root, 'out')
        # Checkpoint metadata includes the literal source path.
        (root/'out').rename(root/'first')
        second = self.paired(root, 'out', 'joint-first')
        self.assertEqual(first['treatments'], {'control': {'paired_actor': 'control'},
                                              'joint': {'paired_actor': 'joint'}})
        self.assertEqual(list(second['treatments']), ['joint', 'control'])
        self.assertEqual(first['checkpoints'], second['checkpoints'])
        weights = [torch.load(root/'out'/name/'0001.pt', weights_only=True)['model']
                   for name in ('control', 'joint')]
        self.assertTrue(any(not torch.equal(weights[0][k], weights[1][k]) for k in weights[0]))
        self.assertEqual(len(first['performance']['joint']['epoch2']), 2)
        self.assertEqual([(c.args[1], c.args[3]) for c in self.panels.call_args_list[4:]],
                         [('full', 'full'), ('direct', 'v9-pass'), ('joint-after', 'v9-pass'),
                          ('control-after', 'v9-pass')])
        for report in (first, second):
            self.assertEqual(report['comparisons'][-1], dict(before='control', treatment='joint', rows=[]))
        control, joint = [next(r for r in trial.records(root/'out'/arm) if 'iteration' in r)
                          for arm in ('control', 'joint')]
        self.assertNotIn('baseline_behavior_sha256', control)
        self.assertEqual(control['behavior_sha256'], joint['baseline_behavior_sha256'])
        self.assertNotEqual(control['behavior_sha256'], joint['behavior_sha256'])
        self.assertEqual(joint['paired_actor']['runner']['prior'], 8)
        self.assertEqual(joint['paired_actor']['corp']['prior'], 6)

    def test_treatment_evidence_must_bind_changed_credit_to_ordinary_opening(self):
        root = self.prepare()

        def bad(folder, updates):
            if folder.name != 'joint':
                return
            if change == 'metadata':
                file = folder/'0001.pt'
                state = torch.load(file, weights_only=True)
                del state['metadata']['paired_actor']
                torch.save(state, file)
            elif change == 'ordinary':
                updates[0]['baseline_behavior_sha256'] = '0'*64
            elif change == 'unchanged':
                updates[0]['behavior_sha256'] = updates[0]['baseline_behavior_sha256']
            elif change == 'prior':
                updates[0]['paired_actor']['runner']['prior'] -= 1
            else:
                updates[1]['paired_actor']['corp']['rows'] += 1

        for change, message in (('metadata', 'treatment'), ('ordinary', 'PPO input'), ('unchanged', 'evidence'),
                                ('prior', 'opening seat'), ('counts', 'PPO population')):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, message):
                self.paired(root, change, corrupt=bad)
            self.assertFalse((root/change/'study.json').exists())


if __name__ == '__main__':
    unittest.main()
