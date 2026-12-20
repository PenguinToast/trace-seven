"""E803. Check crossover composition and admission of both training children."""
from contextlib import nullcontext
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import balance_plan
import cloud_queue
import dual_queue
import early_duplex
import heads_replicates
import menu_cost_plan as plan
import interaction_plan
import peer_follow
import queue_menu_cost as worker
import retire_inputs
import retire_rounds
from test_menu_cost_results import sample


class MenuCostPlan(unittest.TestCase):
    def test_crossed_pairs_keep_distinct_workloads_and_authenticated_starting_points(self):
        a, b = plan.jobs()
        self.assertEqual((a['name'], b['name']), ('cost-a', 'cost-b'))
        self.assertNotEqual(plan.PARENTS['cost-a'], plan.PARENTS['cost-b'])
        self.assertEqual(len(set(plan.WORKLOADS.values())), 2)
        for item in (a, b):
            name, args = item['name'], item['args']
            self.assertEqual(plan.WORKLOADS[name+'-0'], plan.WORKLOADS[name+'-1'])
            self.assertEqual(worker.job([*args, '--smoke']), item)
            for i, replacement in ((1, '.neural/other'), (5, '.neural/other.pt'), (9, '.neural/other-sim')):
                wrong = args.copy()
                wrong[i] = replacement
                with self.assertRaises(ValueError):
                    worker.job(wrong)

    def test_route_keeps_the_two_jobs_and_their_crossover_module_together(self):
        for package, crossover in [(plan, 'readback_crossover.py'), (interaction_plan, 'handoff_crossover.py')]:
            with self.subTest(study=package.TARGET.name):
                self._route(package, crossover)

    def _route(self, plan, crossover):
        jobs = plan.jobs()
        lanes = [[j['name']] for j in jobs]
        with TemporaryDirectory() as tmp:
            root = Path(tmp)/plan.TARGET.name
            root.mkdir()
            (root/'inputs.tar.gz').write_bytes(b'fixture')
            package = dict(version=1, image=cloud_queue.IMAGE, inputs=cloud_queue.digest(root/'inputs.tar.gz'))

            def route(request, assignment=lanes):
                (root/'lanes.json').write_text(json.dumps(assignment))
                (root/'jobs.json').write_text(json.dumps(dict(package, jobs=request)))
                return tuple(p.name for p in dual_queue.plan(root)[2][2:])

            self.assertEqual(route(jobs), plan.WORKERS)
            self.assertIn('early_duplex.py', plan.WORKERS)
            self.assertIn(crossover, plan.WORKERS)
            for other in (jobs[:1], jobs[::-1], [jobs[0], plan.original.jobs()[1]]):
                with self.assertRaises(ValueError):
                    route(other)
            with self.assertRaises(ValueError):
                route(jobs, lanes[::-1])

    def test_archive_reader_admits_the_two_job_names_on_each_crossover(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp).resolve()/'test.tar.gz'
            for job in plan.jobs() + interaction_plan.jobs():
                with tarfile.open(path, 'w:gz', format=tarfile.GNU_FORMAT) as archive:
                    for key in (job['outputs'][0]+'/lane0.log', 'reports/'+job['name']+'.log'):
                        entry = tarfile.TarInfo(key)
                        entry.size = 1
                        archive.addfile(entry, BytesIO(b'x'))
                digest = cloud_queue.digest(path)
                read = heads_replicates.read_archive
                files, _ = read(path, job, digest, curve=True, extended=True)
                self.assertEqual(files, {'lane0.log': b'x'})
                with self.assertRaisesRegex(ValueError, 'Unexpected curve archive'):
                    read(path, dict(job, name='cost-c'), digest, curve=True, extended=True)
                with self.assertRaises(ValueError):
                    read(path, job, 'a'*64, curve=True, extended=True)

    def test_retirement_selects_only_the_two_original_parent_inputs(self):
        jobs = plan.jobs()
        lanes = [[j['name']] for j in jobs]
        parents = {j['args'][5]: plan.PARENTS[j['name']] for j in jobs}
        files = parents | {'.neural/cost-a/lane0/0000.pt': 'a'*64}
        select = retire_inputs._training_inputs
        self.assertEqual(select(plan.TARGET, plan.LAUNCH, jobs, lanes, files), parents)
        self.assertEqual(retire_rounds.window_reader(plan.TARGET.name).__name__, 'menu_cost_results')
        for launch, order, inputs in [(balance_plan.LAUNCH, lanes, files), (plan.LAUNCH, lanes[::-1], files),
                                      (plan.LAUNCH, lanes, files | {jobs[0]['args'][5]: 'a'*64})]:
            with self.assertRaises(ValueError):
                select(plan.TARGET, launch, jobs, order, inputs)

    def test_cost_handoff_requires_both_complete_balance_archives(self):
        root, launch, proof = peer_follow.predecessor('cost')
        self.assertEqual((root, launch, proof),
                         (balance_plan.TARGET, balance_plan.LAUNCH, 'balance.verified.json'))
        with TemporaryDirectory() as tmp:
            test = Path(tmp).resolve()/root.name
            attempt = test/'attempt-qa'
            attempt.mkdir(parents=True)
            lines = [f'dual plan {root.name} {launch}', 'attempt '+attempt.name]
            devices = []
            for job in balance_plan.SEEDS:
                archive = attempt/(job+'.tar.gz')
                archive.write_bytes(job.encode())
                pin = cloud_queue.digest(archive)
                lines.append(f'{job} completed 4 80 {pin} 1234')
                training = {k: dict(updates=40, games=17280) for k in ('lane0', 'lane1')}
                devices.append(dict(job=job, archive=pin, training=training))
            (attempt/'campaign.log').write_text('\n'.join(lines))
            receipt = dict(games_per_arm={'16': 6912, '40': 17280}, devices=devices)
            with patch.object(balance_plan, 'TARGET', test):
                self.assertFalse(peer_follow.signed_off('cost', attempt, proof))
                (attempt/proof).write_text(json.dumps(receipt))
                self.assertTrue(peer_follow.signed_off('cost', attempt, proof))
                archive.write_bytes(b'different')
                with self.assertRaises(RuntimeError):
                    peer_follow.signed_off('cost', attempt, proof)

    def test_child_rejects_invalid_opening_before_publishing_its_receipt(self):
        for device, name in enumerate(plan.SEEDS):
            files = sample(device)
            with TemporaryDirectory() as tmp:
                root = Path(tmp)/name
                (root/'lane0').mkdir(parents=True)
                (root/'lane1').mkdir()
                (root/'run.json').write_text(json.dumps(dict(smoke=False)))

                def emit(folder, slot):
                    key = f'lane{slot}/0000.ready.json'
                    worker.queue.receipt(folder/key, json.loads(files[key]))

                with (patch.object(worker.warm, 'child', emit),
                      patch.object(early_duplex, 'install', nullcontext)):
                    worker.child(root, 0)
                    key = 'lane1/0000.ready.json'
                    original = files[key]
                    wrong_ppo = 'a'*64 if device == 0 else 'b'*64
                    for field, value in [('rollout_sha256', 'd'*64), ('behavior_sha256', wrong_ppo)]:
                        row = json.loads(original)
                        row['log'][0][field] = value
                        files[key] = json.dumps(row)
                        with self.assertRaises(ValueError):
                            worker.child(root, 1)
                        self.assertFalse((root/key).exists())
                    files[key] = original
                    worker.child(root, 1)
                    self.assertEqual(worker.queue.read(root/key), json.loads(original))

    @unittest.skipUnless((plan.original.TARGET/'inputs.tar.gz').is_file(), 'Requires the sealed E763 source')
    def test_frozen_overlay_only_pins_primary_and_records_order_on_recovery(self):
        with TemporaryDirectory() as tmp, tarfile.open(plan.original.TARGET/'inputs.tar.gz') as archive:
            root = Path(tmp)
            for name in ('native.py', 'arena.py', 'warm_rate.py', 'paired_actor.py'):
                raw = archive.extractfile(plan.PREFIX+name).read()
                (root/name).write_bytes(raw)
            self.assertEqual(plan.digest((root/'paired_actor.py').read_bytes()), plan.SCRIPTS['paired_actor.py'])
            changes = plan.changed_scripts(root)
            for name, data in changes.items():
                self.assertEqual(plan.digest(data), plan.SCRIPTS[name])
            text = changes['native.py'].decode()
            primary, repair = text.split('def replay(ids, tag, stream):')
            self.assertIn('pinned_readback=primary_pinned', primary)
            self.assertIn('pinned_readback=pinned_readback', repair)
            self.assertEqual([s.count('record_order=True') for s in (primary, repair)], [1, 1])
            self.assertLess(repair.index('audit.finish('), repair.index('receipt = adjust('))
            self.assertLess(repair.index('receipt = adjust('), repair.index('del prepared, trajectories'))
            self.assertLess(repair.index('behavior.hexdigest() != readback_behavior'), repair.index('Resident('))
            (root/'arena.py').write_bytes(b'changed')
            with self.assertRaises(ValueError):
                plan.changed_scripts(root)


if __name__ == '__main__':
    unittest.main()
