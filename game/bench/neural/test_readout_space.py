"""Exercise E593 retirement without SSH or any real worker filesystem."""
from contextlib import nullcontext, redirect_stdout
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import shlex
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import readout_space as space


def scope():
    # Fixed original hashes, independent of the large ignored packages.
    allowed = {
        '.neural/progress-e459': '2296c4bc7dec6e2eccee0839484f624833cb5275fff93721d9ada8f3d1d050a9',
        'bun': '10702245766b225e70bbf6235fd6b47214fd94b4760d00ffaed8ab0df57ac235',
    }
    for key, sha in (
        ('actor_readout', '0487c11a46a9b792c0b3dc4d9332c93b52ee1561a1e91a378367b3f15c1e9ef7'),
        ('queue_readout', 'e778348706303733f183519cfdf4badbf90720b16c5b9c87be0e39748828491f'),
        ('queue_streams', 'a2a6d2bd74ac4e526befdf76b4747340f7babcb71a46619a8389261cbb24df5c'),
        ('readout_trial', '7705111d33051faa897cbbe18f4d306d25a3e54f133c9cd5737b3dd1fd3ed595'),
        ('stream_fixture', 'dc69592b5eb95e970affc134badc8b58d3e9dacccc2282848ae55cfe38acd6f9'),
    ):
        allowed[space.plan.PREFIX+key+'.py'] = sha
    archive = '69bb792567db7f1505bfb58d17618ad9ee927c2a893d14b5b65719c4a3a9e603'
    protected = {str(i): {
        'jobs.json': '9b08133457e886bb744f4ee5294b6140c44771c4efd6afae1c0227add134659b',
        'lanes.json': 'b6a641ffe0be95b8278171911c8d3449782847bd09286c0190db4fa4eb27639d',
        f'reports/{name}.exit': sha256(b'1\n').hexdigest(),
        f'reports/{name}.log': pin,
    } for i, (name, pin) in enumerate(space.READOUT_REJECTIONS.items())}
    return [space.plan.LAUNCH, space.plan.jobs()[1], allowed, archive, True, None, protected]


class Operator(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name).resolve()/'cloud-readout-e593'
        self.past = root/space.ATTEMPT
        (self.past/'outbox').mkdir(parents=True)
        for folder in (self.past, self.past/'outbox'):
            (folder/'uploads.lock').touch()
        self.report = self.past/'readout-593-a.failed.log'
        self.report.write_bytes(b'failure')
        pins = {self.report: space._stamp(self.report)}
        payload = scope()
        self.enterContext(patch.object(space.plan, 'TARGET', root))
        self.enterContext(patch.object(space, '_scope', return_value=(pins, payload[:5], payload[-1])))
        self.execute = self.enterContext(patch.object(space.retire_inputs, '_execute'))
        self.preview = dict(launch=space.plan.LAUNCH, seed=True, committed=False,
                            slots=space.SLOTS, total_bytes=space.TOTAL_BYTES, token='a'*64)

    def test_commit_requires_same_inventory_and_empty_readback(self):
        applied = dict(self.preview, committed=True)
        empty = {k: dict(bytes=0, files=0, missing=v['files']) for k, v in space.SLOTS.items()}
        done = dict(self.preview, slots=empty, total_bytes=0)
        self.execute.side_effect = [self.preview, applied, done]
        self.assertEqual(space.retire(None, self.past, [], Mock(), self.preview), applied)
        self.assertEqual([call.args[-1] for call in self.execute.call_args_list], [None, 'a'*64, None])
        self.execute.side_effect = [self.preview]
        with self.assertRaisesRegex(ValueError, 'Changed E593 preview'):
            space.retire(None, self.past, [], Mock(), dict(self.preview, token='b'*64))

    def test_local_failure_change_stops_before_commit(self):
        self.execute.return_value = self.preview

        def change():
            if guard.call_count == 4:  # after the preview, immediately before applying
                self.report.write_bytes(b'changed rejection')

        guard = Mock(side_effect=change)
        with self.assertRaisesRegex(ValueError, 'Changed E593 evidence'):
            space.retire(None, self.past, [], guard, self.preview)
        self.assertEqual(self.execute.call_count, 1)
        self.assertIsNone(self.execute.call_args.args[-1])

    def test_refuse_another_attempt_or_unexpected_backup(self):
        with self.assertRaisesRegex(ValueError, 'Unexpected measurement'):
            space.retire(None, self.past.parent/'wrong', [], Mock())
        (self.past/'outbox/uploads.json').write_bytes(b'{}')
        with self.assertRaisesRegex(ValueError, 'unexpected training archive'):
            space.retire(None, self.past, [], Mock())
        self.assertFalse(self.execute.called)


class RejectedInputs(unittest.TestCase):
    def setUp(self):
        self.payload = scope()
        key, _, inputs, archive, _, _, protected = self.payload
        self.paths = {space.retire_inputs.d.directory_for(key, n): n for n in ('0', '1', 'inputs')}
        self.files = {(slot, 'inputs.tar.gz'): archive for slot in self.paths.values()}
        for slot, markers in protected.items():
            self.files.update({(slot, path): digest for path, digest in (markers | inputs).items()})
        self.files['0', 'other.pt'] = 'not a deployment input'
        self.removed = []
        self.tamper = False

    def run_worker(self, token=None):
        # The real bounded worker handles scope, comparison, preview token
        # and all rechecks. Model only the Linux filesystem calls in memory.
        self.payload[5] = token
        cmd = space.retire_inputs._command(self.payload)
        source = shlex.split(cmd)[2]
        base, invoke = source.rsplit('\nmain(', 1)
        remote = {}
        fake_os = SimpleNamespace(O_DIRECTORY=1, O_RDONLY=2, O_NOFOLLOW=4,
                                  open=lambda path, flags: self.paths[path], close=lambda fd: None,
                                  listdir=lambda fd: [], unlink=self.remove)
        with patch.dict(sys.modules, os=fake_os, fcntl=SimpleNamespace(LOCK_EX=2, LOCK_NB=4, flock=Mock())):
            exec(base, remote)
        remote.update(canonical=lambda *_: None, identity=self.ident, verify=self.verify,
                      parent=lambda root, name: nullcontext((root[0], name, 'unused')))
        out = StringIO()
        with redirect_stdout(out):
            exec('main('+invoke, remote)
        return json.loads(out.getvalue())

    def ident(self, slot, path):
        return (slot, path, self.files[slot, path], 10)

    def verify(self, root, path, expected):
        slot = root[0]
        if (slot, path) not in self.files:
            return None
        if self.files[slot, path] != expected:
            raise RuntimeError('Changed remote file')
        return self.ident(slot, path)

    def remove(self, path, dir_fd):
        self.removed.append((dir_fd, path))
        del self.files[dir_fd, path]
        if self.tamper:
            self.files['1', 'reports/readout-593-b.log'] = 'replaced'

    def test_only_original_deployment_inputs_and_seed_removed(self):
        preview = self.run_worker()
        self.assertFalse(self.removed)
        self.assertEqual(self.run_worker(preview['token']), dict(preview, committed=True))
        self.assertEqual(self.run_worker()['total_bytes'], 0)
        self.assertEqual(len(self.removed), 17)
        self.assertIn(('0', 'other.pt'), self.files)
        for slot, protected in self.payload[-1].items():
            for path, digest in protected.items():
                self.assertEqual(self.files[slot, path], digest)

    def test_failed_marker_and_original_error_are_mandatory(self):
        preview = self.run_worker()
        for name in ('reports/readout-593-b.log', 'reports/readout-593-b.exit', 'jobs.json', 'lanes.json'):
            with self.subTest(name=name), patch.dict(self.files):
                self.files['1', name] = sha256(b'0\n').hexdigest()
                with self.assertRaises(RuntimeError):
                    self.run_worker(preview['token'])
                del self.files['1', name]
                with self.assertRaises(RuntimeError):
                    self.run_worker(preview['token'])
        self.assertFalse(self.removed)

    def test_cannot_extend_failure_exception_to_other_plans_or_paths(self):
        for index, change in [(0, '0'*64), (2, dict(self.payload[2], extra='f'*64)), (4, False), (6, {})]:
            self.payload = scope()
            self.payload[index] = change
            with self.assertRaisesRegex(RuntimeError, 'Unrecognized rejected'):
                self.run_worker()
        self.assertFalse(self.removed)

    def test_marker_changed_during_retirement_stops_further_unlinks(self):
        self.tamper = True
        with self.assertRaisesRegex(RuntimeError, 'Terminal marker changed'):
            self.run_worker(self.run_worker()['token'])
        self.assertEqual(len(self.removed), 1)


if __name__ == '__main__':
    unittest.main()
