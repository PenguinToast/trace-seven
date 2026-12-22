"""Exercise closed campaign retention with injected in-memory R2 and two temporary attempts only."""
from datetime import datetime, timedelta, timezone
from hashlib import md5
from io import BytesIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_archive import CheckpointArchive
import closed_generations as closed
from closed_generations import space, _hash, _encode, _claim, QueueArchive


class Missing(Exception):
    def __init__(self, status):
        self.response = dict(Error=dict(Code=str(status)), ResponseMetadata=dict(HTTPStatusCode=status))


class Store:
    def __init__(self):
        self.data, self.modified, self.actions = {}, {}, []
        self.status = 404
        self.retain = None
        self.race = None

    def put(self, key, raw):
        self.data[key] = raw
        self.modified[key] = datetime(2026, 12, 20, 11, 54, 32, 810319, tzinfo=timezone.utc)
        return self.tag(key)

    def tag(self, key):
        return '"'+md5(self.data[key], usedforsecurity=False).hexdigest()+'"'

    def list_objects_v2(self, *, Bucket, Prefix, MaxKeys):
        assert Bucket == closed.BUCKET and Prefix.endswith('/') and MaxKeys >= 6
        rows = [dict(Key=k, LastModified=self.modified[k], ETag=self.tag(k).strip('"'), Size=len(v))
                for k, v in self.data.items() if k.startswith(Prefix)]
        return dict(IsTruncated=False, KeyCount=len(rows), Contents=rows)

    def head_object(self, *, Bucket, Key):
        assert Bucket == closed.BUCKET
        if Key not in self.data:
            self.actions.append(('missing', Key))
            raise Missing(self.status)
        return dict(LastModified=self.modified[Key].replace(microsecond=0),
                    ETag=self.tag(Key), ContentLength=len(self.data[Key]))

    def get_object(self, *, Bucket, Key):
        assert Bucket == closed.BUCKET and '/complete/' in Key
        self.actions.append(('marker', Key))
        return dict(Body=BytesIO(self.data[Key]))

    def delete_object(self, *, Bucket, Key, IfMatch):
        assert Bucket == closed.BUCKET
        if self.race:
            self.race(self, Key)
        if self.tag(Key) != IfMatch:
            raise Missing(412)
        self.actions.append(('delete', Key))
        if self.retain != Key:
            del self.data[Key]
        return dict(ResponseMetadata=dict(HTTPStatusCode=204))


class Closed(unittest.TestCase):
    run_name = 'cloud-credit-e991'

    def setUp(self):
        spec = closed._scope(self.run_name)
        reader = spec.reader
        self.spec = spec
        short = spec.updates == 80
        import mixed_follow
        import reach_follow
        import stitch_follow
        import ascent_follow
        import sequence_follow
        import unroll_follow
        import cadence_follow
        import after_cadence
        import after_unroll
        import traverse_parents
        import fork_assignment
        import after_outlook
        earlier, following = {
            'cloud-credit-e991': ((space, 'CREDIT_SELECTION'), (space, 'ANCHOR_SELECTION')),
            'cloud-anchor-e1010': ((space, 'ANCHOR_SELECTION'), (closed, 'CACHE_SELECTION')),
            'cloud-cache-e1027': ((closed, 'CACHE_SELECTION'), (space, 'CONTEXT_SELECTION')),
            'cloud-context-e1047': ((space, 'CONTEXT_SELECTION'), (closed, 'PLACEMENT_SELECTION')),
            'cloud-placement-e1056': ((closed, 'PLACEMENT_SELECTION'), (closed, 'SWEEP_SELECTION')),
            'cloud-sweep-e1100': ((closed, 'SWEEP_SELECTION'), (space, 'AGE_SELECTION')),
            'cloud-age-e1115': ((space, 'AGE_SELECTION'), (space, 'SUSTAIN_SELECTION')),
            'cloud-sustain-e1148': ((space, 'SUSTAIN_SELECTION'), (space, 'LAG_SELECTION')),
            'cloud-lag-e1165': ((space, 'LAG_SELECTION'), (space, 'ROUTE_SELECTION')),
            'cloud-grow-e1201': ((mixed_follow, 'SELECTION'), (reach_follow, 'SELECTION')),
            'cloud-reach-e1239': ((stitch_follow, 'SELECTION'), (ascent_follow, 'SELECTION')),
            'cloud-stitch-e1259': ((ascent_follow, 'SELECTION'), (sequence_follow, 'SELECTION')),
            'cloud-ascent-e1268': ((sequence_follow, 'SELECTION'), (unroll_follow, 'SELECTION')),
            'cloud-sequence-e1276': ((cadence_follow, 'SELECTION'), (after_cadence, 'SELECTION')),
            'cloud-cadence-e1304': ((after_cadence, 'SELECTION'), (after_unroll, 'SELECTION')),
            'cloud-unroll-e1278': ((after_unroll, 'SELECTION'), (traverse_parents, 'SELECTION')),
            'cloud-summit-e1293': ((traverse_parents, 'SELECTION'), (after_outlook, 'SELECTION')),
            'cloud-outlook-e1351': ((after_outlook, 'SELECTION'), (fork_assignment, 'SELECTION')),
            'cloud-traverse-e1343': ((fork_assignment, 'SELECTION'), (closed, 'FIRST_WAVE_SELECTION')),
        }[self.run_name]
        if spec.run == space.TRAVERSE:
            # The deployed planning course is a fresh namespace on every call.
            import fork_plan
            self.enterContext(patch.object(fork_plan, 'course', return_value=spec.following))
        tmp = Path(self.enterContext(TemporaryDirectory())).resolve()
        # These plans pin their relative paths. Validate the real protocol
        # before redirecting the fake storage into the temporary directory.
        if spec.run in (space.SEQUENCE, space.CADENCE, space.OUTLOOK):
            self.enterContext(patch.object(reader, 'protocol', return_value=reader.protocol()))
        for plan in (reader.plan, spec.following):
            self.enterContext(patch.object(plan, 'TARGET', tmp/plan.TARGET.name))
        self.attempt = a = reader.plan.TARGET.absolute()/spec.attempt
        self.next = successor = spec.following.TARGET.absolute()/spec.successor
        (a/'outbox').mkdir(parents=True)
        successor.mkdir(parents=True)
        (a/'uploads.lock').touch()
        (a/'outbox'/'uploads.lock').touch()
        prior = {}
        for folder, plan, key in ((a, reader.plan, earlier),
                                  (successor, spec.following, following)):
            identity = dict(attempt=folder.name, project=folder.parent.name, plan=plan.LAUNCH, lease='a'*64)
            selector = _encode(dict(identity, after=prior))
            self.enterContext(patch.object(*key, _hash(selector)))
            (folder/'selection.json').write_bytes(selector)
            (folder/'claimed.json').write_bytes(_encode(dict(scope=None, lease=dict(
                id=space.shared_failed.INSTANCE, gpus=2))))
            (folder/'deployed.json').write_bytes(_encode(dict(
                key=plan.LAUNCH, devices=['left', 'right'], attempt=folder.name)))
            prior = dict(identity, sha256=_hash(selector))
        self.storage = s = Store()
        self.store = CheckpointArchive(s, closed.BUCKET, 'checkpoints', spec.run, 'scratch')
        self.retire, self.keep = set(), set()
        devices = []
        self.journal = []
        lines = [f'dual plan {spec.run} {reader.plan.LAUNCH}', 'attempt '+str(a)]
        for slot, job in enumerate(spec.jobs):
            archive = QueueArchive(self.store, job, reader.plan.LAUNCH)
            end = spec.terminal(job)
            for step in range(1, end+1):
                done = step == end
                raw = f'{job} gen {step}'.encode()
                count = min(step*(16 if short else 24), spec.updates)
                item = dict(plan=reader.plan.LAUNCH, job=job, step=step, slot=slot, name=closed.filename(job, step),
                            digest=_hash(raw), size=len(raw), terminal=done, metadata=dict(
                                count=count, attempt=a.name, md5=md5(raw, usedforsecurity=False).hexdigest()))
                record = dict(step=step, complete=done, sha256=_hash(raw))
                self.journal.append(dict(item=item, record=record))
                verb = 'completed' if done else 'backed up'
                lines.append(f'{job} {verb} {step} {count} {_hash(raw)} {int(1e9)+step}.75')
                if step < end-2:
                    continue
                marker, payload = archive._key(step), archive._payload(record)
                etag = s.put(payload, raw)
                s.put(marker, _encode(dict(archive.scope, **record, etag=etag, size=len(raw))))
                (self.keep if done else self.retire).update([payload, marker])
            (a/(job+'.tar.gz')).write_bytes(raw)
            row = dict(slot=slot, job=job, archive=_hash(raw))
            if short:
                row.update(totals=dict(games=34560))
            else:
                row.update(games=207360)
            row.update(training={f'lane{i}': dict(games=spec.updates//2*432) for i in (0, 1)})
            devices.append(row)
        self.persist()
        (a/'campaign.log').write_text('\n'.join(lines)+'\n')
        report = dict(games=864*spec.updates, devices=devices)
        self.verify = self.enterContext(patch.object(reader, 'report', return_value=report))
        self.report = _hash(_encode(report))
        self.proof = a/(spec.jobs[0].removesuffix('-a')+'.verified.json')
        self.proof.write_bytes(_encode(report))

    def persist(self):
        path = self.attempt/'outbox'/'uploads.json'
        path.write_bytes(_encode(dict(version=1, rows=self.journal, sha256=_hash(_encode(self.journal)))))

    def preview(self):
        return closed.preview(self.store, self.attempt, self.report)

    def apply(self, pin):
        return closed.apply(self.store, self.attempt, self.report, pin)

    def test_cold_preview_then_locked_apply_preserves_complete_pairs(self):
        before = self.preview()
        self.assertEqual(len(before['objects']), 12)
        self.assertEqual({k for event, k in self.storage.actions if event == 'delete'}, set())
        self.assertTrue(all('.810319' in o['list_time'] for o in before['objects'].values()))
        expected = sum(len(self.storage.data[k]) for k in self.retire)
        result = self.apply(before['sha256'])
        self.assertEqual(self.verify.call_count, 2)
        self.verify.assert_called_with(self.attempt)
        self.assertEqual(result['bytes'], expected)
        self.assertEqual(set(result['retired']), self.retire)
        self.assertEqual(set(result['retained']), self.keep)
        self.assertEqual(set(self.storage.data), self.keep)
        actions = self.storage.actions
        deleted = [key for event, key in actions if event == 'delete']
        self.assertEqual(len(deleted), 8)
        self.assertTrue(all('/data/' in k for k in deleted[:4]))
        self.assertEqual({k for event, k in actions if event == 'missing'}, self.retire)
        self.assertEqual({k for event, k in actions[-2:] if event == 'marker'},
                         {k for k in self.keep if '/complete/' in k})
        with self.assertRaises(KeyError):
            self.apply(before['sha256'])

    def test_refuse_other_scope_unreviewed_manifest_and_subsecond_drift(self):
        pin = self.preview()['sha256']
        for attr, value in [('lane','imitation'), ('bucket','elsewhere'), ('root','other/scratch/v1/')]:
            with patch.object(self.store, attr, value), self.assertRaisesRegex(ValueError, 'scope'):
                self.apply(pin)
        with self.assertRaisesRegex(ValueError, 'scope'):
            closed.apply(self.store, self.next, self.report, pin)
        with self.assertRaisesRegex(ValueError, 'Changed preview'):
            self.apply('0'*64)
        self.storage.modified[min(self.retire)] += timedelta(microseconds=1)
        with self.assertRaisesRegex(ValueError, 'Changed preview'):
            self.apply(pin)
        self.assertEqual(len(self.storage.data), 12)

    def test_report_handoff_publication_and_terminal_bytes_must_match(self):
        pin = self.preview()['sha256']
        for path in (self.proof, self.next/'selection.json',
                     self.next/'claimed.json', self.next/'deployed.json',
                     self.attempt/(self.spec.jobs[1]+'.tar.gz'), self.attempt/'campaign.log'):
            raw = path.read_bytes()
            path.write_bytes(b'{}')
            with self.subTest(path=path), self.assertRaises(ValueError):
                self.apply(pin)
            path.write_bytes(raw)
        for folder in (self.attempt, self.attempt/'outbox'):
            with _claim(folder), self.assertRaisesRegex(RuntimeError, 'Cannot claim'):
                self.apply(pin)
        self.journal[-2]['record'] = None
        self.persist()
        with self.assertRaisesRegex(ValueError, 'pending'):
            self.apply(pin)
        self.assertEqual(len(self.storage.data), 12)

    def test_reject_changed_payload_extra_object_and_mislabelled_marker(self):
        pin = self.preview()['sha256']
        key = min(k for k in self.keep if '/data/' in k)
        with patch.dict(self.storage.data, {key: b'updated'}), self.assertRaisesRegex(ValueError, 'HEAD'):
            self.apply(pin)
        self.storage.put(key+'.other', b'unreviewed')
        with self.assertRaisesRegex(ValueError, 'inventory'):
            self.apply(pin)
        del self.storage.data[key+'.other']
        marker = min(k for k in self.retire if '/complete/' in k)
        self.storage.put(marker, _encode(dict(json.loads(self.storage.data[marker]), complete=True)))
        with self.assertRaisesRegex(ValueError, 'queue marker'):
            self.apply(pin)
        self.assertEqual(len(self.storage.data), 12)

    def test_conditional_race_fails_without_unconditional_retry(self):
        self.storage.race = lambda store, key: store.put(key, b'raced')
        with self.assertRaises(Missing) as caught:
            self.apply(self.preview()['sha256'])
        self.assertEqual(caught.exception.response['Error']['Code'], '412')
        self.assertEqual(len(self.storage.data), 12)
        self.assertFalse(any(e == 'delete' for e, k in self.storage.actions))

    def test_no_marker_delete_if_any_payload_present_or_absence_unprovable(self):
        self.storage.retain = min(k for k in self.retire if '/data/' in k)
        with self.assertRaisesRegex(ValueError, 'still present'):
            self.apply(self.preview()['sha256'])
        self.assertTrue(all(k in self.storage.data for k in self.retire if '/complete/' in k))

    def test_protected_object_race_blocks_remaining_phase(self):
        keep = min(k for k in self.keep if '/data/' in k)
        self.storage.race = lambda store, key: store.put(keep, b'raced')
        with self.assertRaisesRegex(ValueError, 'Changed protected recovery point'):
            self.apply(self.preview()['sha256'])
        self.assertTrue(all(k in self.storage.data for k in self.retire if '/complete/' in k))

    def test_forbidden_is_not_proof_of_absence(self):
        self.storage.status = 403
        with self.assertRaises(Missing):
            self.apply(self.preview()['sha256'])
        self.assertTrue(all(k in self.storage.data for k in self.retire if '/complete/' in k))


class ClosedReplay(Closed):
    run_name = 'cloud-anchor-e1010'

    def test_reject_swapped_volume_even_when_total_matches(self):
        data = self.verify.return_value
        lanes = data['devices'][0]['training']
        lanes['lane0']['games'] -= 432
        lanes['lane1']['games'] += 432
        self.proof.write_bytes(_encode(data))
        self.report = _hash(_encode(data))
        with self.assertRaisesRegex(ValueError, 'Incomplete matched replay lanes'):
            self.preview()
        self.assertFalse(self.storage.actions)

    def test_reject_wrong_final_count_or_unreviewed_successor(self):
        for unreviewed in (space.ROUTE, space.MIXED, *space.PLANNING):
            with self.assertRaisesRegex(ValueError, 'scope'):
                closed._scope(unreviewed)
        self.journal[-1]['item']['metadata']['count'] = 480
        self.persist()
        with self.assertRaisesRegex(ValueError, 'misassigned'):
            self.preview()
        self.assertFalse(self.storage.actions)


class Context(ClosedReplay):
    run_name = 'cloud-context-e1047'

    def test_require_matching_placement_deployment_before_retirement(self):
        self.assertEqual(self.spec.older(self.spec.jobs[0]), (4, 5))
        self.assertEqual(self.next.parent.name, 'cloud-placement-e1056')
        deployed = self.next/'deployed.json'
        record = json.loads(deployed.read_bytes())
        record['devices'].reverse()
        deployed.write_bytes(_encode(record))
        with self.assertRaisesRegex(ValueError, 'deployed devices'):
            self.preview()
        self.assertFalse(self.storage.actions)


class Placement(ClosedReplay):
    run_name = 'cloud-placement-e1056'

    def test_scheduled_sweep_is_insufficient_until_same_devices_are_deployed(self):
        self.assertEqual(self.spec.older(self.spec.jobs[0]), (4, 5))
        self.assertEqual(self.next.parent.name, 'cloud-sweep-e1100')
        proof = self.next/'deployed.json'
        actual = json.loads(proof.read_bytes())
        proof.unlink()
        with self.assertRaises((FileNotFoundError, ValueError)):
            self.preview()
        proof.write_bytes(_encode(dict(actual, key=self.spec.reader.plan.LAUNCH)))
        with self.assertRaisesRegex(ValueError, 'deployed devices'):
            self.preview()
        self.assertFalse(self.storage.actions)


class Age(ClosedReplay):
    run_name = 'cloud-age-e1115'


class Sweep(Closed):
    run_name = 'cloud-sweep-e1100'

    def test_twentieth_generation_is_terminal_only_on_b(self):
        preview = self.preview()
        result = self.apply(preview['sha256'])
        by_job = {row['job'] for key, row in result['retained'].items() if row['step'] == 20}
        self.assertEqual(by_job, {'sweep-b'})
        self.assertEqual({preview['objects'][key]['job'] for key in result['retired']
                          if preview['objects'][key]['step'] == 20}, {'sweep-a'})
        self.assertEqual(self.spec.older('sweep-b'), (18, 19))


class Sustain(Closed):
    run_name = 'cloud-sustain-e1148'

    def test_a_full_update_count_does_not_make_the_penultimate_backup_terminal(self):
        self.assertEqual(self.next.parent.name, 'cloud-lag-e1165')
        self.assertEqual(self.spec.finals, (21, 20))
        self.assertEqual(self.journal[19]['item']['metadata']['count'], 480)
        preview = self.preview()
        result = self.apply(preview['sha256'])
        self.assertEqual({row['job'] for row in result['retained'].values() if row['step'] == 20},
                         {'sustain-b'})
        self.assertEqual({preview['objects'][key]['job'] for key in result['retired']
                          if preview['objects'][key]['step'] == 20}, {'sustain-a'})

    def test_equal_aggregate_but_incomplete_lane_blocks_cleanup(self):
        lanes = self.verify.return_value['devices'][0]['training']
        lanes['lane0']['games'] -= 432
        lanes['lane1']['games'] += 432
        self.proof.write_bytes(_encode(self.verify.return_value))
        self.report = _hash(self.proof.read_bytes())
        with self.assertRaisesRegex(ValueError, 'Incomplete matched replay lanes'):
            self.preview()
        self.assertFalse(self.storage.actions)


class Lag(ClosedReplay):
    run_name = 'cloud-lag-e1165'


class Grow(Closed):
    run_name = 'cloud-grow-e1201'

    def test_two_full_counts_at_twenty_still_need_terminal_twenty_one(self):
        self.assertEqual(self.next.parent.name, 'cloud-mixed-e1205')
        before = self.preview()
        penultimate = [r for r in self.journal if r['item']['step'] == 20]
        self.assertEqual([r['item']['metadata']['count'] for r in penultimate], [480, 480])
        result = self.apply(before['sha256'])
        self.assertEqual({row['step'] for row in result['retained'].values()}, {21})
        self.assertEqual({before['objects'][key]['step'] for key in result['retired']}, {19,20})


class Reach(Closed):
    run_name = 'cloud-reach-e1239'
    successor = 'cloud-stitch-e1259'
    finals = (21, 21)

    def test_require_deployed_successor_and_full_lanes(self):
        # The next deployment can be a pilot using different optimizer parents.
        self.assertEqual(self.next.parent.name, self.successor)
        self.assertEqual(self.spec.finals, self.finals)
        ready = self.next/'deployed.json'
        saved = ready.read_bytes()
        ready.unlink()
        with self.assertRaises((FileNotFoundError, ValueError)):
            self.preview()
        ready.write_bytes(saved)
        lanes = self.verify.return_value['devices'][1]['training']
        lanes['lane0']['games'] -= 432
        lanes['lane1']['games'] += 432
        self.proof.write_bytes(_encode(self.verify.return_value))
        self.report = _hash(self.proof.read_bytes())
        with self.assertRaisesRegex(ValueError, 'Incomplete matched replay lanes'):
            self.preview()
        self.assertFalse(self.storage.actions)


class Stitch(ClosedReplay):
    run_name = 'cloud-stitch-e1259'

    successor = 'cloud-ascent-e1268'

    def test_keep_both_terminal_pilot_archives_after_successor_deployment(self):
        self.assertEqual(self.next.parent.name, self.successor)
        before = self.preview()
        result = self.apply(before['sha256'])
        self.assertEqual({row['step'] for row in result['retained'].values()}, {6})
        self.assertEqual({before['objects'][key]['step'] for key in result['retired']}, {4, 5})


class Sequence(Stitch):
    run_name = 'cloud-sequence-e1276'
    successor = 'cloud-cadence-e1304'


class Cadence(Stitch):
    run_name = 'cloud-cadence-e1304'
    successor = 'cloud-unroll-e1278'


class Unroll(Stitch):
    run_name = 'cloud-unroll-e1278'
    successor = 'cloud-summit-e1293'

    def test_protect_active_successor_even_with_the_same_generation_numbers(self):
        active = CheckpointArchive(self.storage, closed.BUCKET, 'checkpoints', space.SUMMIT, 'scratch')
        for job in ('summit-a', 'summit-b'):
            archive = QueueArchive(active, job, self.spec.following.LAUNCH)
            for step in (4, 5, 6):
                payload = f'{job} gen {step}'.encode()
                record = dict(step=step, complete=False, sha256=_hash(payload))
                tag = self.storage.put(archive._payload(record), payload)
                self.storage.put(archive._key(step), _encode(dict(archive.scope, **record,
                                                                  etag=tag, size=len(payload))))
        protected = {k: v for k, v in self.storage.data.items() if k not in self.retire}
        # Summit now has a reviewed scope. A deployment alone still
        # supplies neither the locked publication journal nor a terminal report.
        with self.assertRaisesRegex(ValueError, 'Unsafe local handoff evidence'):
            closed.preview(active, self.next, self.report)
        self.assertFalse(self.storage.actions)
        self.assertEqual([(r['item']['metadata']['count'], r['item']['terminal'])
                          for r in self.journal if r['item']['step'] in (5, 6)],
                         [(80, False), (80, True)] * 2)
        self.apply(self.preview()['sha256'])
        self.assertEqual(self.storage.data, protected)


class Summit(Reach):
    run_name = 'cloud-summit-e1293'
    successor = 'cloud-outlook-e1351'
    finals = (22, 22)


class Outlook(Stitch):
    run_name = 'cloud-outlook-e1351'
    successor = 'cloud-traverse-e1343'


class Traverse(Reach):
    run_name = 'cloud-traverse-e1343'
    successor = 'cloud-forkfirst-e1367'

    def test_same_job_and_generation_numbers_in_active_planning_course(self):
        active = CheckpointArchive(self.storage, closed.BUCKET, 'checkpoints', self.successor, 'scratch')
        for job in self.spec.jobs:
            dst = QueueArchive(active, job, self.spec.following.LAUNCH)
            for step in self.spec.older(job):
                raw = f'live {job} {step}'.encode()
                record = dict(step=step, complete=False, sha256=_hash(raw))
                tag = self.storage.put(dst._payload(record), raw)
                self.storage.put(dst._key(step), _encode(dict(dst.scope, **record, etag=tag, size=len(raw))))
        protected = {k: v for k, v in self.storage.data.items() if k not in self.retire}
        self.apply(self.preview()['sha256'])
        self.assertEqual(self.storage.data, protected)


class Ascent(Reach):
    run_name = 'cloud-ascent-e1268'
    successor = 'cloud-sequence-e1276'


class Cache(Closed):
    run_name = 'cloud-cache-e1027'

    def test_preserve_rolling_window_until_both_lanes_and_the_next_deployment_are_verified(self):
        self.assertEqual(self.spec.older(self.spec.jobs[0]), (19, 20))
        self.assertEqual(self.next.parent.name, 'cloud-context-e1047')
        ready = self.next/'deployed.json'
        saved = ready.read_bytes()
        ready.unlink()
        with self.assertRaises((FileNotFoundError, ValueError)):
            self.preview()
        ready.write_bytes(saved)
        data = self.verify.return_value
        lanes = data['devices'][1]['training']
        lanes['lane1']['games'] -= 432
        lanes['lane0']['games'] += 432
        self.proof.write_bytes(_encode(data))
        self.report = _hash(_encode(data))
        with self.assertRaisesRegex(ValueError, 'Incomplete matched replay lanes'):
            self.preview()
        self.assertFalse(self.storage.actions)


if __name__ == '__main__':
    unittest.main()
