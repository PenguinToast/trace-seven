"""E1523. Temporary operator evidence and isolated in-memory R2 only."""
from hashlib import md5
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fork_generations as waves
from fork_generations import CheckpointArchive, closed, _encode, _hash
from test_closed_generations import Missing, Store


class PlanningRetention(unittest.TestCase):
    def test_only_closed_waves_with_their_own_terminal_generations(self):
        first, second = [waves.scope(run) for run in waves.fork_plan.ROOTS]
        self.assertEqual((first.finals, second.finals), ((28, 22), (23, 27)))
        self.assertEqual((first.successor, first.following_selection),
                         (second.attempt, second.selection))
        self.assertEqual(first.following.LAUNCH, second.reader.plan.LAUNCH)
        self.assertEqual(second.following.TARGET.name, closed.space.ADVANCE)
        self.assertNotEqual(first.reader.plan.LAUNCH, second.reader.plan.LAUNCH)
        for run in (closed.space.TRAVERSE, closed.space.ADVANCE, 'cloud-forkthird-e1367'):
            with self.assertRaises(ValueError):
                waves.scope(run)

    def test_first(self):
        self.check_wave('first', 0)

    def test_second(self):
        self.check_wave('second', 1)

    def check_wave(self, wave, i):
        tmp = Path(self.enterContext(TemporaryDirectory())).resolve()
        run = waves.fork_plan.ROOTS[i]
        spec = waves.scope(run)
        reader = spec.reader
        protocol = reader.protocol()
        plan = reader.plan
        targets = tuple(tmp/name for name in waves.fork_plan.ROOTS)
        self.enterContext(patch.object(waves.fork_plan, 'TARGETS', targets))
        self.enterContext(patch.object(waves.fork_plan, 'readers', return_value=reader))
        self.enterContext(patch.object(reader, 'protocol', return_value=protocol))
        self.enterContext(patch.object(plan, 'TARGET', targets[i]))
        if not i:
            self.enterContext(patch.object(waves.fork_plan, 'course', return_value=spec.following))
        self.enterContext(patch.object(spec.following, 'TARGET', tmp/spec.following.TARGET.name))
        folder = plan.TARGET/spec.attempt
        successor = spec.following.TARGET/spec.successor
        (folder/'outbox').mkdir(parents=True)
        (folder/'uploads.lock').touch()
        (folder/'outbox'/'uploads.lock').touch()
        successor.mkdir(parents=True)
        selections = [*waves.fork_panels.SELECTION, waves.fork_retire.ADVANCE]
        prior = {}
        for j, (where, launch) in enumerate(((folder, plan.LAUNCH), (successor, spec.following.LAUNCH))):
            identity = dict(attempt=where.name, project=where.parent.name, plan=launch, lease='a'*64)
            selection = _encode(dict(identity, after=prior))
            (where/'selection.json').write_bytes(selection)
            selections[i+j] = _hash(selection)
            prior = dict(identity, sha256=_hash(selection))
            (where/'claimed.json').write_bytes(_encode(dict(scope=None, lease=dict(
                id=closed.space.shared_failed.INSTANCE, gpus=2))))
            (where/'deployed.json').write_bytes(_encode(dict(
                key=launch, devices=['a', 'b'], attempt=where.name)))
        self.enterContext(patch.object(waves.fork_panels, 'SELECTION', tuple(selections[:2])))
        self.enterContext(patch.object(waves.fork_retire, 'ADVANCE', selections[2]))
        storage = Store()
        store = CheckpointArchive(storage, closed.BUCKET, 'checkpoints', run, 'scratch')
        auth = self.enterContext(patch.object(closed.space.d, 'credentials', return_value=['fake']))
        self.enterContext(patch.object(closed.space.d, 'archives', return_value={'scratch': store}))
        lines = [f'dual plan {run} {plan.LAUNCH}', 'attempt '+str(folder)]
        journal, devices, keep = [], [], set()
        for slot, job in enumerate(spec.jobs):
            queue = closed.QueueArchive(store, job, plan.LAUNCH)
            end = spec.terminal(job)
            for step in range(1, end+1):
                terminal = step == end
                raw = f'{wave}/{job}/{step}'.encode()
                count = step*480//end
                record = dict(step=step, complete=terminal, sha256=_hash(raw))
                item = dict(plan=plan.LAUNCH, job=job, slot=slot, step=step, name=closed.filename(job, step),
                            digest=_hash(raw), size=len(raw), terminal=terminal, metadata=dict(
                                attempt=folder.name, count=count, md5=md5(raw, usedforsecurity=False).hexdigest()))
                journal.append(dict(item=item, record=record))
                verb = 'completed' if terminal else 'backed up'
                lines.append(f'{job} {verb} {step} {count} {_hash(raw)} 1000000000.75')
                if step >= end-2:
                    marker, payload = queue._key(step), queue._payload(record)
                    tag = storage.put(payload, raw)
                    storage.put(marker, _encode(dict(queue.scope, **record, etag=tag, size=len(raw))))
                    if terminal:
                        keep.update((marker, payload))
            (folder/(job+'.tar.gz')).write_bytes(raw)
            devices.append(dict(slot=slot, job=job, archive=_hash(raw), games=207360,
                                training={f'lane{j}': dict(games=103680) for j in (0, 1)}))
        (folder/'outbox'/'uploads.json').write_bytes(_encode(dict(
            version=1, rows=journal, sha256=_hash(_encode(journal)))))
        (folder/'campaign.log').write_text('\n'.join(lines)+'\n')
        report = dict(games=414720, devices=devices)
        self.enterContext(patch.object(reader, 'report', return_value=report))
        pins = list(waves.REPORTS)
        pins[i] = _hash(_encode(report))
        self.enterContext(patch.object(waves, 'REPORTS', tuple(pins)))
        # A valid-looking report under the original Traverse name is insufficient.
        (folder/'traverse.verified.json').write_bytes(_encode(report))
        with self.assertRaises(ValueError):
            waves.run(wave)
        (folder/(waves.fork_plan.GROUPS[i]+'.verified.json')).write_bytes(_encode(report))
        self.assertEqual(waves.run(wave)['keep'], spec.finals)
        auth.assert_not_called()
        proof = waves.run(wave, tools=tmp, inventory=True)
        self.assertEqual(len(proof['objects']), 12)
        self.assertEqual(waves.run(wave, tools=tmp, inventory=True), proof)
        with self.assertRaisesRegex(ValueError, 'Wrong inventory'):
            waves.run(wave, tools=tmp, pin='0'*64)
        with patch.object(store, 'run', closed.space.TRAVERSE), self.assertRaises(ValueError):
            waves.run(wave, tools=tmp, pin=proof['sha256'])
        with closed._claim(folder/'outbox'), self.assertRaisesRegex(RuntimeError, 'Cannot claim'):
            waves.run(wave, tools=tmp, pin=proof['sha256'])
        # Even a race on a reviewed payload after the final HEAD must
        # leave its publication marker and both recovery points intact.
        snapshot = storage.data.copy()
        def replace(client, key):
            client.put(key, b'concurrent replacement')
        with patch.object(storage, 'race', replace), self.assertRaises(Missing) as failure:
            waves.run(wave, tools=tmp, pin=proof['sha256'])
        self.assertEqual(failure.exception.response['ResponseMetadata']['HTTPStatusCode'], 412)
        self.assertEqual(set(storage.data), set(snapshot))
        self.assertTrue(all(storage.data[k] == snapshot[k] for k in keep))
        storage.data = snapshot
        self.assertFalse(any(op == 'delete' for op, _ in storage.actions))
        result = waves.run(wave, tools=tmp, pin=proof['sha256'])
        self.assertEqual(set(result['retained']), keep)
        self.assertEqual(set(storage.data), keep)
        self.assertEqual(len(result['retired']), 8)
        self.assertEqual(result, json.loads((tmp/f'generations-e1523-{wave}.done.json').read_bytes()))
        with self.assertRaisesRegex(ValueError, 'Already retired'):
            waves.run(wave, tools=tmp, pin=proof['sha256'])


if __name__ == '__main__':
    unittest.main()
