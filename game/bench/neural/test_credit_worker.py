"""E991. Check the actual command and sparse-resume bindings, without CUDA."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_gate
import credit_referee
import credit_registration as proposal
import queue_credit_stage as worker
from test_stock_gate import INDEXED, tagged


class Worker(unittest.TestCase):
    def test_carries_both_rates_and_checks_each_lane_independently(self):
        self.assertEqual(tuple(worker.SEEDS), ('credit-a', 'credit-b'))
        self.assertTrue(set(worker.WORKLOADS.values()).isdisjoint(proposal.WORKLOADS.values()))
        for job, seeds in worker.SEEDS.items():
            root = Path('.neural')/job
            argv = ['native_trial.py', root.as_posix(), '--window-curve', '240', '--scratch',
                    f'.neural/study/{job}/parent.pt', '--past', worker.PAST, '--exe', worker.EXE]
            self.assertEqual(worker.job(argv)['name'], job)
            with self.assertRaises(ValueError):
                worker.job([*argv[:-1], worker.prior.EXE])
            for slot, seed in enumerate(seeds):
                cmd = worker.command(root, slot, seed, worker.EXE, False)
                self.assertEqual(Path(cmd[cmd.index('--checkpoint')+1]), worker.checkpoint(root, slot))
                self.assertEqual(float(cmd[cmd.index('--lr')+1]), {'credit-a': (3e-6, 6e-6), 'credit-b': (6e-6, 3e-6)}[job][slot])
                self.assertEqual(cmd[cmd.index('--iterations')+1], '240')
                self.assertEqual(cmd[cmd.index('--epochs')+1], '2')
                self.assertEqual(cmd[cmd.index('--audit-workers')+1], '12')
                self.assertTrue({'--persistent-audit', '--stream-audit', '--repair-mismatches'} <= set(cmd))
                with self.assertRaises(ValueError):
                    worker.command(root, slot, seeds[1-slot], worker.EXE, False)

    def test_loader_authenticates_both_libraries_and_pins_staging(self):
        pins = worker._fixed()
        self.assertEqual(pins['native_audit.py'], credit_referee.SCRIPTS['native_audit.py'])
        for name in ('credit_stage.py', 'sustained_fork.py', 'credit_live_registration.py'):
            data = Path(__file__).with_name(name).read_bytes().replace(b'\r\n', b'\n')
            self.assertEqual(pins[name], worker.digest(data))
        for hashes in (['stale'], [credit_gate.PIN, 'stale']):
            with (patch.object(worker.queue, 'digest', side_effect=hashes),
                  self.assertRaisesRegex(ValueError, 'library')):
                with worker.worker(Path('native_trial.py'), False):
                    self.fail('Entered a worker with a mismatched library')

    def test_recovery_reconstructs_age_across_first_staging_switch(self):
        # B switches both learners at update 16. The older ordinary-path
        # weights can be omitted, but their verifier and PPO evidence cannot.
        job, lane = 'credit-b', 'lane1'
        root = Path('.neural')/job
        parent = dict(checkpoint='a'*64, adam_steps=999, rate=3e-6)
        workload = worker.WORKLOADS[job+'-1']
        record = dict(parent=parent, workload=workload, seed=worker.SEEDS[job][1], rate=3e-6)

        def assign(seed, seat, digest):
            self.assertEqual((seed, seat, digest), (record['seed'], lane, workload))
            return record

        proof = dict(library=credit_gate.PIN, submitted=True, joined=True,
                     timing=dict(submit_s=.05, join_s=.02, worker_s=1., worker_cpu_s=.9))
        markers = {}
        for i in range(17):
            row = tagged('test-b', lane, i)
            row['identity'].update(worker=worker.credit_parents.WORKER,
                                   initial=parent['checkpoint'], workload=workload)
            row['log'][0]['replayed'] = []
            row['log'][-1].update(warm_rate=record, shared=dict(device='cuda'))
            row['upload'].update(job=job, indexed=True, primary=INDEXED)
            row.update(stage=dict(carry=True, fallback=False, frames=3, rows=486),
                       completed=None, credit_stage=proof if i == 16 else None,
                       referee=dict(direct=True, seed=f'{job}-1/{i}/0', workers=12))
            markers[root/lane/f'{i:04d}.ready.json'] = row

        def resume():
            return worker.prefix(SimpleNamespace(assignment=assign), root/lane, 17, False)

        with (patch.object(worker.queue, 'digest', side_effect=lambda p: {
                  root/'lane1-workload.json': workload, worker.checkpoint(root, 1): parent['checkpoint']}[p]),
              patch.object(worker.queue, 'read', side_effect=markers.__getitem__),
              patch('stream_epoch.verify', return_value=dict(passes=[dict(backward=4), dict(backward=4)]))):
            self.assertEqual(resume(), 999 + 17*8)
            with patch.dict(row, credit_stage=None), self.assertRaisesRegex(ValueError, 'credit stage'):
                resume()
            with patch.dict(row['referee'], direct=False), self.assertRaisesRegex(ValueError, 'verifier'):
                resume()
            early = markers[root/lane/'0000.ready.json']
            with patch.dict(early, credit_stage=proof), self.assertRaisesRegex(ValueError, 'control'):
                resume()


if __name__ == '__main__':
    unittest.main()
