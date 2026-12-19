"""Local tests of the exact range reader, HTTPS writer and pinned channel."""
import base64
from contextlib import redirect_stdout
from hashlib import md5, sha256
from io import StringIO, BytesIO
import json
import os
from pathlib import Path
import shlex
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import MagicMock, Mock, call, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_parts as parts


class WorkerParts(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.source = Path(tmp.name).resolve() / 'snapshot.tar.gz'
        self.data = b'abcdefghij'
        self.source.write_bytes(self.data)
        self.target = '/tmp/trace7-' + 'f'*24 + '/snapshot.tar.gz'
        self.ssh = MagicMock()
        self.open = self.ssh.get_transport.return_value.open_session
        self.channel = self.open.return_value.__enter__.return_value
        self.channel.recv_exit_status.return_value = 0
        self.guard, self.budget = Mock(), Mock()
        self.width = 8
        self.chunks = [self.data[:8], self.data[8:]]
        self.batch = [dict(number=i+1, size=len(b), offset=i*8,
                           md5=base64.b64encode(md5(b).digest()).decode(),
                           url='https://worker.invalid/bucket/path?secret=' + str(i))
                      for i, b in enumerate(self.chunks)]
        self.hashes = [md5(b).hexdigest() for b in self.chunks]
        p = patch.object(parts.multipart_r2, 'PART_SIZE', 8)
        p.start()
        self.addCleanup(p.stop)
        self.lock = Mock(LOCK_EX=2, LOCK_NB=4)

    def execute(self, ssh, cmd):
        args = shlex.split(cmd)
        self.assertEqual(args[:4], ['python', '-IBc', parts._MANIFEST, self.target])
        output = StringIO()
        with redirect_stdout(output), patch.dict(sys.modules, fcntl=self.lock), \
                patch.object(sys, 'argv', ['-c', str(self.source), *args[4:]]):
            try:
                exec(parts._MANIFEST, {})
            except SystemExit as exc:
                self.assertEqual(exc.code, 0)
        return output.getvalue().strip()

    def test_manifest_checks_every_range_and_busy_reconnect(self):
        def request(digest=sha256(self.data).hexdigest()):
            return parts.manifest(self.ssh, self.target, len(self.data), digest)
        with patch.object(parts, 'execute', self.execute):
            self.assertEqual(request(), (self.hashes, [sha256(self.data[:8]).hexdigest(), sha256(self.data).hexdigest()]))
            with self.assertRaises(ValueError):
                request('a'*64)
            self.lock.flock.side_effect = BlockingIOError()
            with self.assertRaises(BlockingIOError):
                request()
        with patch.object(parts, 'execute') as send:
            self.target += '/../elsewhere'
            with self.assertRaises(ValueError):
                request()
            send.assert_not_called()

    def run_parts(self, source):
        sent = []
        def request(method, url, body, headers):
            pieces = list(body)
            self.assertTrue(all(0 < len(b) <= 65536 for b in pieces))
            sent.append((url, b''.join(pieces), headers['Content-MD5'], headers['Content-Length']))
        connection = Mock()
        connection.request.side_effect = request
        connection.getresponse.return_value.status = 200
        config = json.dumps(dict(path=str(self.source), parts=self.batch)).encode()
        stdin = Mock(buffer=BytesIO(config))
        output = StringIO()
        with redirect_stdout(output), patch.dict(sys.modules, fcntl=self.lock), patch.object(sys, 'stdin', stdin), \
                patch.object(sys, 'argv', ['-c', str(self.source)]), \
                patch('http.client.HTTPSConnection', return_value=connection), \
                patch.object(os, 'pread', side_effect=lambda fd,n,offset: source[offset:offset+n], create=True):
            exec(parts._SEND_PARTS, {})
        return output.getvalue().strip(), sorted(sent)

    def test_unequal_tail_and_corrupt_part(self):
        result, sent = self.run_parts(self.data)
        self.assertEqual(result, 'locked\naccepted')
        self.assertEqual(sent, [(f'/bucket/path?secret={i}', b, self.batch[i]['md5'], str(len(b)))
                                for i,b in enumerate(self.chunks)])
        result, sent = self.run_parts(self.data[:-1] + b'!')
        self.assertEqual(result, 'locked\nfailed')
        self.assertEqual([row[1] for row in sent], [self.data[:8]])
        self.lock.flock.side_effect = BlockingIOError()
        self.assertEqual(self.run_parts(self.data), ('failed', []))

    def send(self, batch):
        parts._batch(self.ssh, self.target, 10, self.hashes, self.budget, self.guard, batch)

    def test_reserve_before_sending_urls_only_on_stdin(self):
        self.open.side_effect = lambda **kw: self.budget.reserve.assert_called_once_with(2) or self.open.return_value
        self.channel.makefile.return_value = BytesIO(b'locked\nwaiting\naccepted\n')
        self.send(self.batch[1:])
        self.assertEqual(self.guard.call_count, 3)
        self.assertEqual(shlex.split(self.channel.exec_command.call_args.args[0])[-1], self.target)
        self.assertNotIn('secret=', self.channel.exec_command.call_args.args[0])
        self.assertEqual(json.loads(self.channel.sendall.call_args.args[0])['parts'], self.batch[1:])

    def test_no_guessed_retries_on_bad_range_or_ambiguous_result(self):
        for batch in [[], [self.batch[0]] * 2, [dict(self.batch[0], offset=1)],
                      [dict(self.batch[1], size=8)], [dict(self.batch[1], md5='other')]]:
            with self.assertRaises(ValueError):
                self.send(batch)
        self.open.assert_not_called()
        self.budget.reserve.assert_not_called()
        for reply in (b'', b'waiting\n', b'failed\n', b'accepted\nextra'):
            self.channel.makefile.return_value = BytesIO(b'locked\n' + reply)
            with self.assertRaises(OSError):
                self.send(self.batch)
        self.assertEqual(self.budget.reserve.call_count, 4)

    def test_no_capability_before_worker_has_locked_the_snapshot(self):
        for reply in (b'', b'failed\n', b'waiting\n', b'accepted\n'):
            self.channel.makefile.return_value = BytesIO(reply)
            with self.assertRaises(BlockingIOError):
                self.send(self.batch)
        self.channel.sendall.assert_not_called()

    def store(self):
        # Exercise the real journal, listing, missing-parts loop and completion.
        self.archive = Mock(root='test/jobs/', bucket='unit-test')
        self.client = self.archive.client
        self.digest = sha256(self.data).hexdigest()
        self.key = self.archive.root + 'data/000000000001/' + self.digest + '.tar.gz'
        self.upload = dict(Bucket=self.archive.bucket, Key=self.key, UploadId='example')
        self.client.create_multipart_upload.return_value = self.upload
        self.events = []
        self.rows = []

        def listed(**upload):
            self.assertEqual(upload, self.upload)
            self.events.append('listed')
            return dict(upload, Parts=self.rows[:], IsTruncated=False)

        def grant(client, upload, size, n, md5):
            self.assertEqual(md5, self.hashes[n-1])
            self.events.append(('grant', n))
            return self.batch[n-1]

        def manifest(ssh, cmd):
            self.events.append('lock')
            return self.execute(ssh, cmd)

        def accept(raw):
            for r in json.loads(raw)['parts']:
                self.rows.append(dict(PartNumber=r['number'], Size=r['size'],
                                      ETag=base64.b64decode(r['md5']).hex()))

        self.client.list_parts.side_effect = listed
        self.channel.sendall.side_effect = accept
        self.channel.makefile.side_effect = lambda mode: BytesIO(b'locked\nfailed\n')
        self.enterContext(patch.object(parts.multipart_r2, '_stored',
                                      side_effect=lambda *a: self.client.complete_multipart_upload.called))
        self.enterContext(patch.object(parts.multipart_r2, '_grant', side_effect=grant))
        self.enterContext(patch.object(parts, 'execute', side_effect=manifest))

    def transfer(self, parallel=4):
        parts.transfer(self.ssh, self.budget, self.guard, self.archive, self.key, self.target,
                       self.source.with_suffix('.journal'), len(self.data), self.digest,
                       lambda ns: self.events.append(('progress', ns)), parallel=parallel)

    def prefix(self, before=b'abcdefghxx'):
        self.store()
        self.key = self.key.replace('000000000001', '000000000002')
        self.upload['Key'] = self.key
        previous = self.source.with_name('prior.tar.gz')
        previous.write_bytes(before)
        record = dict(step=1, sha256=sha256(before).hexdigest(), size=len(before), etag='"old"', complete=False)
        self.archive._marker.return_value = record
        self.archive._payload.return_value = self.archive.root + 'data/000000000001/' + record['sha256'] + '.tar.gz'
        self.client.head_object.return_value = dict(ETag=record['etag'], ContentLength=len(before))
        self.copied = Mock()

        def copy(**args):
            self.assertEqual(args, dict(self.upload, PartNumber=1, CopySourceRange='bytes=0-7',
                                        CopySource=dict(Bucket=self.archive.bucket, Key=self.archive._payload(record))))
            tag = self.hashes[0]
            self.rows.append(dict(PartNumber=1, ETag=tag, Size=self.width))
            return dict(CopyPartResult=dict(ETag='"' + tag + '"'))

        self.client.upload_part_copy.side_effect = copy
        self.channel.makefile.side_effect = lambda mode: BytesIO(b'locked\naccepted\n')
        return previous

    def prefixed_transfer(self, previous):
        parts.transfer(self.ssh, self.budget, self.guard, self.archive, self.key, self.target,
                       self.source.with_suffix('.journal'), len(self.data), self.digest,
                       lambda ns: self.events.append(('progress', ns)), previous=previous, copied=self.copied)

    def test_only_unmatched_tail_uses_worker_and_ledger(self):
        previous = self.prefix()
        self.prefixed_transfer(previous)
        self.archive._marker.assert_called_once_with(1)
        self.copied.assert_called_once_with([1])
        self.assertEqual([e for e in self.events if type(e) is tuple], [('grant', 2), ('progress', [2])])
        self.budget.reserve.assert_called_once_with(2)
        self.client.complete_multipart_upload.assert_called_once()

    def test_copy_timeout_must_resume_by_listing_before_any_worker_grant(self):
        previous = self.prefix()
        ack = self.client.upload_part_copy.side_effect
        def interrupted(**args):
            ack(**args)
            raise TimeoutError('lost copy acknowledgement')
        self.client.upload_part_copy.side_effect = interrupted
        with self.assertRaisesRegex(OSError, 'Incomplete R2 copy'):
            self.prefixed_transfer(previous)
        self.budget.reserve.assert_not_called()
        self.client.complete_multipart_upload.assert_not_called()
        self.prefixed_transfer(previous)
        self.client.upload_part_copy.assert_called_once()
        self.budget.reserve.assert_called_once_with(2)
        self.client.complete_multipart_upload.assert_called_once()

    def test_local_data_must_match_whole_verified_previous_archive(self):
        previous = self.prefix()
        previous.write_bytes(b'abcdefghzz')  # identical prefix, different tail
        self.prefixed_transfer(previous)
        self.client.upload_part_copy.assert_not_called()
        self.budget.reserve.assert_called_once_with(10)

    def test_changed_r2_source_or_wrong_copy_and_missing_range_refuse_publication(self):
        previous = self.prefix()
        self.client.head_object.return_value['ETag'] = 'changed'
        with self.assertRaisesRegex(ValueError, 'Prior R2 payload changed'):
            self.prefixed_transfer(previous)
        self.client.upload_part_copy.assert_not_called()
        self.client.head_object.return_value['ETag'] = '"old"'
        self.client.upload_part_copy.side_effect = None
        self.client.upload_part_copy.return_value = dict(CopyPartResult=dict(ETag='corrupt'))
        with self.assertRaisesRegex(ValueError, 'copy checksum'):
            self.prefixed_transfer(previous)
        self.client.upload_part_copy.return_value = dict(CopyPartResult=dict(ETag=self.hashes[0]))
        with self.assertRaisesRegex(OSError, 'copy is missing'):
            self.prefixed_transfer(previous)
        self.copied.assert_not_called()
        self.budget.reserve.assert_not_called()
        self.client.complete_multipart_upload.assert_not_called()

    def test_copy_guard_loss_does_not_grant_a_worker_request(self):
        previous = self.prefix()
        self.guard.side_effect = [None, None, OSError('lease unavailable')]
        with self.assertRaisesRegex(RuntimeError, 'authority'):
            self.prefixed_transfer(previous)
        self.client.upload_part_copy.assert_not_called()
        self.budget.reserve.assert_not_called()
        self.client.complete_multipart_upload.assert_not_called()

    def test_lost_ack_requires_relock_and_verified_listing_before_next_grant_and_commit(self):
        self.store()
        self.transfer(parallel=1)
        self.assertEqual(self.events, ['lock', 'listed', ('grant', 1), 'lock', 'listed',
                                       ('grant', 2), ('progress', [1]), 'lock', 'listed', ('progress', [2])])
        self.assertEqual(self.budget.reserve.call_args_list, [call(8), call(2)])
        self.client.complete_multipart_upload.assert_called_once()

    def test_partial_transfer_defers_to_retry_and_charges_only_the_hole_on_resume(self):
        self.store()
        send = self.channel.sendall.side_effect

        def partial(raw):
            send(raw)
            self.rows.pop()
            raise TimeoutError()

        self.channel.sendall.side_effect = partial
        with self.assertRaisesRegex(OSError, 'missing'):
            self.transfer()
        self.assertEqual(self.events, ['lock', 'listed', ('grant', 1), ('grant', 2), 'lock', 'listed'])
        self.client.complete_multipart_upload.assert_not_called()
        self.channel.sendall.side_effect = send
        self.channel.makefile.side_effect = lambda mode: BytesIO(b'locked\naccepted\n')
        self.transfer()
        self.assertEqual(self.events[6:], ['lock', 'listed', ('grant', 2), ('progress', [2]), 'listed'])
        self.assertEqual(self.budget.reserve.call_args_list, [call(10), call(2)])
        self.client.create_multipart_upload.assert_called_once()
        self.client.complete_multipart_upload.assert_called_once()

    def test_busy_or_changed_file_cannot_trigger_reconciliation(self):
        self.store()
        self.lock.flock.side_effect = [None, BlockingIOError()]
        with self.assertRaises(BlockingIOError):
            self.transfer()
        self.assertEqual(self.events[-1], 'lock')
        self.client.list_parts.assert_called_once()
        self.client.complete_multipart_upload.assert_not_called()

    def test_changed_snapshot_or_part_md5_cannot_bypass_receipt(self):
        self.store()
        self.channel.sendall.side_effect = lambda _: self.source.write_bytes(b'0123456789')
        with self.assertRaisesRegex(ValueError, 'Changed frozen'):
            self.transfer()
        self.client.list_parts.assert_called_once()
        self.client.complete_multipart_upload.assert_not_called()

    def test_corrupt_r2_etag_not_reported_as_confirmed(self):
        self.store()
        self.channel.sendall.side_effect = lambda _: self.rows.append(dict(PartNumber=1, Size=8, ETag='bad'))
        with self.assertRaisesRegex(ValueError, 'MD5'):
            self.transfer()
        self.assertEqual(self.events[-2:], ['lock', 'listed'])
        self.client.complete_multipart_upload.assert_not_called()

    def test_ledger_error_never_becomes_transport_recovery(self):
        self.store()
        self.budget.reserve.side_effect = OSError('ledger unavailable')
        with self.assertRaisesRegex(RuntimeError, 'authority'):
            self.transfer()
        self.assertEqual(self.events.count('lock'), 1)
        self.open.assert_not_called()
        self.client.complete_multipart_upload.assert_not_called()

    def test_guard_failure_during_wait_or_reconciliation_is_final(self):
        self.store()
        for response in (b'locked\nwaiting\n', b'locked\nfailed\n'):
            self.rows.clear()
            self.events.clear()
            self.channel.makefile.side_effect = lambda mode: BytesIO(response)
            self.guard.side_effect = [None, None, None, OSError('lease unavailable')]
            with self.assertRaisesRegex(RuntimeError, 'authority'):
                self.transfer()
            self.assertEqual(self.events.count('lock'), 1)
            self.assertEqual(self.events.count('listed'), 1)
            self.client.complete_multipart_upload.assert_not_called()
