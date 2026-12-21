"""Study admission and peer input boundaries. No leases, models or sockets."""
from contextlib import chdir
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import baseline_plan
import group_plan
import input_delta
import lean_plan
import lean_results
import peer_follow
import peer_plan
import phase_weight_plan
import tiling_plan
import retire_rounds


class PeerAdmission(unittest.TestCase):
    def test_prepared_forecast_reaches_claim_only_with_run(self):
        import forecast_plan as plan
        follow = peer_follow.follow
        root, previous, proof = peer_follow.predecessor('forecast')
        for deploy in (False, True):
            with (self.subTest(run=deploy), TemporaryDirectory() as tmp, chdir(tmp),
                  patch.object(plan, 'PLAN', '1'*64), patch.object(plan, 'LAUNCH', '2'*64),
                  patch.object(follow, 'pinned'), patch.object(follow.d.lease, 'available', return_value=True),
                  patch.object(follow.d.v, 'watching', return_value=True),
                  patch.object(peer_follow, 'room', return_value=20_000_000_000),
                  patch.object(follow, 'wait_turn') as turn, patch.object(follow.d.queue, 'wait_for_idle'),
                  patch.object(peer_follow, 'admit', return_value=True),
                  patch.object(peer_follow, 'signed_off', return_value=True) as signed,
                  patch.object(follow, 'run', side_effect=InterruptedError) as run):
                receipt = Path('.neural/project/lease/lease.json').absolute()
                folder = plan.TARGET.resolve()/('attempt-'+'a'*32)
                after = root.resolve()/('attempt-'+'b'*32)
                for p in (receipt.parent, after):
                    p.mkdir(parents=True)
                receipt.write_text(json.dumps(dict(id=123, gpus=2, observed=True)))
                receipt.with_suffix('.project').touch()
                receipt.with_suffix('.idle').touch()
                (after/'selection.json').write_text(json.dumps(follow.selection(after, receipt, previous, 123)))

                def build(path, check=False, *, deals):
                    self.assertEqual(path, after)
                    self.assertTrue(deals)
                    self.assertFalse(folder.exists())
                    self.assertEqual(plan.TARGET.exists(), check)
                    if not check:
                        plan.TARGET.mkdir()
                    return dict(plan=plan.PLAN, launch=plan.LAUNCH, files=17, bytes=50)

                with patch.object(plan, 'build', side_effect=build) as builder:
                    args = ('forecast', folder, after, receipt, 123, Path('unused'))
                    if deploy:
                        with self.assertRaises(InterruptedError):
                            peer_follow.launch(*args, prepare=True, run=True)
                    else:
                        peer_follow.launch(*args, prepare=True)
                self.assertEqual(builder.call_count, 2)
                self.assertEqual(folder.exists(), deploy)
                self.assertEqual(turn.call_count, int(deploy))
                self.assertEqual(run.call_count, int(deploy))
                self.assertEqual(signed.call_count, 1+int(deploy))

    def test_prepare_requires_new_pinned_successor_and_matching_readback(self):
        from types import SimpleNamespace
        from unittest.mock import Mock, call
        with TemporaryDirectory() as tmp:
            plan = SimpleNamespace(TARGET=Path(tmp)/'successor', PLAN='p', LAUNCH='l')
            result = dict(plan='p', launch='l', files=4, bytes=16)
            build = Mock(return_value=result)
            args = (plan, build, Path(tmp)/'earlier', 'stride.verified.json', 'forecast')
            with patch.object(peer_follow, 'signed_off', return_value=False) as proof:
                with self.assertRaisesRegex(RuntimeError, 'Missing verified'):
                    peer_follow.prepare_successor(*args)
                build.assert_not_called()
                proof.return_value = True
                peer_follow.prepare_successor(*args)
                self.assertEqual(build.call_args_list, [call(deals=True), call(check=True, deals=True)])
                build.side_effect = [result, dict(result, bytes=17)]
                with self.assertRaisesRegex(RuntimeError, 'Changed prepared'):
                    peer_follow.prepare_successor(*args)
                build.reset_mock()
                plan.LAUNCH = None
                with self.assertRaisesRegex(RuntimeError, 'new sealed'):
                    peer_follow.prepare_successor(*args)
                plan.LAUNCH = 'l'
                plan.TARGET.mkdir()
                with self.assertRaisesRegex(RuntimeError, 'new sealed'):
                    peer_follow.prepare_successor(*args)
                build.assert_not_called()

    def test_prepare_rejects_retries_and_unrelated_groups_before_accessing_lease(self):
        paths = (Path('attempt'), Path('previous'), Path('lease'), 77, Path('unused'))
        for group, extra in [('group', {}), ('stride', dict(resume_wait=True)), ('forecast', dict(retry_preflight=True)),
                             ('relay', dict(retry_after_retirement=True))]:
            with self.subTest(group=group), self.assertRaisesRegex(RuntimeError, 'fresh continuation'):
                peer_follow.launch(group, *paths, prepare=True, **extra)

    def test_completed_retirement_retry_is_only_for_the_claimed_union_pair(self):
        paths = (Path('attempt'), Path('previous'), Path('lease'), 77, Path('unused'))
        for group, extra in [('encoder', {}), ('range', {}), ('union', dict(retry_preflight=True)),
                             ('union', dict(resume_wait=True))]:
            with self.subTest(group=group, extra=extra), self.assertRaisesRegex(RuntimeError, 'E606'):
                peer_follow.launch(group, *paths, retry_after_retirement=True, **extra)

    def test_resume_only_the_original_unclaimed_waiter(self):
        follow = peer_follow.follow
        root, previous, proof = peer_follow.predecessor('group')
        with (TemporaryDirectory() as tmp, chdir(tmp),
              patch.object(follow, 'pinned'), patch.object(follow.d.lease, 'available', return_value=True),
              patch.object(follow.d.v, 'watching', return_value=True),
              patch.object(group_plan, 'build', return_value=dict(launch=group_plan.LAUNCH)),
              patch.object(peer_follow, 'room', return_value=2_000_000_000),
              patch.object(follow, 'wait_turn') as turn, patch.object(follow.d.queue, 'wait_for_idle') as idle,
              patch.object(peer_follow, 'admit', return_value=True) as admit,
              patch.object(peer_follow, 'signed_off', return_value=True) as signed,
              patch.object(follow, 'run', side_effect=InterruptedError) as run):
            receipt = Path('.neural/project/lease/lease.json').absolute()
            folder = group_plan.TARGET.resolve()/('attempt-'+'a'*32)
            after = root.resolve()/('attempt-'+'b'*32)
            for p in (receipt.parent, folder, after):
                p.mkdir(parents=True)
            lease = dict(id=123, gpus=2, observed=True)
            receipt.write_text(json.dumps(lease))
            receipt.with_suffix('.project').touch()
            receipt.with_suffix('.idle').touch()
            prior = after/'selection.json'
            follow.d.lease._save_marker(prior, follow.selection(after, receipt, previous, 123))
            sequence = follow.sequence(folder, group_plan.LAUNCH, after, ())
            args = (folder, after, receipt, 123, Path('unused'))
            with follow._claim(folder):
                follow.pin_sequence(sequence, receipt, 123, write=True)
                peer_follow.launch('group', *args, resume_wait=True)
                with self.assertRaisesRegex(RuntimeError, 'Cannot claim'):
                    peer_follow.launch('group', *args, resume_wait=True, run=True)
            with self.assertRaises(RuntimeError):
                peer_follow.launch('group', *args, run=True)
            with self.assertRaises(RuntimeError):
                peer_follow.launch('phase', *args, resume_wait=True, run=True)
            for name in ('claimed.json', 'sequence.json', 'staging', 'outbox'):
                extra = folder/name
                extra.touch()
                with self.assertRaises(RuntimeError):
                    peer_follow.launch('group', *args, resume_wait=True, run=True)
                extra.unlink()
            for path in (prior, folder/'selection.json', receipt):
                raw = path.read_bytes()
                path.write_bytes(raw + b' ')
                with self.assertRaises(RuntimeError):
                    peer_follow.launch('group', *args, resume_wait=True, run=True)
                path.write_bytes(raw)
            run.assert_not_called()
            before = {p.name: (p.stat().st_ino, p.read_bytes()) for p in folder.iterdir()}
            with (patch.object(follow, 'pin_sequence', wraps=follow.pin_sequence) as pins,
                  self.assertRaises(InterruptedError)):
                peer_follow.launch('group', *args, resume_wait=True, run=True)
            self.assertEqual([c.kwargs['write'] for c in pins.call_args_list], [False, False])
            self.assertEqual(before, {p.name: (p.stat().st_ino, p.read_bytes()) for p in folder.iterdir()})
            turn.assert_called_once_with(folder, receipt, 123, after)
            idle.assert_called_once_with(receipt, folder.parent)
            admit.assert_called_once_with('group', receipt, lease)
            signed.assert_called_once_with('group', after, proof, recover_probe=False)
            run.assert_called_once_with(folder, receipt, group_plan.LAUNCH, 123, args[-1],
                                        after=after, quoted=True, retry_preflight=False, retire_window=previous)

    def test_both_grouped_terminals_required_before_next_launch(self):
        self._grouped_terminals('phase', group_plan, 'group')
        self._grouped_terminals('baseline', phase_weight_plan, 'phase')
        self._grouped_terminals('streams', baseline_plan, 'baseline')
        self._grouped_terminals('union', tiling_plan, 'tiling')

    def test_encoder_waits_for_verified_union_timing(self):
        import union_plan
        import union_report
        self.check_timing('encoder', 'union', union_plan, union_report)

    def test_range_requires_the_exact_verified_encoder_timing(self):
        import encoder_graph_plan
        import encoder_report
        self.check_timing('range', 'encoder', encoder_graph_plan, encoder_report)

    def test_range_can_republish_only_a_missing_complete_e631_report_after_grace(self):
        import encoder_report
        root, launch, name = peer_follow.predecessor('range')
        with TemporaryDirectory() as tmp, chdir(tmp), patch.object(encoder_report, 'report') as verify:
            prior = root.resolve()/('attempt-'+'c'*32)
            prior.mkdir(parents=True)
            proof = prior/name
            self.assertFalse(peer_follow.signed_off('range', prior, name))
            with self.assertRaisesRegex(RuntimeError, 'target'):
                peer_follow.signed_off('range', prior, 'other.json', recover_probe=True)
            verify.assert_not_called()
            verify.side_effect = ValueError('Invalid terminal receipts')
            with self.assertRaisesRegex(ValueError, 'receipts'):
                peer_follow.signed_off('range', prior, name, recover_probe=True)
            self.assertFalse(proof.exists())
            verify.side_effect = None
            a, b = encoder_report.JOBS
            report = dict(pins=dict(launch=launch), devices=[{}, {}], archives={a: 'a'*64})
            verify.return_value = report
            with self.assertRaisesRegex(RuntimeError, 'Incomplete encoder'):
                peer_follow.signed_off('range', prior, name, recover_probe=True)
            self.assertFalse(proof.exists())
            report['archives'][b] = 'b'*64
            verify.reset_mock()
            self.assertTrue(peer_follow.signed_off('range', prior, name, recover_probe=True))
            verify.assert_called_once_with(prior)
            peer_follow.save(proof, {'racing': True}, exclusive=True)
            self.assertEqual(json.loads(proof.read_bytes()), report)
            self.assertFalse(list(prior.glob('*.partial')))
            proof.write_bytes(b'{}')
            with self.assertRaisesRegex(RuntimeError, 'Changed encoder'):
                peer_follow.signed_off('range', prior, name, recover_probe=True)
            self.assertEqual(proof.read_bytes(), b'{}')

    def check_timing(self, group, prior_group, plan, report):
        root, launch, proof = peer_follow.predecessor(group)
        self.assertEqual((root, launch, proof), (plan.TARGET, plan.LAUNCH, prior_group+'.verified.json'))
        with TemporaryDirectory() as tmp, patch.object(report, 'report') as verify:
            prior = Path(tmp).resolve()
            self.assertFalse(peer_follow.signed_off(group, prior, proof))
            verify.assert_not_called()
            verify.return_value = dict(archives={'a': 'first', 'b': 'second'})
            (prior/proof).write_text(json.dumps(verify.return_value))
            self.assertTrue(peer_follow.signed_off(group, prior, proof))
            del verify.return_value['archives']['b']
            with self.assertRaisesRegex(RuntimeError, 'Changed '+prior_group):
                peer_follow.signed_off(group, prior, proof)

    def test_tiling_requires_both_verified_readout_records(self):
        import readout_plan
        import readout_report
        root, launch, proof = peer_follow.predecessor('tiling')
        self.assertEqual((root, launch, proof), (readout_plan.TARGET, readout_plan.LAUNCH, 'readout.verified.json'))
        with TemporaryDirectory() as tmp, patch.object(readout_report, 'report') as verify:
            prior = Path(tmp).resolve()
            self.assertFalse(peer_follow.signed_off('tiling', prior, proof))
            verify.assert_not_called()
            verify.return_value = dict(archives={'a': 'first', 'b': 'second'})
            (prior/proof).write_text(json.dumps(verify.return_value))
            self.assertTrue(peer_follow.signed_off('tiling', prior, proof))
            del verify.return_value['archives']['b']
            with self.assertRaisesRegex(RuntimeError, 'Changed readout'):
                peer_follow.signed_off('tiling', prior, proof)

    def test_readout_requires_the_exact_verified_stream_replay(self):
        import streams_plan
        import streams_report
        root, launch, proof = peer_follow.predecessor('readout')
        self.assertEqual((root, launch, proof), (streams_plan.TARGET, streams_plan.LAUNCH, 'streams.verified.json'))
        with TemporaryDirectory() as tmp, patch.object(streams_report, 'report') as verify:
            prior = Path(tmp).resolve()
            self.assertFalse(peer_follow.signed_off('readout', prior, proof, recover_probe=True))
            verify.assert_not_called()
            result = dict(pins=dict(launch=launch), archives={'streams-578-a': 'a', 'streams-578-b': 'b'},
                          devices=[dict(slot=0), dict(slot=1)])
            verify.return_value = result
            (prior/proof).write_text(json.dumps(result))
            self.assertTrue(peer_follow.signed_off('readout', prior, proof))
            verify.assert_called_once_with(prior)
            result['archives']['streams-578-b'] = 'other'
            with self.assertRaisesRegex(RuntimeError, 'Changed stream'):
                peer_follow.signed_off('readout', prior, proof)
            verify.side_effect = ValueError('Incomplete second device')
            with self.assertRaisesRegex(ValueError, 'Incomplete second device'):
                peer_follow.signed_off('readout', prior, proof)

    def _grouped_terminals(self, study, plan, name_prefix):
        root, launch, proof = peer_follow.predecessor(study)
        self.assertEqual((root, launch, proof), (plan.TARGET, plan.LAUNCH, name_prefix+'.verified.json'))
        with TemporaryDirectory() as tmp:
            attempt = Path(tmp).resolve()/root.name/'example'
            attempt.mkdir(parents=True)
            self.assertFalse(peer_follow.signed_off(study, attempt, proof))
            log = [f'dual plan {root.name} {launch}', 'attempt example']
            devices = []
            for slot, name in enumerate((name_prefix+'-a', name_prefix+'-b')):
                archive = attempt/(name+'.tar.gz')
                archive.write_bytes(name.encode())
                sha = peer_follow.follow.d.digest(archive)
                log.extend([f'device {slot} {name}', f'{name} completed 10 80 {sha} verified'])
                devices.append(dict(job=name, archive=sha,
                                    training={lane: dict(updates=40, games=17280) for lane in ('lane0', 'lane1')}))
            report = dict(games_per_arm={'16': 6912, '40': 17280}, devices=devices)
            (attempt/proof).write_text(json.dumps(report))
            campaign = attempt/'campaign.log'
            campaign.write_text('\n'.join(log[:-1]))
            with self.assertRaisesRegex(ValueError, 'Missing terminal receipts'):
                peer_follow.signed_off(study, attempt, proof)
            campaign.write_text('\n'.join(log))
            self.assertTrue(peer_follow.signed_off(study, attempt, proof))
            devices[0]['training']['lane1']['updates'] -= 1
            (attempt/proof).write_text(json.dumps(report))
            with self.assertRaises(RuntimeError):
                peer_follow.signed_off(study, attempt, proof)
            devices[0]['training']['lane1']['updates'] += 1
            (attempt/proof).write_text(json.dumps(report))
            archive.write_bytes(b'changed')
            with self.assertRaises(RuntimeError):
                peer_follow.signed_off(study, attempt, proof)

    def test_recover_missing_result_only_after_verified_reattachment(self):
        import menu_cost_results
        import menu_cost_plan
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()/'cloud-cost-e803'
            attempt = root/'example'
            attempt.mkdir(parents=True)
            proof = 'cost.verified.json'
            log = [f'dual plan {root.name} {menu_cost_plan.LAUNCH}', 'attempt example']
            devices = []
            for slot, name in enumerate(menu_cost_plan.SEEDS):
                archive = attempt/(name+'.tar.gz')
                archive.write_bytes(name.encode())
                sha = peer_follow.follow.d.digest(archive)
                log.extend([f'device {slot} {name}', f'{name} completed 10 80 {sha} verified'])
                devices.append(dict(job=name, archive=sha,
                                    training={lane: dict(updates=40, games=17280) for lane in ('lane0', 'lane1')}))
            (attempt/'campaign.log').write_text('\n'.join(log))
            report = dict(games_per_arm={'16': 6912, '40': 17280}, devices=devices)
            with (patch.object(menu_cost_plan, 'TARGET', root),
                  patch.object(menu_cost_results, 'report', return_value=report) as rebuild):
                self.assertFalse(peer_follow.signed_off('interaction', attempt, proof))
                self.assertTrue(peer_follow.signed_off('interaction', attempt, proof, recover_probe=True))
                self.assertTrue(peer_follow.signed_off('interaction', attempt, proof, recover_probe=True))
                rebuild.assert_called_once_with(attempt)
                self.assertEqual(json.loads((attempt/proof).read_bytes()), report)
                archive.write_bytes(b'changed')
                with self.assertRaises(RuntimeError):
                    peer_follow.signed_off('interaction', attempt, proof, recover_probe=True)

    def test_grouped_forks_validate_sparse_snapshots(self):
        import window_archive
        a, b = group_plan.jobs()
        phase = phase_weight_plan.jobs()[0]
        baseline = baseline_plan.jobs()[0]
        for job, driver in [(a, 'queue_group.py'), (phase, 'queue_phase.py'), (baseline, 'queue_baseline.py'),
                            (tiling_plan.jobs()[0], 'queue_tiling.py')]:
            self.assertEqual(cloud_queue.harness_for(job), driver)
            with patch.object(window_archive, 'validate', return_value={'count': 80}) as verify:
                self.assertEqual(cloud_queue.window_manifest(Path('snapshot'), job, True)[0], 80)
                verify.assert_called_once_with(Path('snapshot'), job, terminal=True)
            altered = job['args'].copy()
            altered[5] = b['args'][5]
            with self.assertRaises(ValueError):
                cloud_queue.harness_for(dict(job, args=altered))

    def test_range_payload_binds_both_jobs_and_the_deployed_simulator(self):
        import range_plan
        import span_plan
        jobs = range_plan.jobs()
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            payload = root/'inputs.tar.gz'
            payload.write_bytes(b'fixture')
            plan = dict(version=1, image=cloud_queue.IMAGE, inputs=cloud_queue.digest(payload))
            (root/'lanes.json').write_text(json.dumps([[j['name']] for j in jobs]))

            def route(pair):
                (root/'jobs.json').write_text(json.dumps(dict(plan, jobs=pair)))
                return peer_follow.follow.d.plan(root)[2]

            workers = tuple(f.name for f in route(jobs)[2:])
            self.assertEqual(workers, (*span_plan.WORKERS[:2], 'queue_range.py', *span_plan.WORKERS[2:]))
            self.assertEqual(workers, range_plan.WORKERS)
            a, b = jobs
            for index, replacement in [(3, '40'), (5, a['args'][5]), (9, span_plan.EXE)]:
                args = b['args'].copy()
                args[index] = replacement
                with self.subTest(index=index), self.assertRaisesRegex(ValueError, 'E712'):
                    route([a, dict(b, args=args)])
            with self.assertRaisesRegex(ValueError, 'E712'):
                route([a, span_plan.jobs()[1]])
            with self.assertRaisesRegex(ValueError, 'E712'):
                route(jobs[::-1])

    def test_actor_study_uses_its_own_worker_and_shared_panels(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            payload = root/'inputs.tar.gz'
            payload.write_bytes(b'fixture')
            jobs = phase_weight_plan.jobs()
            plan = dict(version=1, image=cloud_queue.IMAGE, inputs=cloud_queue.digest(payload), jobs=jobs)
            (root/'jobs.json').write_text(json.dumps(plan))
            (root/'lanes.json').write_text(json.dumps([[j['name']] for j in jobs]))
            _, _, files = peer_follow.follow.d.plan(root)
            workers = tuple(f.name for f in files[2:])
            self.assertEqual(workers, phase_weight_plan.WORKERS)
            self.assertEqual(workers[2:4], ('queue_phase.py', 'group_panels.py'))
            self.assertNotIn('queue_group.py', workers)
            jobs[1]['args'][-1] = group_plan.EXE
            (root/'jobs.json').write_text(json.dumps(plan))
            with self.assertRaisesRegex(ValueError, 'E552'):
                peer_follow.follow.d.plan(root)

    def test_warm_parent_is_named_per_pair_and_past_is_reserved(self):
        for group in ('ab', 'cd'):
            spec = peer_plan.study(group)
            self.assertEqual(retire_rounds.window_reader(spec.TARGET.name).protocol().launch, spec.LAUNCH)
            a, b = peer_plan.jobs(spec)
            self.assertEqual(cloud_queue.harness_for(a), 'queue_peer.py')
            for i, value in ((5, b['args'][5]), (7, a['args'][5])):
                altered = a['args'].copy()
                altered[i] = value
                with self.assertRaises(ValueError):
                    cloud_queue.harness_for(dict(a, args=altered))

    def test_delta_only_permits_the_four_peer_files(self):
        for i in range(4):
            name = f'.neural/peers-e538/peer-{i}.pt'
            self.assertEqual(input_delta._member(name, 8, 'bun').name, name)
        for suffix in ('peer-4.pt', 'peer-00.pt', 'peer-0.json', 'past.pt', '../peer-1.pt', 'other/peer-0.pt'):
            with self.assertRaises(ValueError):
                input_delta._member('.neural/peers-e538/'+suffix, 8, 'bun')

    def test_unrelated_probe_can_fail_numerically_but_must_finish(self):
        with TemporaryDirectory() as tmp, patch.object(lean_results, 'report') as reader:
            earlier = Path(tmp).resolve()
            reader.return_value = dict(pins={'launch': lean_plan.LAUNCH}, devices=[{}, {}], exact=False)
            self.assertFalse(peer_follow.signed_off('ab', earlier, 'lean.verified.json'))
            reader.assert_not_called()
            self.assertTrue(peer_follow.signed_off('ab', earlier, 'lean.verified.json', recover_probe=True))
            reader.return_value['devices'].pop()
            with self.assertRaises(RuntimeError):
                peer_follow.signed_off('ab', earlier, 'lean.verified.json', recover_probe=True)
            self.assertFalse(peer_follow.signed_off('cd', earlier, 'peer.verified.json', recover_probe=True))

    def test_no_second_pair_before_both_first_jobs_are_verified(self):
        with TemporaryDirectory() as tmp:
            earlier = Path(tmp).resolve()
            _, key, filename = peer_follow.predecessor('cd')
            self.assertEqual(key, peer_plan.study('ab').LAUNCH)
            proof = dict(devices=[{'job': 'peer-a'}, {'job': 'peer-b'}], balanced=False,
                         games_per_arm={'40': 34560})
            (earlier/filename).write_text(json.dumps(proof))
            self.assertTrue(peer_follow.signed_off('cd', earlier, filename))
            proof['devices'].pop()
            (earlier/filename).write_text(json.dumps(proof))
            with self.assertRaises(RuntimeError):
                peer_follow.signed_off('cd', earlier, filename)

    def test_long_run_has_distinct_predecessor_and_budget_check(self):
        expected, launch, proof = peer_follow.predecessor('span')
        cd = peer_plan.study('cd')
        self.assertEqual((expected, launch), (cd.TARGET, cd.LAUNCH))
        with TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            (folder/proof).write_text(json.dumps(dict(
                devices=[{'job': name} for name in cd.SEEDS], balanced=False, games_per_arm={'40': 34560})))
            self.assertTrue(peer_follow.signed_off('span', folder, proof))
            with self.assertRaises(RuntimeError):
                peer_follow.signed_off('cd', folder, proof)
        vast = peer_follow.follow.d.v
        receipt = Path('.neural/project/attempt/lease.json')
        lease = dict(hourly_limit=1.)
        with (patch.object(peer_follow.time, 'time', return_value=1000),
              patch.object(vast, 'project_deadline', return_value=9000),
              patch.object(vast, 'day_reservation') as budget,
              patch.object(peer_follow, 'room', return_value=8_499_999_999) as room):
            self.assertFalse(peer_follow.admit('span', receipt, lease))
            budget.assert_not_called()
            room.return_value += 1
            self.assertTrue(peer_follow.admit('span', receipt, lease))
            budget.assert_called_once_with(Path('.neural'), 1000, 300, 1., gpus=2)
            budget.side_effect = RuntimeError('exhausted')
            with self.assertRaisesRegex(RuntimeError, 'exhausted'):
                peer_follow.admit('span', receipt, lease)

    def test_range_checks_traffic_lease_and_the_five_hour_budget(self):
        vast = peer_follow.follow.d.v
        receipt = Path('.neural/project/attempt/lease.json')
        lease = dict(hourly_limit=1.)
        with (patch.object(peer_follow.time, 'time', return_value=1000),
              patch.object(vast, 'project_deadline', return_value=9000) as deadline,
              patch.object(vast, 'day_reservation') as budget,
              patch.object(peer_follow, 'room', return_value=9_999_999_999) as room):
            self.assertFalse(peer_follow.admit('range', receipt, lease))
            room.return_value += 1
            deadline.return_value = 4900
            self.assertFalse(peer_follow.admit('range', receipt, lease))
            budget.assert_not_called()
            deadline.return_value += 1
            self.assertTrue(peer_follow.admit('range', receipt, lease))
            budget.assert_called_once_with(Path('.neural'), 1000, 300, 1., gpus=2)
            budget.side_effect = RuntimeError('exhausted')
            with self.assertRaisesRegex(RuntimeError, 'exhausted'):
                peer_follow.admit('range', receipt, lease)


if __name__ == '__main__':
    unittest.main()
