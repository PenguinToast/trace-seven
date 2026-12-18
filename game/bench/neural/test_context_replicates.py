"""Synthetic evidence for the offline E118 reader, including rejection cases."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import context_replicates as context
from scorecard import Deal, FINAL
from test_dual_pair_report import write_tar


class ArchiveTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.attempt = self.root / 'attempt-local'
        self.attempt.mkdir()
        self.log = self.root / 'controller.log'
        self.name = 'context-a-scratch-control'

    def test_require_terminal_marker_for_right_job_and_attempt(self):
        marker = (f'dual plan cloud-context-e118 {context.LAUNCH}\nattempt other\n'
                  f'{self.name} completed 1 2 {"b"*64} 1\nattempt {self.attempt}\n'
                  f'device 0 {self.name} 2\n{self.name} backed up 1 1 {"b"*64} 3\n'
                  f'{self.name} completed 2 2 {"a"*64} 4\n')
        self.log.write_text(marker)
        self.assertEqual(context.receipts(self.log, self.attempt), {self.name: 'a'*64})
        with patch.object(context, 'plan', return_value={}), self.assertRaisesRegex(ValueError, 'Missing terminal'):
            context.report(self.attempt, self.log)
        for wrong in (marker.replace('device 0', 'device 1'), marker.replace('completed 2 2', 'completed 2 1'),
                      marker.replace(context.LAUNCH, 'x'*64), marker + marker):
            self.log.write_text(wrong)
            with self.assertRaises(ValueError):
                context.receipts(self.log, self.attempt)

    def test_mixed_console_preamble_never_changes_receipt_bytes(self):
        body = (f'dual plan cloud-context-e118 {context.LAUNCH}\nattempt {self.attempt}\n'
                f'device 0 {self.name} 1\n{self.name} completed 2 2 {"a"*64} 4\n').encode()
        for header in (b'\xef\xbb\xbf', b'Warm iterations 1\x963\r\n'):
            self.log.write_bytes(header + body)
            self.assertEqual(context.receipts(self.log, self.attempt), {self.name: 'a'*64})
            self.log.write_bytes(header + body.replace(b'completed', b'complete\x96'))
            with self.assertRaises(UnicodeDecodeError):
                context.receipts(self.log, self.attempt)

    def test_untrusted_models_are_only_hashed_and_unsafe_members_rejected(self):
        path = self.attempt / (self.name + '.tar.gz')
        prefix = '.neural/' + self.name + '/'
        data = {f'reports/{self.name}.log': b'worker output',
                prefix + 'experiment.json': {}, prefix + 'scratch-247808.pt': b'opaque'}
        h = write_tar(path, data)
        root, hashes, log = context.snapshot(self.attempt, self.name, h)
        self.assertEqual(log, 'worker output')
        self.assertEqual(context.read(root / 'experiment.json'), {})
        self.assertEqual(hashes, {prefix + 'scratch-247808.pt': context.digest(b'opaque')})
        self.assertNotIn(prefix + 'scratch-247808.pt', root.data)
        with self.assertRaisesRegex(ValueError, 'digest'):
            context.snapshot(self.attempt, self.name, 'c'*64)
        for bad in ('../other.log', 'executable.py', '/escape.log'):
            h = write_tar(path, {**data, prefix + bad: b'other'})
            with self.assertRaisesRegex(ValueError, 'Unexpected'):
                context.snapshot(self.attempt, self.name, h)

    def test_plan_binds_both_lane_order_and_payload(self):
        payload = self.root / 'inputs.tar.gz'
        payload.write_bytes(b'pinned')
        inputs = [dict(inputs=context.digest(b'pinned')), [['a'], ['b']], {'x': 'digest'}]
        for key, value in zip(('jobs', 'lanes', 'files'), inputs):
            (self.root / (key + '.json')).write_text(json.dumps(value))
        pin = context.digest(json.dumps(inputs, sort_keys=True, separators=(',', ':')).encode())
        with patch.object(context, 'PLAN', pin):
            self.assertEqual(context.plan(self.root), inputs[2])
            payload.write_bytes(b'other')
            with self.assertRaisesRegex(ValueError, 'package'):
                context.plan(self.root)
            (self.root / 'lanes.json').write_text(json.dumps(inputs[1][::-1]))
            with self.assertRaisesRegex(ValueError, 'plan'):
                context.plan(self.root)

    def test_split_must_resume_its_own_first_block_and_preserve_training_recipe(self):
        fixed = dict(training='context-b', training_seed=101)
        step = list(context.schedule(context.END, context.BLOCK, lane='scratch', at=context.START,
                                     separate_value_context=True))[-1]
        folder = '/tmp/work/.neural/context-b-scratch-separate'
        log = 'scratch-249856.111.log'
        line = (f'python -B -u /tmp/work/.neural/context-source/bench/neural/train.py ppo '
                f'--output {folder}/scratch-249856.111.pt --games 1024 --iterations 2 --pool varied '
                '--curriculum 0.1 --deals context-b --start 247808 --seed 101 --matched --profile '
                '--beliefs --selective --width 192 --depth 3 --workers 16 --parallel 1024 --batch 1024 '
                '--lr 2.988349470550514e-05 --entropy 0.003 --gae 0.8 --value-lambda 0.95 --kl-penalty 0.2 '
                '--runtime bun --groups 1 --binary --headless --deterministic --bf16 --cuda-graphs '
                '--resident --registration-prefix --bucket --persistent --ordinary-beliefs '
                '--separate-value-context --progress 0.0 --progress-start 245760 --fade 253952 '
                f'--teacher-free --checkpoint {folder}/scratch-247808.pt --opponent league '
                '--past .neural/long-f/scratch-245760.pt')
        launch = dict(log=folder + '/' + log, command=line.split())
        context.check_launch(launch, fixed, step, 'separate', log)
        for src, dst in (('--separate-value-context', ''), ('--seed 101', '--seed 97'),
                         ('--matched', '--reset-optimizer'), (folder + '/scratch-247808.pt', 'baseline.pt')):
            launch['command'] = line.replace(src, dst).split()
            with self.subTest(change=src), self.assertRaisesRegex(ValueError, 'training command'):
                context.check_launch(launch, fixed, step, 'separate', log)


class OutcomesTest(unittest.TestCase):
    @staticmethod
    def games(wins):
        games = []
        for i in range(144):
            winners = {('hard', 'hard'): 'runner'}
            for opponent in FINAL:
                winners['net', opponent] = 'corp' if i < wins else 'runner'
                winners[opponent, 'net'] = 'runner'
                winners['hard', opponent] = winners[opponent, 'hard'] = 'runner'
            games.append(Deal((), (), (f'corp-{i//12}-a', f'runner-{i%12}-b'), winners))
        return games

    def test_compare_vs_shared_parent_and_between_arms_on_separate_clocks(self):
        initial, baseline, separate = map(self.games, (36, 72, 108))
        clocks = dict(control=dict(wall_s=1800, rollout_hashes=['first']), separate=dict(wall_s=7200))
        worker = []
        for side in ('corp', 'runner'):
            for group in ('transfer', 'medium', 'guarded', 'past', 'hard'):
                rivals = context.TRANSFER if group == 'transfer' else (group,)
                n = len(rivals)
                a, b, c = (36, 72, 108) if side == 'corp' else (144, 144, 144)
                worker.append(dict(seat=side, group=group, end=context.END, games=144*n, initial=a*n,
                                   baseline=b*n, fork=c*n, baseline_rate=b/144, fork_rate=c/144,
                                   **context.difference(separate, baseline, side, rivals)))
        saved = dict(start=context.START, deals=144, lanes=dict(scratch=dict(
            treatment='separate_value_context', before=False, after=True, rows=worker, initial_rollout='first')))
        rows = context.outcomes(initial, baseline, separate, clocks, saved)
        row = rows[0]
        self.assertEqual((row['seat'], row['group'], row['games'], row['pp']), ('corp', 'transfer', 432, 25.))
        self.assertEqual(row['since_initial']['control']['pp_per_training_hour'], 50.)
        self.assertEqual(row['since_initial']['separate']['pp_per_training_hour'], 25.)
        # Three identical outcomes per opening add no independent evidence.
        self.assertAlmostEqual(row['paired95_pp'][1], rows[1]['paired95_pp'][1])
        self.assertIsNone(rows[-1]['paired95_pp'])
        worker[0]['fork'] += 1
        with self.assertRaisesRegex(ValueError, 'paired comparison'):
            context.outcomes(initial, baseline, separate, clocks, saved)


if __name__ == '__main__':
    unittest.main()
