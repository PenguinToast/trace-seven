"""E1115. Distinguish the E1100 lease from the E1027 optimizer inputs."""
from contextlib import chdir
from dataclasses import replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import age_plan as plan
import age_results
import async_cloud
import cache_plan
import circuit_delta
import cloud_queue
import group_clock
import peer_follow
import stream_follow
import stream_space as space
import sweep_parents
import sweep_plan as prior
import sweep_results


class AgeOperator(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.folder = plan.TARGET.absolute()/('attempt-'+'a'*32)
        self.after = prior.TARGET.absolute()/space.SWEEP_ATTEMPT
        self.earlier = cache_plan.TARGET.absolute()/space.CACHE_ATTEMPT
        self.folder.mkdir(parents=True)
        for path, pin in [(self.after, 'SWEEP_SELECTION'), (self.earlier, 'CACHE_SELECTION')]:
            path.mkdir(parents=True)
            file = path/'selection.json'
            file.write_bytes(path.name.encode())
            self.enterContext(patch.object(space, pin, space.d.digest(file)))
        self.receipt = self.after/'lease.json'
        self.receipt.write_bytes(b'fixture')
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))

    def test_handoff_requires_verified_sweep_but_never_uses_sweep_weights(self):
        proof = self.after/'sweep.verified.json'
        proof.write_bytes(b'{"games":414720}')
        self.enterContext(patch.object(sweep_results, 'report', return_value=json.loads(proof.read_bytes())))
        self.assertEqual(peer_follow.predecessor('age'), (prior.TARGET, prior.LAUNCH, proof.name))
        self.assertTrue(peer_follow.signed_off('age', self.after, proof.name))
        with self.assertRaisesRegex(RuntimeError, 'already retires'):
            stream_follow.retirement_plan(self.after, (), prior.LAUNCH)
        parents, devices = {}, []
        for slot, name in enumerate(plan.SEEDS):
            key = f'lane{slot}'
            row = parents[name] = dict(job='cache-'+name[-1], lane=slot, update=240,
                                       initial='f'*64, rate=3e-6, seed=17+slot, adam_steps=500000+slot,
                                       archive='ab'[slot]*64, checkpoint='cd'[slot]*64)
            stats = dict(parent=row['initial'], rate=row['rate'], seed=row['seed'], steps=row['adam_steps'])
            devices.append(dict(slot=slot, job=row['job'], archive=row['archive'],
                                endpoints={key: row['checkpoint']}, training={key: stats}))
        report = self.earlier/'cache.verified.json'
        report.write_bytes(sweep_parents.canonical(dict(games=414720, devices=devices)))
        pin = space.d.digest(report)
        self.enterContext(patch.object(sweep_parents, 'REPORT', pin))
        origins = self.folder.parent/'origins.json'
        origins.write_bytes(sweep_parents.canonical(dict(report=pin, parents=parents)))
        package = dict(origins=space.d.digest(origins)), SimpleNamespace(parents=parents), {}
        self.enterContext(patch.object(plan, '_sealed', return_value=package))

        def verify():
            return space.scope(self.folder, plan.LAUNCH, self.after, self.receipt, space.shared_failed.INSTANCE)
        self.assertEqual(verify(), (prior, proof.name))
        for row in parents.values():
            for key in ('lane', 'rate', 'archive', 'checkpoint', 'seed', 'adam_steps'):
                with patch.dict(row, {key: None}), self.assertRaisesRegex(RuntimeError, 'E1027'):
                    verify()
        (self.after/'retire-window.intent.json').touch()
        with self.assertRaisesRegex(RuntimeError, 'after E1100'):
            verify()

    def test_snapshot_limit_replay_and_staging_route(self):
        self.assertIs(space.retire_rounds.window_reader(plan.TARGET.name), age_results)
        self.assertIs(group_clock.pilot(plan.TARGET.name), plan.adapter)
        self.assertEqual(space.LIVE_BYTES+space.upload_limit(plan.TARGET.name), 9_000_000_000)
        fork = circuit_delta.FORKS[plan.TARGET.name]
        launch, base, sources = circuit_delta._route(False, False, fork)
        self.assertEqual((launch, base), (cache_plan.LAUNCH, sweep_parents.INPUTS))
        self.assertEqual(len(sources), 2)
        for slot, spec in enumerate(plan.jobs()):
            name, args = spec['name'], spec['args']
            self.assertTrue(cloud_queue.window_job(spec))
            self.assertEqual(cloud_queue.harness_for(spec), 'queue_age.py')
            self.assertEqual(sources[args[args.index('--scratch')+1]],
                             f'{circuit_delta.directory(slot, launch)}/.neural/cache-{name[-1]}/lane{slot}/0239.pt')
            scope = dict(job=name, plan_sha256=plan.LAUNCH, version=1, run=plan.TARGET.name)
            job = async_cloud.Job(plan.LAUNCH, slot, slot, spec, self.folder, SimpleNamespace(scope=scope))
            self.assertEqual(async_cloud.freeze_bound(job), 512 << 20)
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, key=prior.LAUNCH))
        with patch.object(age_results, 'report', return_value=dict(games=69120)):
            self.assertEqual(stream_follow.terminal_reporter(self.folder)(), dict(games=69120))
        self.assertEqual(json.loads((self.folder/'age.verified.json').read_bytes()), dict(games=69120))


if __name__ == '__main__':
    unittest.main()
