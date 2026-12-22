"""Exercise the actual four-job checks and Linux command encoder entirely offline."""
from contextlib import chdir
from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
from async_snapshot import _encode
import sparring_space as space


def pin(data):
    return sha256(data).hexdigest()


class SparringSpace(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.guard = Mock()
        self.execute = self.enterContext(patch.object(space.retire_inputs, '_execute', side_effect=self.worker))
        self.commands = self.enterContext(patch.object(space.retire_inputs, '_command',
                                                       wraps=space.retire_inputs._command))

    def fixture(self, plan):
        self.execute.reset_mock()
        self.commands.reset_mock()
        spec = space.SOURCES[plan.TARGET.name]
        self.spec = spec
        root = plan.TARGET.absolute()
        folder = self.folder = root/spec.attempt
        (folder/'outbox').mkdir(parents=True)
        self.store = SimpleNamespace(bucket=space.closed.BUCKET, lane='scratch', run=root.name,
                                     root=f'checkpoints/{root.name}/scratch/v1/')
        self.devices = ['gpu1', 'gpu2']
        files = {name: pin(name.encode()) for name in ('bun', '.neural/progress-e1147', '.neural/libunion_pack.so',
                                                       plan.STUDY+'parent.pt', plan.STUDY+'inventory.json')}
        for i in range(3):
            name = plan.SOURCE+f'source/module{i}.py'
            files[name] = pin(name.encode())
        (root/'files.json').write_bytes(_encode(files))
        for p in ('jobs.json', 'lanes.json', 'inputs.tar.gz'):
            (root/p).write_bytes(b'inputs')
        self.enterContext(patch.object(plan, 'build', return_value=dict(launch=plan.LAUNCH, inputs=pin(b'inputs'))))
        for p in ('uploads.lock', 'outbox/uploads.lock', 'claimed.json', 'load.jsonl'):
            (folder/p).write_bytes(b'proof')
        self.enterContext(patch.dict(space.shared_failed.PINS, {'claimed.json': pin(b'proof')}))
        selection = _encode(dict(attempt=folder.name, project=root.name, lease=space.shared_failed.LEASE, plan=plan.LAUNCH))
        (folder/'selection.json').write_bytes(selection)
        (folder/'deployed.json').write_bytes(_encode(dict(attempt=folder.name, devices=self.devices, key=plan.LAUNCH)))
        rows, learners, log = [], {}, []
        groups = self.groups = [[], []]
        for i, job in enumerate(plan.jobs()):
            slot, name = i % 2, job['name']
            raw = name.encode()
            tip = pin(raw)
            (folder/(name+'.tar.gz')).write_bytes(raw)
            learners[name] = dict(name=name, smoke=False, terminal=True, count=40, counts=dict(games=17280),
                                  archive=tip, checkpoint=pin(raw+b'pt'), marker_sha256=pin(raw+b'marker'))
            log.append(f'{name} completed 5 40 {tip} 1.0\n')
            meta = dict(attempt=folder.name, count=40, md5='a'*32)
            item = dict(plan=plan.LAUNCH, job=name, step=5, slot=slot, size=len(raw), digest=tip,
                        name=async_cloud.filename(name, 5), terminal=True, metadata=meta)
            rows.append(dict(item=item, record=dict(complete=True, step=5, sha256=tip)))
            archive = Mock(scope=dict(version=1, run=root.name, job=name, plan_sha256=plan.LAUNCH))
            archive._records.return_value = [dict(complete=True, step=5, size=len(raw), sha256=tip, etag=tip)]
            archive.client.head_object.return_value = dict(ETag=tip, ContentLength=len(raw))
            groups[slot].append(async_cloud.Job(plan.LAUNCH, slot, i, job, folder, archive))
        self.enterContext(patch.object(space.retire_sequence, 'jobs_for', return_value=groups))
        report = _encode(dict(plan=plan.LAUNCH, games=69120, learners=learners))
        campaign = ''.join(log).encode()
        journal = _encode(dict(version=1, rows=rows, sha256=pin(_encode(rows))))
        (folder/'campaign.log').write_bytes(campaign)
        (folder/'outbox'/'uploads.json').write_bytes(journal)
        (folder/spec.verified).write_bytes(report)
        fixture = replace(spec, selection=pin(selection), report=pin(report), manifest=pin(_encode(files)),
                          journal=pin(journal), campaign=pin(campaign))
        self.enterContext(patch.dict(space.SOURCES, {root.name: fixture}))

    def worker(self, ssh, command, launch, seed, token):
        self.assertFalse(seed)
        self.assertLessEqual(len(command), 60000)
        readback = len(self.commands.call_args.args[0]) == 6
        spec = self.spec
        slot = (dict(files=0, missing=spec.files, bytes=0) if readback else
                dict(files=spec.files, missing=0, bytes=spec.size))
        return dict(launch=launch, seed=False, committed=token is not None, slots={'0': slot, '1': slot},
                    total_bytes=2*slot['bytes'], token='a'*64)

    def invoke(self, preview=None):
        return space.closed_inputs(None, self.folder, self.spec.plan.LAUNCH, self.store,
                                   devices=self.devices, guard=self.guard, preview=preview)

    def test_both_manifests_and_token_recheck_protect_all_four_finals(self):
        for plan in (space.response_deploy, space.mixed_deploy):
            self.fixture(plan)
            preview = self.invoke()
            self.assertEqual(self.invoke(preview), dict(preview, committed=True))
            self.assertEqual([c.args[4] for c in self.execute.call_args_list], [None, None, 'a'*64, None])
            _, lanes, targets, archive, seed, token, protected = self.commands.call_args_list[2].args[0]
            self.assertEqual((lanes, archive, seed, token), (plan.lanes(), None, False, preview['token']))
            for slot, lane in enumerate(lanes):
                self.assertEqual(set(targets[str(slot)]), {'bun', 'inputs.tar.gz'})
                self.assertEqual(set(protected[str(slot)]), {f'.neural/{name}/0039.{s}' for name in lane
                                                            for s in ('response.json', 'pt')})

    def test_unapproved_evidence_blocks_any_dispatch(self):
        self.fixture(space.response_deploy)
        for file in ('selection.json', self.spec.verified, 'claimed.json', 'outbox/uploads.json',
                     'campaign.log', self.groups[1][1].name+'.tar.gz'):
            path = self.folder/file
            original = path.read_bytes()
            path.write_bytes(original+b' ')
            with self.subTest(file=file), self.assertRaises(ValueError):
                self.invoke()
            path.write_bytes(original)
        self.devices.reverse()
        with self.assertRaisesRegex(ValueError, 'deployment'):
            self.invoke()
        self.devices.reverse()
        (self.folder/'outbox'/'pending').touch()
        with self.assertRaisesRegex(ValueError, 'outbox'):
            self.invoke()
        self.execute.assert_not_called()

    def test_exact_r2_generation_and_payload_required_for_each_job(self):
        self.fixture(space.mixed_deploy)
        for lane in self.groups:
            for job in lane:
                with self.subTest(job=job.name):
                    latest = job.archive._records.return_value[0]
                    with patch.dict(latest, step=6), self.assertRaisesRegex(ValueError, 'R2 receipt'):
                        self.invoke()
                    head = job.archive.client.head_object.return_value
                    with patch.dict(head, ETag='changed'), self.assertRaisesRegex(ValueError, 'R2 payload'):
                        self.invoke()
        self.execute.assert_not_called()

    def test_stale_preview_or_loss_of_ownership_blocks_commit(self):
        self.fixture(space.mixed_deploy)
        preview = self.invoke()
        with self.assertRaisesRegex(ValueError, 'preview'):
            self.invoke(dict(preview, token='b'*64))

        def guard():
            if self.execute.call_count > 2:
                raise RuntimeError('lost owner')
        self.guard.side_effect = guard
        with self.assertRaisesRegex(RuntimeError, 'lost owner'):
            self.invoke(preview)
        self.assertTrue(all(c.args[4] is None for c in self.execute.call_args_list))

    def test_failed_readback_cannot_be_reported_as_complete(self):
        self.fixture(space.response_deploy)
        preview = self.invoke()
        self.execute.side_effect = [preview, dict(preview, committed=True), preview]
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            self.invoke(preview)
