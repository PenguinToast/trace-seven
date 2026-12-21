"""E1178. Exercise dispatch without a GPU, provider, credentials or upload."""
from contextlib import chdir
from dataclasses import replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import circuit_delta
import closed_generations
import lag_plan as prior
import lag_results
import peer_follow
import route_admission
import route_plan as plan
import route_results
import stream_follow
import stream_space as space
import sweep_plan
from test_credit_route import package


class Operator(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.folder = plan.TARGET.absolute()/('attempt-'+'a'*32)
        self.after = prior.TARGET.absolute()/space.LAG_ATTEMPT
        self.folder.mkdir(parents=True)
        self.after.mkdir(parents=True)
        for path in (self.after, self.folder):
            (path/'selection.json').write_bytes(path.name.encode())
            (path/'claimed.json').write_bytes(b'lease')
        self.enterContext(patch.object(space, 'LAG_SELECTION', space.d.digest(self.after/'selection.json')))
        self.enterContext(patch.dict(space.shared_failed.PINS,
                                     {'claimed.json': space.d.digest(self.after/'claimed.json')}))
        self.receipt = self.after/'lease.json'
        self.receipt.write_bytes(b'fixture')
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        self.report = self.after/'lag.verified.json'

    def test_recheck_trial_and_reconstruct_both_starts_before_retirement(self):
        origins, parents, devices = {}, {}, []
        for i, (job, name) in enumerate(zip(prior.SEEDS, plan.SEEDS, strict=True)):
            start = dict(checkpoint=str(i)*64, adam_steps=700000+i)
            origins[job] = start
            parents[name] = dict(start)
            devices.append(dict(slot=i, job=job, detail=dict(parent=start)))
        result = dict(games=69120, devices=devices)
        self.report.write_text(json.dumps(result))
        (self.after.parent/'origins.json').write_bytes(b'starts')
        self.assertEqual(peer_follow.predecessor('route'), (prior.TARGET, prior.LAUNCH, self.report.name))
        gpu = self.enterContext(patch.object(route_admission, 'admission', side_effect=ValueError('GPU drift')))
        read = self.enterContext(patch.object(lag_results, 'report', return_value=result))
        self.enterContext(patch.object(prior.parents, 'decode', return_value=origins))
        self.enterContext(patch.object(plan, '_sealed', return_value=({}, SimpleNamespace(parents=parents), {})))

        def scope():
            return space.scope(self.folder, plan.LAUNCH, self.after, self.receipt, space.shared_failed.INSTANCE)

        with self.assertRaisesRegex(ValueError, 'GPU drift'):
            scope()
        read.assert_not_called()
        gpu.side_effect = None
        self.assertTrue(peer_follow.signed_off('route', self.after, self.report.name))
        self.assertEqual(scope(), (prior, self.report.name))
        for key in parents:
            with patch.dict(parents[key], adam_steps=0), self.assertRaisesRegex(RuntimeError, 'starting state'):
                scope()
        self.report.write_text('{}')
        with self.assertRaisesRegex(RuntimeError, 'predecessor result'):
            scope()
        (self.after/'selection.json').write_bytes(b'wrong')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            scope()

    def test_pinned_bundle_despite_independent_seeds_and_bounded_freeze(self):
        Path('bun').write_bytes(b'\x7fELFruntime')
        root = self.folder.parent
        package(root, plan.jobs(), library='.neural/libactor_route.so')
        with patch.multiple(plan, LAUNCH=space.d.plan(root)[1], PLAN=plan.fingerprint(plan.read_plan(root))):
            jobs, payload = stream_follow.pinned(root, plan.LAUNCH)
            self.assertEqual(tuple(f.name for f in payload[2:]), plan.WORKERS)
            self.assertEqual(jobs, plan.jobs())
        self.assertEqual(space.LIVE_BYTES+space.upload_limit(root.name), 9_000_000_000)
        launch, _, sources = circuit_delta._route(False, False, circuit_delta.FORKS[root.name])
        self.assertEqual(launch, sweep_plan.LAUNCH)
        for slot, spec in enumerate(jobs):
            args = spec['args']
            self.assertEqual(sources[args[args.index('--scratch')+1]],
                             f'{circuit_delta.directory(slot, launch)}/.neural/sweep-{spec["name"][-1]}/lane{slot}/0239.pt')
            job = async_cloud.Job(plan.LAUNCH, slot, slot, spec, self.folder, SimpleNamespace())
            self.assertEqual(async_cloud.freeze_bound(job), 512 << 20)
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, key=prior.LAUNCH))
        with patch.object(route_results, 'report', return_value=dict(games=69120)):
            self.assertEqual(stream_follow.terminal_reporter(self.folder)(), dict(games=69120))
        self.assertEqual(json.loads((self.folder/'route.verified.json').read_bytes()), dict(games=69120))

    def test_eager_retirement_is_exclusive_and_does_not_repeat(self):
        devices = ['left', 'right']
        for path in (self.report, *(self.after/(name+'.tar.gz') for name in prior.SEEDS)):
            path.write_bytes(b'fixed')
        (self.after/'outbox').mkdir()
        (self.after/'outbox/uploads.json').write_bytes(b'journal')
        (self.after/'deployed.json').write_text(json.dumps(dict(key=prior.LAUNCH, devices=devices,
                                                               attempt=self.after.name)))
        self.enterContext(patch.object(space.d, 'execute', return_value=str(21 << 30)))
        self.enterContext(patch.object(space.d, 'credentials', return_value=['offline']))
        self.enterContext(patch.object(space.d, 'archives',
                                       return_value={'scratch': SimpleNamespace(bucket=closed_generations.BUCKET)}))

        def retire(ssh, after, spec, store, order, guard, *, minimum_bytes):
            guard()
            self.assertEqual((after, spec, order, minimum_bytes), (self.after, lag_results.protocol(), devices, 0))
            for label, commit in (('intent', False), ('done', True)):
                (after/f'retire-window.{label}.json').write_text(json.dumps(
                    dict(launch=prior.LAUNCH, seed=False, committed=commit)))
            return 148*31_000_000

        handoff = self.enterContext(patch.object(space.retire_rounds, 'handoff', side_effect=retire))

        def run(order):
            space.route_space(None, self.folder, self.after, order, None, lambda: None, Mock())
        with self.assertRaisesRegex(RuntimeError, 'Changed E1165'):
            run(devices[::-1])
        handoff.assert_not_called()
        run(devices)
        run(devices)
        handoff.assert_called_once()
        self.report.write_bytes(b'changed')
        with self.assertRaisesRegex(RuntimeError, 'retirement receipts'):
            run(devices)
        with self.assertRaisesRegex(RuntimeError, 'guarded E1174'):
            stream_follow.retirement_plan(self.after, (), prior.LAUNCH)
        with self.assertRaisesRegex(RuntimeError, 'verified successor'):
            stream_follow.retirement_plan(self.folder, (), plan.LAUNCH)


if __name__ == '__main__':
    unittest.main()
