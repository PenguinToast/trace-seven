"""Offline evidence for first-rollout comparison before panels are available."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import recent_replicates as recent
from dual_report import digest
from test_dual_pair_report import write_tar
from test_structure_replicates import PINS


class RecentEvidenceTest(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        self.attempt = root / recent.QUEUES[0] / 'attempt-local'
        self.attempt.mkdir(parents=True)
        self.log = root / 'controller.log'
        self.plan = (f'dual plan {recent.QUEUES[0]} {recent.study_for(self.attempt).launch}\nattempt {self.attempt}\n'
                     'device 0 recent-a-scratch-base 1\n')
        self.backup = f'recent-a-scratch-base backed up 1 1 {"a"*64} 2\n'
        self.base = f'recent-a-scratch-base completed 2 2 {"b"*64} 3\n'
        self.fork = f'device 0 recent-a-scratch-recent 4\nrecent-a-scratch-recent backed up 1 1 {"c"*64} 5\n'

    def test_only_latest_attempt_specific_receipt_in_order(self):
        self.log.write_text(self.plan.replace('attempt-local', 'attempt-old') + self.base
                            + self.plan + self.backup + self.base + self.fork)
        current = recent.receipts(self.attempt, self.log)
        self.assertEqual(current['recent-a-scratch-base']['sha256'], 'b'*64)
        self.assertFalse(current['recent-a-scratch-recent']['terminal'])
        for invalid in (self.plan + self.fork, self.plan + self.base + self.backup,
                        self.plan.replace('device 0', 'device 1') + self.base,
                        self.plan.replace(recent.study_for(self.attempt).launch, 'e'*64) + self.base,
                        self.plan + self.backup + self.backup, self.plan + self.base.replace('2 2', '2 1')):
            self.log.write_text(invalid)
            with self.assertRaises(ValueError):
                recent.receipts(self.attempt, self.log)

    def test_out_of_order_upload_requires_prior_launch_and_verified_base(self):
        self.log.write_text(self.plan + self.backup + self.fork + self.base)
        found = recent.receipts(self.attempt, self.log)
        self.assertTrue(found['recent-a-scratch-base']['terminal'])
        self.assertFalse(found['recent-a-scratch-recent']['terminal'])
        self.log.write_text(self.plan + self.backup + self.fork)
        with self.assertRaisesRegex(ValueError, 'Missing terminal base receipt'):
            recent.receipts(self.attempt, self.log)
        earlier = self.plan.split('device 0')[0] + self.fork + 'device 0 recent-a-scratch-base 5\n'
        self.log.write_text(earlier + self.base)
        with self.assertRaisesRegex(ValueError, 'Missing prior base launch'):
            recent.receipts(self.attempt, self.log)

    def test_three_arm_upload_must_match_prior_launch_and_terminal(self):
        queue = recent.structure.TURN_MEMORY
        attempt = self.attempt.parent.parent / queue / self.attempt.name
        header = f'dual plan {queue} {recent.study_for(attempt).launch}\nattempt {attempt}\n'
        base = 'device 0 recent-g-scratch-base 0\nrecent-g-scratch-base completed 5 8 ' + 'a'*64 + ' 1\n'
        second = 'device 0 recent-g-scratch-recent 2\n'
        third = 'device 0 recent-g-scratch-turn 3\nrecent-g-scratch-turn backed up 1 1 ' + 'b'*64 + ' 4\n'
        end = 'recent-g-scratch-recent completed 4 8 ' + 'c'*64 + ' 5\n'
        self.log.write_text(header + base + second + third + end)
        self.assertEqual(recent.receipts(attempt, self.log)['recent-g-scratch-turn']['blocks'], 1)
        for invalid in (base + third + second + end, base + second + third, base + second + third.replace(
                'device 0', 'device 1') + end):
            self.log.write_text(header + invalid)
            with self.assertRaises(ValueError):
                recent.receipts(attempt, self.log)

    def test_replication_receipts_cannot_be_reused_from_the_original_launch(self):
        attempt = self.attempt.parent.parent / recent.QUEUES[1] / self.attempt.name
        original = recent.study_for(self.attempt)
        repeat = recent.study_for(attempt)
        text = (self.plan + self.backup).replace(recent.QUEUES[0], recent.QUEUES[1]).replace('recent-a', 'recent-c')
        self.log.write_text(text)
        with self.assertRaisesRegex(ValueError, 'Wrong launch'):
            recent.receipts(attempt, self.log)
        self.log.write_text(text.replace(original.launch, repeat.launch))
        self.assertEqual(set(recent.receipts(attempt, self.log)), {'recent-c-scratch-base'})

    def test_never_infer_equality_from_schedule_or_a_pending_arm(self):
        def arm(sha):
            return dict(assignment='x', gpu='GPU', games=1024, learner={'corp': 5, 'runner': 2}, rollout_sha256=sha)
        self.enterContext(patch.object(recent.structure, 'plan', return_value=PINS))
        for treatment, expected in [(None, None), ('x', True), ('y', False)]:
            self.log.write_text(self.plan + self.base + (self.fork if treatment else ''))
            with patch.object(recent, 'first', side_effect=[arm('x'), arm(treatment)]):
                result = recent.report(self.attempt, self.log)['pairs']
            self.assertIs(result['recent-a']['first_rollout_equal'], expected)
            self.assertIsNone(result['recent-b']['first_rollout_equal'])

    def test_one_committed_block_with_later_uncommitted_log(self):
        name = 'recent-a-scratch-recent'
        path = self.attempt / (name + '.tar.gz')
        folder = '.neural/' + name
        plan = recent.structure.recipe(recent.study_for(self.attempt), PINS, 'recent-a', 'recent')
        fixed, step = plan['fixed'], plan['steps'][0]
        fixed['runtime']['executable'] = '/tmp/work/bun'
        records = [dict(device='GPU', parameters=2624899, prints=613, prior_choices=69275274),
                   dict(teacher_free=True, games=245760, used_past_style=False, used_past_ice_style=False,
                        belief_mode='shared', progress_schedule=dict(initial=0., fade=253952, start=245760),
                        used_progress=False, used_handicap=False, relation_fork=fixed['relation_fork'])]
        for i, assignment in enumerate(recent.assignments(fixed, step)):
            records += [dict(rollout_sha256='ab'[i]*64),
                        dict(schedule=assignment, iteration=i+1, scheduled=1024, completed=1024,
                             actor_gae=.8, value_lambda=.95, advantage_rms={'corp': .2, 'runner': .1},
                             learner={'corp': 20, 'runner': 21},
                             ordinary_stats={seat: dict(brier=.2) for seat in ('corp', 'runner')},
                             ordinary_finishes={}, ordinary_by_pilot={}, practice=0),
                        dict(ppo=dict(behavior_kl=.01)), dict(ppo=dict(behavior_kl=.01))]
        records.append(dict(seconds=100, peak_MiB=900))
        lines = list(map(json.dumps, records))
        record = dict(recent.stats(lines, gae=.8), **step, log='scratch-247808.123.log',
                      sha256=digest(b'opaque'), past_sha256=fixed['anchor']['past']['scratch'])
        trainer = '/tmp/work/.neural/recent-source/bench/neural/train.py'
        output = f'/tmp/work/{folder}/scratch-247808.123'
        command = (f"python -B -u {trainer} ppo --output {output}.pt --games 1024 --iterations 2 "
                   "--pool varied --curriculum 0.1 --deals recent-a --start 245760 --seed 197 --matched "
                   "--profile --beliefs --selective --width 192 --depth 3 --workers 16 --parallel 1024 "
                   f"--batch 1024 --lr {step['lr']} --entropy 0.003 --gae 0.8 --value-lambda 0.95 --kl-penalty 0.2 "
                   "--runtime bun --groups 1 --binary --headless --deterministic --bf16 --cuda-graphs --resident "
                   "--registration-prefix --bucket --persistent --ordinary-beliefs --relation-fork").split()
        command.append(json.dumps(fixed['relation_fork'], sort_keys=True))
        command += ("--progress 0.0 --progress-start 245760 --fade 253952 --teacher-free --checkpoint "
                    ".neural/long-f/scratch-245760.pt --opponent league --past .neural/long-f/scratch-243712.pt").split()
        files = {f'reports/{name}.log': dict(log=output + '.log', command=command),
                 folder + '/experiment.json': plan, folder + '/scratch-247808.json': record,
                 folder + '/scratch-247808.pt': b'opaque', folder + '/scratch-249856.456.log': b'{',
                 folder + '/' + record['log']: '\n'.join(lines).encode()}
        receipt = dict(sha256=write_tar(path, files), blocks=1)
        self.assertEqual(recent.first(self.attempt, PINS, 'recent-a', 'recent', receipt)['rollout_sha256'], 'a'*64)
        command[-1] = '.neural/long-f/scratch-245760.pt'
        receipt['sha256'] = write_tar(path, files)
        with self.assertRaisesRegex(ValueError, 'Wrong training command'):
            recent.first(self.attempt, PINS, 'recent-a', 'recent', receipt)
        command[-1] = '.neural/long-f/scratch-243712.pt'
        files[folder + '/scratch-247808.pt'] = b'replaced'
        receipt['sha256'] = write_tar(path, files)
        with self.assertRaisesRegex(ValueError, 'Incorrect first block'):
            recent.first(self.attempt, PINS, 'recent-a', 'recent', receipt)


if __name__ == '__main__':
    unittest.main()
