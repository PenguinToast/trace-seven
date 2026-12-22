"""Check the selection decision, recovery limits and authenticated parent mapping."""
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
import async_cloud
import circuit_delta
import cloud_queue
import curve_results
import dual_queue
import group_clock
import reach_plan
import retire_rounds
import cadence_plan as plan
import cadence_results
import stream_follow
import stream_space
from test_credit_route import package


class CadenceOperator(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))

    def test_recheck_rejects_replaced_archive_or_edited_receipt(self):
        import ascent_parents
        from cadence_follow import recheck_origins
        files = {'reach-a': b'first', 'reach-b': b'other'}
        origin = Path.cwd()
        for job, data in files.items():
            (origin/(job+'.tar.gz')).write_bytes(data)
        (origin/'reach.verified.json').write_bytes(b'verified')
        parents = {job: dict(job=job, archive=plan.digest(data)) for job, data in files.items()}
        expected = {job: plan.digest(data) for job, data in files.items()}
        with patch.object(ascent_parents, 'REPORT', plan.digest(b'verified')), \
                patch('heads_replicates.receipts', return_value=expected):
            recheck_origins(origin, None, parents)
            (origin/'reach-b.tar.gz').write_bytes(b'alter')
            with self.assertRaisesRegex(ValueError, 'archive'):
                recheck_origins(origin, None, parents)
            expected['reach-b'] = plan.digest(b'alter')
            with self.assertRaisesRegex(ValueError, 'receipts'):
                recheck_origins(origin, None, parents)

    def test_each_lower_rate_reach_optimizer_seeds_one_shared_and_one_probe_arm(self):
        route = circuit_delta.FORKS[plan.TARGET.name]
        launch, _, sources = circuit_delta._route(False, False, route)
        self.assertEqual(launch, reach_plan.LAUNCH)
        self.assertEqual(set(sources), set(dict(plan.paths()).values()))
        self.assertIs(group_clock.pilot(plan.TARGET.name), plan.adapter)
        self.assertEqual(plan.TREATMENT, {'cadence-a': 1, 'cadence-b': 0})
        self.assertEqual(plan.SEEDS, {'cadence-a': (1993, 1993), 'cadence-b': (1997, 1997)})
        for i, job in enumerate(plan.jobs()):
            args, name = job['args'], job['name']
            self.assertEqual(sources[args[5]], f'{circuit_delta.directory(i, launch)}/.neural/'
                                              f'reach-{name[-1]}/lane{i}/0239.pt')
            self.assertEqual(plan.parents.STREAMS[name][:2], ('reach-'+name[-1], i))
            self.assertEqual([plan.adapter.rate(name, slot) for slot in (0, 1)], [3e-6, 3e-6])
            self.assertEqual(cloud_queue.harness_for(job), 'queue_cadence.py')
            with self.assertRaises(ValueError):
                cloud_queue.harness_for(dict(job, args=args[:3]+['240']+args[4:]))

    def test_only_one_package_with_bounded_snapshots_and_verified_publication(self):
        Path('bun').write_bytes(b'\x7fELFruntime')
        root = plan.TARGET.absolute()
        folder = root/('attempt-'+'2'*32)
        package(root, plan.jobs(), library='.neural/libcompleted_stream.so')
        self.enterContext(patch.multiple(plan, LAUNCH=dual_queue.plan(root)[1],
                                        PLAN=plan.fingerprint(plan.read_plan(root))))
        jobs, files = stream_follow.pinned(root, plan.LAUNCH)
        self.assertEqual(jobs, plan.jobs())
        self.assertEqual(tuple(p.name for p in files[2:]), plan.WORKERS)
        self.assertIs(retire_rounds.window_reader(root.name), cadence_results)
        self.assertEqual(curve_results.study_for(root).launch, plan.LAUNCH)
        with self.assertRaises(ValueError):
            dual_queue.partition(jobs, [[j['name']] for j in reversed(jobs)])
        self.assertEqual(stream_space.LIVE_BYTES + stream_space.upload_limit(root.name), 9_000_000_000)
        for i, spec in enumerate(jobs):
            name = spec['name']
            scope = dict(job=name, plan_sha256=plan.LAUNCH, version=1, run=root.name)
            job = async_cloud.Job(plan.LAUNCH, i, i, spec, folder, SimpleNamespace(scope=scope))
            self.assertEqual(async_cloud.freeze_bound(job), 512 << 20)
            item = async_cloud.Item(job.key, name, 1, i, async_cloud.filename(name, 1), 512 << 20,
                                    'a'*64, True, dict(attempt=folder.name, count=80, md5='c'*32))
            job.check(item)
            with self.assertRaises(ValueError):
                job.check(replace(item, size=item.size+1))
            with self.assertRaises(ValueError):
                async_cloud.freeze_bound(replace(job, key=reach_plan.LAUNCH))
        folder.mkdir()
        with patch.object(cadence_results, 'report', return_value=dict(games=69120)):
            stream_follow.terminal_reporter(folder)()
        self.assertEqual(json.loads((folder/'cadence.verified.json').read_bytes()), dict(games=69120))


if __name__ == '__main__':
    unittest.main()
