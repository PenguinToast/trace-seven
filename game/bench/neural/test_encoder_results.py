"""Trust only complete frozen and active training evidence, including tails."""
from copy import deepcopy
import json
from pathlib import Path, PurePosixPath
import sys
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import cloud_queue
import encoder_results as reader
import queue_encoder as worker


def protocol():
    return reader.protocol(SimpleNamespace(PAIRS=worker.PAIRS, SEEDS=worker.SEEDS, ROUNDS=worker.ROUNDS,
        TARGET=Path('cloud-encoder-e416'), EXE='.neural/simulator', PLAN='plan', LAUNCH='launch', REFERENCE='r'))


class TestEncoderResults(unittest.TestCase):
    def test_each_worker_matches_the_reader_and_only_the_frozen_worker_omits_parameters(self):
        study = protocol()
        hashes = {f: f for f in ('scratch.pt', 'experiment.json', 'workload.json')}
        for name, (seed, order) in worker.PAIRS.items():
            root = PurePosixPath('.neural')/name
            args = ['bench/neural/native_trial.py', str(root), '--encoder-order', order[0]+'-first',
                    '--scratch', 'parent', '--past', 'past', '--exe', study.exe]
            job = dict(args=args, outputs=[str(root), str(root)+'-controls'])
            self.assertEqual(cloud_queue.harness_for(job), 'queue_encoder.py')
            with self.assertRaises(ValueError):
                cloud_queue.harness_for(dict(job, outputs=[str(root)]))
            q = dict(args=args[1:], torch='torch', worker='exe')
            for arm in order:
                marker, config = bounded.worker(q, hashes, arm, seed, protocol=study)
                self.assertEqual(marker['args'], worker.command(root, arm, seed, study.exe, False))
                self.assertIs(config.get('freeze_board', False), arm == 'frozen')
                self.assertEqual(config['epochs'], 2)
                self.assertTrue(config['overlap_credit'] and config['ppo_no_prefill'])
                with self.assertRaisesRegex(ValueError, 'credit'):
                    bounded.raw_behavior(study, dict(runner_critic=[]), arm, [])

    def test_reject_swapped_arm_stale_steps_and_unreported_partial_minibatch(self):
        study = protocol()
        n = study.rounds
        epoch = dict(ppo=dict(steps=1025, padding=dict(steps=dict(live=1025, allocated=1040))))
        for arm in study.arms:
            frozen = arm == 'frozen'
            files = {f'{arm}/{i:04d}.ready.json': json.dumps(dict(log=[epoch, epoch])) for i in range(n)}
            proof = dict(checked=n, tensors=12, frozen=frozen, parameters=92 if frozen else 104,
                         unchanged=[12 if frozen else 0]*n, adam_steps=[4*(i+1) for i in range(n)])
            reader.check_arm(arm, dict(encoder=proof), {}, files, study)
            for key, value in [('frozen', not frozen), ('tensors', 11), ('checked', n-1),
                               ('unchanged', [0 if frozen else 12]*n), ('adam_steps', [2*(i+1) for i in range(n)])]:
                with self.subTest(arm=arm, key=key), self.assertRaises(ValueError):
                    reader.check_arm(arm, dict(encoder={**proof, key: value}), {}, files, study)
            partial = deepcopy(files)
            partial[f'{arm}/0001.ready.json'] = json.dumps(dict(log=[epoch]))
            with self.assertRaisesRegex(ValueError, 'passes'):
                reader.check_arm(arm, dict(encoder=proof), {}, partial, study)


if __name__ == '__main__':
    unittest.main()
