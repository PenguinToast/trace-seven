"""Exercise E1035 with injected in-memory R2 and two temporary attempts only."""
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
from closed_generations import credit, space, _hash, _encode, _claim, QueueArchive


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
    def setUp(self):
        tmp = Path(self.enterContext(TemporaryDirectory())).resolve()
        for plan in (credit.plan, closed.anchor_plan):
            self.enterContext(patch.object(plan, 'TARGET', tmp/plan.TARGET.name))
        self.attempt = a = credit.plan.TARGET.absolute()/space.CREDIT_ATTEMPT
        self.next = successor = closed.anchor_plan.TARGET.absolute()/space.ANCHOR_ATTEMPT
        (a/'outbox').mkdir(parents=True)
        successor.mkdir(parents=True)
        (a/'uploads.lock').touch()
        (a/'outbox'/'uploads.lock').touch()
        prior = {}
        for folder, plan, key in ((a, credit.plan, 'CREDIT_SELECTION'),
                                  (successor, closed.anchor_plan, 'ANCHOR_SELECTION')):
            identity = dict(attempt=folder.name, project=folder.parent.name, plan=plan.LAUNCH, lease='a'*64)
            selector = _encode(dict(identity, after=prior))
            self.enterContext(patch.object(space, key, _hash(selector)))
            (folder/'selection.json').write_bytes(selector)
            (folder/'claimed.json').write_bytes(_encode(dict(scope=None, lease=dict(
                id=space.shared_failed.INSTANCE, gpus=2))))
            (folder/'deployed.json').write_bytes(_encode(dict(
                key=plan.LAUNCH, devices=['left', 'right'], attempt=folder.name)))
            prior = dict(identity, sha256=_hash(selector))
        self.storage = s = Store()
        self.store = CheckpointArchive(s, closed.BUCKET, 'checkpoints', closed.RUN, 'scratch')
        self.retire, self.keep = set(), set()
        devices = []
        self.journal = []
        lines = [f'dual plan {closed.RUN} {credit.plan.LAUNCH}', 'attempt '+str(a)]
        for slot, job in enumerate(closed.JOBS):
            archive = QueueArchive(self.store, job, credit.plan.LAUNCH)
            for step in range(1, 22):
                done = step == 21
                raw = f'{job} gen {step}'.encode()
                count = min(step*24, 480)
                item = dict(plan=credit.plan.LAUNCH, job=job, step=step, slot=slot, name=closed.filename(job, step),
                            digest=_hash(raw), size=len(raw), terminal=done, metadata=dict(
                                count=count, attempt=a.name, md5=md5(raw, usedforsecurity=False).hexdigest()))
                record = dict(step=step, complete=done, sha256=_hash(raw))
                self.journal.append(dict(item=item, record=record))
                verb = 'completed' if done else 'backed up'
                lines.append(f'{job} {verb} {step} {count} {_hash(raw)} {int(1e9)+step}.75')
                if step < 19:
                    continue
                marker, payload = archive._key(step), archive._payload(record)
                etag = s.put(payload, raw)
                s.put(marker, _encode(dict(archive.scope, **record, etag=etag, size=len(raw))))
                (self.keep if done else self.retire).update([payload, marker])
            (a/(job+'.tar.gz')).write_bytes(raw)
            devices.append(dict(slot=slot, job=job, archive=_hash(raw), games=207360))
        self.persist()
        (a/'campaign.log').write_text('\n'.join(lines)+'\n')
        report = dict(games=414720, devices=devices)
        self.verify = self.enterContext(patch.object(credit, 'report', return_value=report))
        self.report = _hash(_encode(report))
        (a/'credit.verified.json').write_bytes(_encode(report))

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
        for path in (self.attempt/'credit.verified.json', self.next/'selection.json',
                     self.next/'claimed.json', self.next/'deployed.json',
                     self.attempt/'credit-b.tar.gz', self.attempt/'campaign.log'):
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


if __name__ == '__main__':
    unittest.main()
