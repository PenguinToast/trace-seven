"""Exercise E1189's detached publication and handoff without a worker or credentials."""
from contextlib import chdir, redirect_stdout
from dataclasses import replace
from io import StringIO
import os
from pathlib import Path
import shlex
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud as cloud
from checkpoint_archive import CheckpointArchive
import queue_pack
from queue_archive import QueueArchive
import response_follow as controller
from response_follow import follow, plan, space
from response_plan import canonical, digest
from response_restore import history
from test_queue_archive import ObjectStore


class ResponseFreeze(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.worker = Path.cwd()/'worker'
        folder = plan.TARGET.absolute()/('attempt-'+'c'*32)
        folder.mkdir(parents=True)
        # Exercise the second job on the second GPU. The manifest is interleaved.
        spec = plan.jobs()[3]
        self.store = ObjectStore()
        store = CheckpointArchive(self.store, 'archive', 'research', folder.parent.name, 'scratch')
        archive = QueueArchive(store, spec['name'], plan.LAUNCH)
        self.job = cloud.Job(plan.LAUNCH, 1, 3, spec, folder, archive)
        self.arm = self.worker/spec['outputs'][0]
        self.arm.mkdir(parents=True)
        self.exit = self.worker/'reports'/(self.job.name+'.exit')
        self.exit.parent.mkdir()
        self.exit.with_suffix('.log').write_bytes(b'start')
        (self.worker/'queue_pack.py').write_bytes(Path(queue_pack.__file__).read_bytes())
        for root in (self.worker, folder.parent):
            (root/'jobs.json').write_bytes(canonical(dict(jobs=plan.jobs())))
        self.update(0)

    def update(self, i):
        weights = f'optimizer {i}'.encode()
        for ext in ('.json', '.choices.json', '.audit.json'):
            (self.arm/f'{i:04d}{ext}').write_bytes(canonical([i, ext]))
        (self.arm/f'{i:04d}.pt').write_bytes(weights)
        (self.arm/f'{i:04d}.response.json').write_bytes(canonical(dict(index=i, checkpoint=digest(weights))))

    def freeze(self, step=1, count=0, terminal=False, *, rename=os.replace):
        # Execute the actual command sent by async_cloud. Only replace Linux
        # locking, directory fsync and the process-wide file-size limit.
        def execute(ssh, command):
            fields = shlex.split(command)
            self.assertEqual(fields[:5], ['cd', self.job.directory, '&&', 'python', '-IBc'])
            resource = Mock(RLIMIT_FSIZE=1, RLIM_INFINITY=-1)
            resource.getrlimit.return_value = (-1, -1)
            modules = dict(fcntl=Mock(), resource=resource,
                           shutil=Mock(disk_usage=lambda _: SimpleNamespace(free=2 << 30)),
                           os=SimpleNamespace(**{**vars(os), 'open': Mock(), 'fsync': Mock(),
                                                 'close': Mock(), 'replace': rename}))
            output = StringIO()
            with chdir(self.worker), patch.dict(sys.modules, modules), redirect_stdout(output), \
                    patch.object(sys, 'argv', ['-c', *fields[6:]]):
                exec(fields[5], {})
            if resource.setrlimit.called:
                resource.setrlimit.assert_called_once_with(1, (256 << 20, -1))
            return output.getvalue()
        with patch.object(cloud, 'execute', execute):
            return cloud.freeze(None, self.job, step, count, terminal)

    def test_lost_acknowledgement_reattaches_to_the_original_prefix(self):
        def interrupt(source, dest):
            if dest.suffix == '.json':
                raise OSError('interrupted before marker')
            os.replace(source, dest)

        with self.assertRaisesRegex(OSError, 'before marker'):
            self.freeze(rename=interrupt)
        frozen = self.worker/cloud.filename(self.job.name, 1)
        pin = digest(frozen.read_bytes())
        self.update(1)
        item = self.freeze()
        self.assertEqual((item.digest, item.metadata['count']), (pin, 1))
        self.assertEqual(self.freeze(), item)
        restored = Path('restored')
        restored.mkdir()
        history(frozen, item.job, 1, restored)
        self.assertEqual({p.name: p.read_bytes() for p in restored.iterdir()},
                         {p.name: p.read_bytes() for p in self.arm.glob('0000.*')})
        self.assertEqual(self.freeze(step=2, count=1).metadata['count'], 2)
        self.assertEqual(digest(frozen.read_bytes()), pin)

    def test_unverified_history_cannot_publish_an_r2_marker(self):
        item = self.freeze()
        archive = self.job.archive
        data = (self.worker/item.name).read_bytes()
        self.store.objects[archive._payload(dict(step=1, sha256=item.digest))] = data
        with patch.object(controller, 'recover', side_effect=ValueError('broken chain')) as recover:
            with self.assertRaisesRegex(ValueError, 'broken chain'):
                cloud._accept(self.job, item)
            self.assertEqual(recover.call_args.args[1:], (item.job, 1, False))
        self.assertNotIn(archive._key(1), self.store.objects)
        self.assertFalse((self.job.folder/(item.job+'.tar.gz')).exists())

    def test_reject_wrong_lane_or_changed_plan_before_worker_contact(self):
        with patch.object(cloud, 'execute') as execute:
            for job in (replace(self.job, slot=0), replace(self.job, key='a'*64), replace(self.job, index=-1),
                        replace(self.job, spec=dict(self.job.spec, outputs=['.neural/other']))):
                with self.assertRaises(ValueError):
                    cloud.freeze(None, job, 1, 0, False)
            execute.assert_not_called()

    def test_terminal_requires_a_successful_exit_and_the_deployed_manifest(self):
        self.exit.write_bytes(b'1')
        with self.assertRaisesRegex(ValueError, 'Incomplete job'):
            self.freeze(terminal=True)
        self.exit.write_bytes(b'0')
        with self.assertRaisesRegex(ValueError, 'snapshot prefix'):
            self.freeze(terminal=True)
        (self.worker/'jobs.json').write_bytes(b'{}')
        with self.assertRaisesRegex(ValueError, 'deployment'):
            self.freeze()
        self.assertFalse(list(self.worker.glob('snapshot-*.tar.gz')))


class ResponseHandoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.folder = plan.TARGET.absolute()/('attempt-'+'d'*32)
        self.folder.mkdir(parents=True)
        self.after = self.folder.parent.parent/space.LAG/space.LAG_ATTEMPT
        self.after.mkdir(parents=True)
        self.instance = space.shared_failed.INSTANCE
        self.receipt = Path.cwd()/'lease.json'
        self.receipt.write_bytes(canonical(dict(id=self.instance, gpus=2, hourly_limit=.9)))

    def test_routed_attempt_prevents_a_second_waiter_after_lag(self):
        import lag_results
        prior = dict(sha256=space.LAG_SELECTION, plan=lag_results.protocol().launch)
        with patch.object(follow, 'predecessor', return_value=prior), patch.object(follow, 'check_bases'):
            args = self.folder, self.receipt, self.instance, self.after
            self.assertEqual(controller.contract(*args)[0], self.after/'lag.verified.json')
            (self.after.parent.parent/space.ROUTE/'attempt-routed').mkdir(parents=True)
            with self.assertRaisesRegex(ValueError, 'routed successor'):
                controller.contract(*args)

    def test_route_identity_and_staging_receipt(self):
        import route_results
        route = self.after.parent.parent/space.ROUTE/space.ROUTE_ATTEMPT
        route.mkdir(parents=True)
        (route/'selection.json').write_bytes(canonical(dict(after=dict(sha256=space.LAG_SELECTION))))
        prior = dict(sha256=space.ROUTE_SELECTION, plan=route_results.protocol().launch)
        self.assertEqual(space._pilot(self.folder)[:3], (route_results.plan, route.name, space.ROUTE_SELECTION))
        self.assertEqual(space.upload_limit(self.folder.parent.name), 8 * (256 << 20))
        with patch.object(follow, 'predecessor', return_value=prior), patch.object(follow, 'check_bases'):
            args = self.folder, self.receipt, self.instance, route
            self.assertEqual(controller.contract(*args)[0], route/'route.verified.json')
            (self.folder/'staging.json').write_bytes(b'{}')
            with patch.object(controller, 'check_inputs'), patch.object(controller, 'verify_prior'):
                with self.assertRaisesRegex(ValueError, 'Missing Route retirement'):
                    controller.gate(self.folder, self.receipt, plan.LAUNCH, self.instance, route)
            prior['sha256'] = 'a'*64
            with self.assertRaisesRegex(ValueError, 'E1174'):
                controller.contract(*args)

    def test_unavailable_bandwidth_or_changed_evidence_prevents_a_claim(self):
        proof = self.after/'lag.verified.json'
        proof.write_bytes(canonical(dict(games=1)))
        reader = Mock(return_value=dict(games=1))
        with patch.object(controller, 'check_inputs'), patch.object(controller, 'contract', return_value=(proof, reader)), \
                patch.object(follow.d.lease, 'available', return_value=True), \
                patch.object(follow.d.v, 'watching', return_value=True), \
                patch.object(follow.d.v, 'project_deadline', return_value=float('inf')), \
                patch.object(controller.peer, 'room', return_value=9_999_999_999), \
                patch.object(follow, 'acquire') as acquire:
            args = self.folder, self.receipt, plan.LAUNCH, self.instance, None
            with self.assertRaisesRegex(ValueError, 'admission'):
                follow.run(*args, after=self.after, quoted=True)
            proof.write_bytes(canonical(dict(games=2)))
            with self.assertRaisesRegex(ValueError, 'evidence'):
                follow.run(*args, after=self.after, quoted=True)
            acquire.assert_not_called()
