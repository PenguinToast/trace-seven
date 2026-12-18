"""Offline checks for controller-side upload grants and detached acknowledgements."""
import base64
from contextlib import redirect_stderr, redirect_stdout
from io import BytesIO, StringIO
import json
from pathlib import Path
import shlex
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, Mock, call, patch
from urllib.parse import urlencode

sys.path.insert(0, str(Path(__file__).resolve().parent))
import direct_r2 as direct


class StoreError(Exception):
    def __init__(self, code):
        self.response = {'Error': {'Code': code}}


class DirectTests(unittest.TestCase):
    def setUp(self):
        self.client = Mock(spec=['generate_presigned_url', 'head_object'])
        self.archive = SimpleNamespace(client=self.client, bucket='test-archive',
                                       root='test/jobs/v1/rate-b/' + 'a' * 64 + '/')
        self.digest = 'b' * 64
        self.key = self.archive.root + 'data/000000000002/' + self.digest + '.tar.gz'
        self.size = 4097
        self.md5 = '0123456789abcdef' * 2
        self.checksum = base64.b64encode(bytes.fromhex(self.md5)).decode('ascii')
        self.directory = '/tmp/trace7-' + 'd' * 24
        self.file = 'snapshot-rate-b-2-' + self.digest + '.tar.gz'
        self.host = 'c' * 32 + '.r2.cloudflarestorage.com'
        self.params = {
            'X-Amz-Algorithm': 'AWS4-HMAC-SHA256',
            'X-Amz-Credential': 'EXAMPLE/20261218/auto/s3/aws4_request',
            'X-Amz-Date': '20261218T010203Z',
            'X-Amz-Expires': str(direct.TTL),
            'X-Amz-SignedHeaders': 'content-length;content-md5;host;if-none-match',
            'X-Amz-Signature': 'd0' * 32,
        }
        self.client.generate_presigned_url.return_value = self.url()
        self.budget, self.ssh = Mock(), MagicMock()
        self.open = self.ssh.get_transport.return_value.open_session
        self.channel = self.open.return_value.__enter__.return_value
        self.channel.makefile.return_value = BytesIO(b'queued\n')
        self.channel.recv_exit_status.return_value = 0

    def url(self, params=None):
        endpoint = f'https://{self.host}/{self.archive.bucket}/{self.key}'
        return endpoint + '?' + urlencode(self.params if params is None else params)

    def authorize(self):
        return direct.authorize(self.client, self.archive.bucket, self.key, self.size, self.md5)

    def send(self, **changes):
        args = dict(key=self.key, directory=self.directory, filename=self.file, size=self.size,
                    digest=self.digest, md5=self.md5)
        return direct.send(self.ssh, self.budget, self.archive, **{**args, **changes})

    def test_signs_one_conditional_put_with_exact_size_and_content_md5(self):
        self.assertEqual(self.authorize(), (self.url(), self.checksum))
        expected = dict(Bucket=self.archive.bucket, Key=self.key, ContentLength=self.size,
                        ContentMD5=self.checksum, IfNoneMatch='*')
        self.client.generate_presigned_url.assert_called_once_with(
            'put_object', Params=expected, HttpMethod='PUT', ExpiresIn=direct.TTL)

    def test_rejects_unsigned_ambiguous_or_redirected_grants(self):
        url = self.url()
        invalid = [url.replace('https:', 'http:'), url.replace(self.host, self.host + '.invalid'),
                   url.replace(self.key, 'other.tar.gz'), url + '#fragment']
        for key, value in self.params.items():
            invalid.extend((self.url({k: v for k, v in self.params.items() if k != key}),
                            url + '&' + urlencode({key: value})))
        invalid.extend(self.url({**self.params, name: value}) for name, value in (
            ('X-Amz-SignedHeaders', 'content-length;content-md5;host'),
            ('X-Amz-SignedHeaders', 'content-length;host;if-none-match'),
            ('X-Amz-SignedHeaders', 'content-md5;host;if-none-match'),
            ('X-Amz-Credential', 'EXAMPLE/20261218/auto/sts/aws4_request'),
            ('X-Amz-Signature', 'abc'), ('X-Amz-Date', 'invalid'),
            ('X-Amz-Expires', str(direct.TTL + 1))))
        for n, candidate in enumerate(invalid):
            with self.subTest(case=n), self.assertRaises(ValueError) as failure:
                self.client.generate_presigned_url.return_value = candidate
                self.send()
            self.assertNotIn(self.host, str(failure.exception))
        self.budget.reserve.assert_not_called()
        self.open.assert_not_called()

    def test_invalid_job_step_and_path_fail_before_signing(self):
        for bad in [dict(key=self.key.replace('rate-b', 'rate-c')), dict(key=self.key.replace('data/', 'complete/')),
                    dict(key=self.key.replace('000000000002', '000000000000')),
                    dict(key=self.key.replace('000000000002', 'unscoped/000000000002')),
                    dict(digest='a' * 64), dict(filename='../snapshot.tar.gz'),
                    dict(directory=self.directory + '/..'), dict(size=0), dict(size=True),
                    dict(size=direct.MAX_BYTES + 1), dict(md5=self.md5[:-1])]:
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                self.send(**bad)
        self.client.generate_presigned_url.assert_not_called()
        self.budget.reserve.assert_not_called()
        self.open.assert_not_called()

    def test_capability_only_on_stdin_and_budget_reserved_before_session(self):
        self.open.side_effect = lambda **kw: (self.budget.reserve.assert_called_once_with(self.size)
                                               or self.open.return_value)
        attempt = self.send()
        self.assertRegex(attempt, r'^put-[0-9a-f]{32}\.status$')
        command, = self.channel.exec_command.call_args.args
        self.assertEqual(shlex.split(command), ['python', '-IBc', direct._SEND])
        self.assertNotIn(self.host, command)
        self.assertNotIn(self.params['X-Amz-Signature'], command)
        self.channel.sendall.assert_called_once()
        cfg = json.loads(self.channel.sendall.call_args.args[0])
        self.assertEqual(cfg, dict(path=self.directory + '/' + self.file, attempt=attempt, url=self.url(),
                                   digest=self.digest, size=self.size, md5=self.checksum))
        self.channel.shutdown_write.assert_called_once()
        self.client.head_object.assert_not_called()

    def test_delta_key_scoped_and_budget_failure_does_not_start_worker(self):
        self.key = self.key.replace('data/', 'data/delta-rate-b-')
        self.client.generate_presigned_url.return_value = self.url()
        self.budget.reserve.side_effect = RuntimeError('limit')
        with self.assertRaisesRegex(RuntimeError, 'limit'):
            self.send()
        self.client.generate_presigned_url.assert_called_once()
        self.open.assert_not_called()

    def test_worker_echo_of_capability_never_reaches_log_or_exception(self):
        for code, reply in ((0, self.url()), (1, self.url()), (0, self.url() * 5)):
            self.channel.recv_exit_status.return_value = code
            self.channel.makefile.return_value = BytesIO(reply.encode())
            log = StringIO()
            with redirect_stdout(log), redirect_stderr(log), self.assertRaises(OSError) as error:
                self.send()
            output = log.getvalue() + str(error.exception)
            self.assertNotIn(self.host, output)
            self.assertNotIn(self.params['X-Amz-Signature'], output)
        self.assertEqual(self.budget.reserve.call_args_list, [call(self.size)] * 3)

    def test_poll_rechecks_ownership_and_only_waits_for_missing_object(self):
        head = self.client.head_object
        head.side_effect = [StoreError('404'), StoreError('NoSuchKey'), dict(ContentLength=self.size)]
        check = Mock()
        with patch.object(direct.time, 'sleep') as sleep:
            direct.wait(self.archive, self.key, self.size, check=check)
        self.assertEqual(head.call_args_list, [call(Bucket=self.archive.bucket, Key=self.key)] * 3)
        self.assertEqual(check.call_count, 2)
        self.assertEqual(sleep.call_count, 2)
        for error, outcome in [(StoreError, StoreError('AccessDenied')),
                               (ValueError, dict(ContentLength=self.size - 1))]:
            head.side_effect = [outcome]
            with self.assertRaises(error):
                direct.wait(self.archive, self.key, self.size)

    def test_timeout_and_failed_guard_stop_polling(self):
        self.client.head_object.side_effect = StoreError('404')
        with patch.object(direct.time, 'sleep') as sleep:
            with self.assertRaises(TimeoutError):
                direct.wait(self.archive, self.key, self.size, seconds=0)
            with self.assertRaisesRegex(RuntimeError, 'lost lease'):
                direct.wait(self.archive, self.key, self.size,
                            check=Mock(side_effect=RuntimeError('lost lease')))
            sleep.assert_not_called()
