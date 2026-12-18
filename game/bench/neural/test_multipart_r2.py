"""Offline multipart operator tests. No SDK, network or real capabilities."""
import base64
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock
from urllib.parse import urlencode

sys.path.insert(0, str(Path(__file__).resolve().parent))
import multipart_r2 as mp


class Missing(Exception):
    response = {'Error': {'Code': '404'}}


class MultipartTests(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / 'snapshot.multipart'
        self.client = Mock(spec=['meta', 'head_object', 'create_multipart_upload', 'list_parts',
                                 'generate_presigned_url', 'complete_multipart_upload'])
        self.host = 'https://' + '1' * 32 + '.r2.cloudflarestorage.com'
        self.client.meta.endpoint_url = self.host
        self.archive = SimpleNamespace(client=self.client, bucket='test-archive',
                                       root='jobs/v1/replica-a/' + 'a' * 64 + '/')
        self.digest = 'c' * 64
        self.key = self.archive.root + 'data/000000000003/' + self.digest + '.tar.gz'
        self.size = 6 * mp.PART_SIZE + 97
        self.sums = [f'{n:032x}' for n in range(1, 8)]
        self.target = dict(Bucket=self.archive.bucket, Key=self.key)
        self.upload = dict(self.target, UploadId='id~0.1+/=9')
        self.client.head_object.side_effect = Missing()
        self.client.create_multipart_upload.return_value = self.upload
        self.client.list_parts.side_effect = self.page
        self.client.generate_presigned_url.side_effect = self.sign
        self.client.complete_multipart_upload.side_effect = self.complete
        self.stored = {}
        self.batches = []

    def resume(self, send=None, **changes):
        args = dict(archive=self.archive, key=self.key, size=self.size, digest=self.digest,
                    md5s=self.sums, state_path=self.path, send_batch=send or self.send)
        mp.resume(**{**args, **changes})

    def test_rescue_can_change_concurrency_without_reissuing_completed_parts(self):
        self.resume_fail = RuntimeError('interrupted')
        def interrupted(batch):
            self.send(batch[:2])
            raise self.resume_fail

        with self.assertRaises(RuntimeError):
            self.resume(interrupted, parallel=4)
        def wider(batch):
            self.assertEqual([r['number'] for r in batch], [3,4,5,6,7])
            self.send(batch[:4])
            self.send(batch[4:])
        self.resume(wider, parallel=12)
        for value in (0, True, 13):
            with self.assertRaises(ValueError):
                self.resume(parallel=value)

    def page(self, PartNumberMarker=0, **upload):
        self.assertEqual(upload, self.upload)
        parts = [self.stored[n] for n in sorted(self.stored) if n > PartNumberMarker]
        return dict(upload, Parts=parts[:2], IsTruncated=len(parts) > 2,
                    PartNumberMarker=PartNumberMarker,
                    NextPartNumberMarker=parts[1]['PartNumber'] if len(parts) > 2 else 0)

    def sign(self, method, *, Params, ExpiresIn, HttpMethod):
        self.assertEqual((method, ExpiresIn, HttpMethod), ('upload_part', 600, 'PUT'))
        n = Params['PartNumber']
        self.assertNotIn(n, self.stored)
        length = min(mp.PART_SIZE, self.size - (n - 1) * mp.PART_SIZE)
        checksum = base64.b64encode(bytes.fromhex(self.sums[n - 1])).decode()
        self.assertEqual(Params, dict(self.upload, PartNumber=n, ContentLength=length, ContentMD5=checksum))
        stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')
        query = {'X-Amz-Algorithm': 'AWS4-HMAC-SHA256', 'X-Amz-Date': stamp,
                 'X-Amz-Credential': 'EXAMPLE/' + stamp[:8] + '/auto/s3/aws4_request',
                 'X-Amz-Expires': ExpiresIn, 'X-Amz-SignedHeaders': 'content-length;content-md5;host',
                 'X-Amz-Signature': 'ab' * 32, 'partNumber': n, 'uploadId': Params['UploadId']}
        return self.host + '/' + Params['Bucket'] + '/' + Params['Key'] + '?' + urlencode(query)

    def send(self, batch):
        self.assertTrue(1 <= len(batch) <= 4)
        self.batches.append([r['number'] for r in batch])
        for r in batch:
            self.assertEqual(set(r), {'number', 'offset', 'size', 'md5', 'url'})
            n = r['number']
            self.assertNotIn(n, self.stored)
            self.assertEqual(r['offset'], (n - 1) * mp.PART_SIZE)
            self.assertEqual(r['size'], min(mp.PART_SIZE, self.size - r['offset']))
            tag = base64.b64decode(r['md5'], validate=True).hex()
            self.assertEqual(tag, self.sums[n - 1])
            self.stored[n] = dict(PartNumber=n, ETag='"' + tag + '"', Size=r['size'])

    def complete(self, *, MultipartUpload, IfNoneMatch, **upload):
        self.assertEqual(upload, self.upload)
        self.assertEqual(IfNoneMatch, '*')
        self.assertEqual(MultipartUpload, {'Parts': [
            dict(PartNumber=n, ETag='"' + h + '"') for n, h in enumerate(self.sums, 1)]})
        etag = hashlib.md5(b''.join(bytes.fromhex(h) for h in self.sums)).hexdigest()
        self.client.head_object.side_effect = None
        self.client.head_object.return_value = dict(ContentLength=self.size, ETag=f'"{etag}-{len(self.sums)}"')

    def test_resume_holes_across_pages_and_lost_completion_without_overwrite(self):
        def partial(batch):
            self.send([batch[2], batch[0]])
            raise TimeoutError('lost worker')

        with self.assertRaisesRegex(TimeoutError, 'lost worker'):
            self.resume(partial)
        self.assertEqual(self.client.generate_presigned_url.call_count, 4)
        self.client.complete_multipart_upload.assert_not_called()
        self.assertEqual(set(json.loads(self.path.read_bytes())), {'UploadId', 'binding'})
        self.assertNotIn('X-Amz', self.path.read_text())

        def lost_ack(**fields):
            self.complete(**fields)
            raise TimeoutError()

        self.client.complete_multipart_upload.side_effect = lost_ack
        self.resume()
        self.resume()
        self.assertEqual(self.batches, [[3, 1], [2, 4, 5, 6], [7]])
        self.client.create_multipart_upload.assert_called_once_with(**self.target)
        self.client.complete_multipart_upload.assert_called_once()
        self.client.head_object.assert_called_with(**self.target)

    def test_preexisting_object_does_not_issue_grants(self):
        self.client.head_object.side_effect = None
        self.client.head_object.return_value = dict(ContentLength=self.size, ETag='"legacy"')
        self.resume()
        self.client.head_object.return_value['ContentLength'] -= 1
        with self.assertRaises(ValueError):
            self.resume()
        self.client.create_multipart_upload.assert_not_called()
        self.client.generate_presigned_url.assert_not_called()

    def test_exact_multiple_and_delta(self):
        self.upload['Key'] = self.key = self.key.replace('/data/', '/data/delta-previous-')
        self.size, self.sums = 4 * mp.PART_SIZE, self.sums[:4]
        self.resume()
        self.assertEqual(self.stored[4]['Size'], mp.PART_SIZE)
        self.assertEqual(self.batches, [[1, 2, 3, 4]])

    def test_no_blind_retry_when_completion_unconfirmed(self):
        self.client.complete_multipart_upload.side_effect = TimeoutError()
        with self.assertRaises(TimeoutError):
            self.resume()
        self.client.complete_multipart_upload.side_effect = self.complete
        self.resume()
        self.assertEqual(self.client.generate_presigned_url.call_count, 7)
        self.client.head_object.return_value['ETag'] = '"wrong"'
        with self.assertRaises(ValueError):
            self.resume()
        self.client.create_multipart_upload.assert_called_once()

    def test_reject_bad_scope_and_tampered_journal_before_store_calls(self):
        for changes in [dict(size=True), dict(size=0), dict(size=mp.MAX_BYTES + 1),
                        dict(md5s=self.sums[1:]), dict(md5s=['F' * 32] * 7), dict(digest='0' * 64),
                        dict(key=self.key.replace('replica-a', 'other')), dict(key='../' + self.key),
                        dict(key=self.key.replace('000003/', '000000/'))]:
            with self.subTest(keys=list(changes)), self.assertRaises(ValueError):
                self.resume(**changes)
        self.assertFalse(self.client.method_calls)
        with self.assertRaises(TimeoutError):
            self.resume(Mock(side_effect=TimeoutError()))
        self.client.reset_mock()
        for changes in [dict(size=self.size + 1), dict(md5s=list(reversed(self.sums))),
                        dict(key=self.key.replace('000003/', '000004/'))]:
            with self.assertRaises(ValueError):
                self.resume(**changes)
        state = json.loads(self.path.read_bytes())
        self.path.write_text(json.dumps(dict(state, UploadId='alien')))
        with self.assertRaises(ValueError):
            self.resume()
        self.assertFalse(self.client.method_calls)

    def test_reject_unbound_listing_or_bad_part_before_first_grant(self):
        self.client.list_parts.side_effect = None
        row = dict(PartNumber=1, Size=mp.PART_SIZE, ETag=self.sums[0])
        for difference in [dict(Bucket='other'), dict(Key='else'), dict(UploadId='alien'),
                           dict(Parts=[row, row]), dict(Parts=[dict(row, PartNumber=8)]),
                           dict(Parts=[dict(row, PartNumber=True)]), dict(Parts=[dict(row, Size=1)]),
                           dict(Parts=[dict(row, ETag='a' * 32)]), dict(PartNumberMarker=1),
                           dict(Parts=[row], IsTruncated=True, NextPartNumberMarker=2)]:
            self.client.list_parts.return_value = {**self.page(**self.upload), **difference}
            with self.subTest(difference=difference), self.assertRaises(ValueError):
                self.resume()
        self.client.generate_presigned_url.assert_not_called()
        self.client.complete_multipart_upload.assert_not_called()

    def test_worker_success_is_never_authority_for_completion(self):
        def truncated(batch):
            self.send(batch[:-1])

        with self.assertRaises(OSError):
            self.resume(truncated)
        self.assertEqual(self.client.generate_presigned_url.call_count, 4)

        def corrupt(batch):
            self.send(batch)
            self.stored[7]['ETag'] = 'stale'

        with self.assertRaises(ValueError):
            self.resume(corrupt)
        self.client.complete_multipart_upload.assert_not_called()

    def test_unscoped_grants_never_reach_worker_or_errors(self):
        send = Mock()
        for old, new in [('https:', 'http:'), ('https://', 'https://user@'), ('1' * 32, '2' * 32),
                         ('/data/', '/else/'), ('auto', 'us'), ('content-md5', 'content-type'),
                         ('Expires=600', 'Expires=86400'), ('partNumber=1', 'partNumber=2'),
                         ('uploadId=id', 'uploadId=other'), ('uploadId=', 'partNumber=1&uploadId='),
                         ('uploadId=', 'bad%ff&uploadId='), ('uploadId=', '#uploadId=')]:
            self.client.generate_presigned_url.side_effect = (
                lambda *a, **kw: self.sign(*a, **kw).replace(old, new))
            with self.subTest(old=old), self.assertRaises(ValueError) as exc:
                self.resume(send)
            self.assertNotIn('X-Amz', str(exc.exception))
        send.assert_not_called()


if __name__ == '__main__':
    unittest.main()
