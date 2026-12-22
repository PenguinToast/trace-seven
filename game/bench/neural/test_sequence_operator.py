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
import sequence_follow as handoff
import sequence_plan as plan
import sequence_results
import stream_follow
import stream_space
from test_credit_route import package


class SequenceOperator(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))

    def test_successful_or_unverified_memory_pilot_blocks_order_trial(self):
        pilot = handoff.stitch_results.plan.TARGET.absolute()/handoff.PILOT
        pilot.mkdir(parents=True)
        (pilot/'selection.json').write_text('original')
        self.enterContext(patch.object(handoff, 'PILOT_SELECTION', stream_follow.d.digest(pilot/'selection.json')))
        proof = pilot/'stitch.verified.json'
        result = dict(replication=dict(passes=False))
        self.enterContext(patch.object(handoff.stitch_results, 'report', return_value=result))
        proof.write_text(json.dumps(result))
        handoff.decision()
        result['replication']['passes'] = True
        with self.assertRaisesRegex(ValueError, 'evidence'):
            handoff.decision()
        proof.write_text(json.dumps(result))
        with self.assertRaisesRegex(ValueError, 'Replicate Stitch'):
            handoff.decision()
        (pilot/'selection.json').write_text('different')
        with self.assertRaisesRegex(ValueError, 'comparison'):
            handoff.decision()

    def test_each_lower_rate_reach_optimizer_seeds_one_shared_and_one_probe_arm(self):
        route = circuit_delta.FORKS[plan.TARGET.name]
        launch, _, sources = circuit_delta._route(False, False, route)
        self.assertEqual(launch, reach_plan.LAUNCH)
        self.assertEqual(set(sources), set(dict(plan.paths()).values()))
        self.assertIs(group_clock.pilot(plan.TARGET.name), plan.adapter)
        self.assertEqual(plan.TREATMENT, {'sequence-a': 1, 'sequence-b': 0})
        self.assertEqual(plan.SEEDS, {'sequence-a': (1873, 1873), 'sequence-b': (1879, 1879)})
        for i, job in enumerate(plan.jobs()):
            args, name = job['args'], job['name']
            self.assertEqual(sources[args[5]], f'{circuit_delta.directory(i, launch)}/.neural/'
                                              f'reach-{name[-1]}/lane{i}/0239.pt')
            self.assertEqual(plan.parents.STREAMS[name][:2], ('reach-'+name[-1], i))
            self.assertEqual([plan.adapter.rate(name, slot) for slot in (0, 1)], [3e-6, 3e-6])
            self.assertEqual(cloud_queue.harness_for(job), 'queue_sequence.py')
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
        self.assertIs(retire_rounds.window_reader(root.name), sequence_results)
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
        with patch.object(sequence_results, 'report', return_value=dict(games=69120)):
            stream_follow.terminal_reporter(folder)()
        self.assertEqual(json.loads((folder/'sequence.verified.json').read_bytes()), dict(games=69120))


if __name__ == '__main__':
    unittest.main()
