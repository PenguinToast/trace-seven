"""E1027. Check the exact worker bindings, inheritance and sparse restoration on CPU."""
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cache_gate
import cache_dual_referee as cache_referee
import cache_rule
import queue_cache_stage as worker
from test_stock_gate import INDEXED, tagged


RATES = {'cache-a': (3e-6, 6e-6), 'cache-b': (6e-6, 3e-6)}


class Worker(unittest.TestCase):
    def test_worker_import_and_library_boundary(self):
        # Start clean even when another test has already loaded the learner.
        code = """import sys
sys.path.insert(0, sys.argv[1])
import queue_cache_stage as w
assert w._fixed()['native.py'] == w.cache_parents.WORKER
assert set(sys.modules).isdisjoint({'credit_stage', 'streaming_resident', 'native_audit', 'native',
                                    'cache_dual_referee', 'cache_referee', 'fresh_registration', 'torch', 'numpy'})"""
        subprocess.run([sys.executable, '-IBS', '-c', code, HERE], check=True)
        pins = worker._fixed()
        self.assertEqual(worker.REFEREE, cache_referee.SCRIPTS)
        for name in ('credit_stage.py', 'cache_parents.py', 'cache_registration.py',
                     'cache_rule.py', 'sustained_fork.py'):
            self.assertEqual(pins[name], worker.digest((HERE/name).read_bytes().replace(b'\r\n', b'\n')))
        for smoke in (False, True):
            for library, _ in cache_gate.LIBRARIES:
                expected = dict(cache_gate.LIBRARIES)
                expected[library] = 'changed'
                with (patch.object(worker.queue, 'digest', side_effect=expected.__getitem__),
                      self.assertRaisesRegex(ValueError, 'library')):
                    with worker.worker(Path('native_trial.py'), smoke):
                        self.fail('Loaded a worker with a mismatched builder')

    def test_command_keeps_ancestry_and_dual_audit(self):
        self.assertEqual(worker.SEEDS, {'cache-a': (1549, 1553), 'cache-b': (1559, 1567)})
        for job, seeds in worker.SEEDS.items():
            root = Path('.neural')/job
            args = ['native_trial.py', root.as_posix(), '--window-curve', '240', '--scratch',
                    f'.neural/study/{job}/parent.pt', '--past', worker.PAST, '--exe', '.neural/progress-e1007']
            self.assertEqual(worker.job(args)['name'], job)
            with self.assertRaises(ValueError):
                worker.job([*args[:-1], '.neural/progress-e979'])
            for slot, seed in enumerate(seeds):
                cmd = worker.command(root, slot, seed, worker.EXE, False)
                path = root/'scratch.pt' if slot == 0 else Path('.neural/study')/job/'lane1.pt'
                self.assertEqual(Path(cmd[cmd.index('--checkpoint')+1]), path)
                self.assertEqual(float(cmd[cmd.index('--lr')+1]), RATES[job][slot])
                self.assertEqual([cmd[cmd.index(k)+1] for k in
                                  ('--iterations', '--epochs', '--parallel', '--audit-workers', '--seed')],
                                 ['240', '2', '384', '12', str(seed)])
                self.assertTrue({'--persistent-audit', '--stream-audit', '--repair-mismatches',
                                 '--overlap-credit', '--forced-passes', '--current-links'} <= set(cmd))
                with self.assertRaises(ValueError):
                    worker.command(root, slot, seeds[1-slot], worker.EXE, False)

    def test_assignment_rejects_inherited_rate_change_and_fixture_on_cuda(self):
        parents = {job: {lane: dict(rate=RATES[job][j], seed=100+d*2+j, workload=f'old-{d}-{j}')
                         for j, lane in enumerate(worker.LANES)} for d, job in enumerate(worker.SEEDS)}
        raw = b'fixture'
        pin = worker.digest(raw)
        with patch.object(worker.cache_parents, 'decode', return_value=parents):
            course = cache_rule.Course(raw, pin)
            with patch.dict(parents['cache-b']['lane0'], rate=3e-6), self.assertRaisesRegex(ValueError, 'rate'):
                cache_rule.Course(raw, pin)
        for signed in (None, 'f'*64):
            with patch.object(cache_rule, 'PARENTS', signed), self.assertRaisesRegex(ValueError, 'manifest'):
                course.admit(SimpleNamespace(device='cuda'), {}, b'', [])
        for job, seeds in worker.SEEDS.items():
            for i, lane in enumerate(worker.LANES):
                record = course.assignment(seeds[i], lane, worker.WORKLOADS[f'{job}-{i}'])
                self.assertEqual(record['parent'], parents[job][lane])
                self.assertEqual(record['rate'], record['parent']['rate'])

    def test_sparse_restore_covers_both_switches_and_repair(self):
        # On B, 0–15 use the original builder, 16–23 the cache and 24
        # the original again. Charge the repair at 17 to the cache.
        job, lane = 'cache-b', 'lane1'
        root = Path('.neural')/job
        parent = dict(checkpoint='a'*64, adam_steps=999, rate=3e-6)
        workload = worker.WORKLOADS[job+'-1']
        record = dict(parent=parent, workload=workload, seed=worker.SEEDS[job][1], rate=3e-6)

        def assign(seed, seat, digest):
            self.assertEqual((seed, seat, digest), (record['seed'], lane, workload))
            return record

        markers = {}
        for i in range(25):
            row = tagged('test-b', lane, i)
            row['identity'].update(worker=worker.cache_parents.WORKER, initial=parent['checkpoint'], workload=workload)
            row['log'][0]['replayed'] = [0] if i == 17 else []
            row['log'][-1].update(warm_rate=record, shared=dict(device='cuda'))
            row['upload'].update(job=job, indexed=True, primary=INDEXED)
            timing = dict(submit_s=.05)
            if i != 17:
                timing.update(join_s=.02, worker_s=1., worker_cpu_s=.9)
            proof = dict(library=cache_gate.CACHE_PIN if 16 <= i < 24 else cache_gate.PIN,
                         submitted=True, joined=i != 17, timing=timing)
            row.update(stage=dict(carry=True, fallback=i == 17, frames=3, rows=486),
                       completed=None, credit_stage=proof, compact_referee=cache_gate.compact(1, i),
                       referee=dict(direct=True, seed=f'{job}-1/{i}/0', workers=12))
            markers[root/lane/f'{i:04d}.ready.json'] = row

        def resume():
            return worker.prefix(SimpleNamespace(assignment=assign), root/lane, 25, False)

        hashes = {root/'lane1-workload.json': workload, worker.checkpoint(root, 1): parent['checkpoint']}
        with (patch.object(worker.queue, 'digest', side_effect=hashes.__getitem__),
              patch.object(worker.queue, 'read', side_effect=markers.__getitem__),
              patch('stream_epoch.verify', return_value=dict(passes=[dict(backward=4), dict(backward=4)]))):
            self.assertEqual(resume(), 999+25*8)
            with patch.dict(row['referee'], direct=False), self.assertRaisesRegex(ValueError, 'verifier'):
                resume()
            repaired = markers[root/lane/'0017.ready.json']['credit_stage']
            with patch.dict(repaired, library=cache_gate.PIN), self.assertRaisesRegex(ValueError, 'credit stage'):
                resume()
            with patch.dict(row, credit_stage=None), self.assertRaisesRegex(ValueError, 'credit stage'):
                resume()


if __name__ == '__main__':
    unittest.main()
