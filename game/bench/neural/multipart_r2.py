"""Single-operator multipart PUT of one immutable queue payload.

The caller serializes attempts for an object. Only the upload binding persists.
Returning means a payload exists, never that it may be published: the operator
still verifies every byte and the archive through QueueArchive.accept_external.
"""
import base64
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from datetime import datetime, timezone
from hashlib import md5, sha256
import json
import os
from pathlib import Path
import re
import tempfile
from typing import Callable
from urllib.parse import parse_qs, urlsplit

from checkpoint_archive import MAX_BYTES, _code


PART_SIZE = 8 * 1024**2
TTL = 600


@dataclass(frozen=True)
class Prefix:
    previous: Path           # operator's last successfully published archive
    through: list[str]       # SHA-256 through each part of the frozen upload
    guard: Callable
    progress: Callable


def _matching_prefix(archive, key, size, prefix):
    """Use only complete, byte-identical ranges from this job's preceding step."""
    if prefix is None:
        return None, 0
    through = prefix.through
    if (len(through) != (size + PART_SIZE - 1) // PART_SIZE
            or not all(isinstance(s, str) and re.fullmatch('[0-9a-f]{64}', s) for s in through)
            or not key.endswith('/' + through[-1] + '.tar.gz')):
        raise ValueError('Invalid frozen prefix hashes')
    step = key.split('/')[-2]
    path = prefix.previous
    if not step.isdecimal() or int(step) <= 1 or not path.exists():
        return None, 0
    if path.is_symlink() or not path.is_file():
        raise ValueError('Invalid prior archive path')
    prefix.guard()
    record = archive._marker(int(step) - 1)
    if record['complete'] or record['step'] != int(step) - 1:
        raise ValueError('Unexpected previous backup')
    if not record['etag'] or path.stat().st_size != record['size']:
        return None, 0
    count, h = 0, sha256()
    with path.open('rb') as source:
        for index, data in enumerate(iter(lambda: source.read(PART_SIZE), b'')):
            h.update(data)
            if index == count and count < size // PART_SIZE and len(data) == PART_SIZE:
                if h.hexdigest() == through[index]:
                    count += 1
                elif not count:
                    return None, 0
    if not count or h.hexdigest() != record['sha256']:
        return None, 0
    source = dict(Bucket=archive.bucket, Key=archive._payload(record))
    head = archive.client.head_object(**source)
    if head.get('ETag') != record['etag'] or head.get('ContentLength') != record['size']:
        raise ValueError('Prior R2 payload changed')
    return source, count


def _copy_parts(client, upload, source, numbers, md5s, parallel, prefix):
    """Keep copy authorization on the operator. Never grant access to an older object."""
    def copy(n):
        offset = (n - 1) * PART_SIZE
        try:
            result = client.upload_part_copy(**upload, PartNumber=n, CopySource=source,
                                             CopySourceRange=f'bytes={offset}-{offset+PART_SIZE-1}')
        except Exception as exc:
            # A timeout may have committed this part. Resume always lists
            # and validates the entire remote upload before another write.
            raise OSError('Incomplete R2 copy, reconcile before retry') from exc
        tag = md5s[n-1]
        if result.get('CopyPartResult', {}).get('ETag') not in (tag, f'"{tag}"'):
            raise ValueError('R2 copy checksum mismatch')

    with ThreadPoolExecutor(parallel) as pool:
        for i in range(0, len(numbers), parallel):
            prefix.guard()
            list(pool.map(copy, numbers[i:i+parallel]))
    prefix.guard()


def _identity(response, expected):
    if not isinstance(response, dict) or any(response.get(k) != v for k, v in expected.items()):
        raise ValueError('Mismatched multipart response')


def _state(scope, upload_id):
    if not isinstance(upload_id, str) or not re.fullmatch(r'[A-Za-z0-9._~+/=:-]{1,1024}', upload_id):
        raise ValueError('Invalid multipart upload ID')
    # Check the complete binding on restart, including the service-issued ID.
    raw = json.dumps(dict(scope, UploadId=upload_id), sort_keys=True).encode()
    return json.dumps(dict(UploadId=upload_id, binding=sha256(raw).hexdigest())).encode()


def _remember(path, raw):
    stage = tempfile.NamedTemporaryFile(dir=path.parent, delete=False)
    try:
        with stage:
            stage.write(raw)
            stage.flush()
            os.fsync(stage.fileno())
        # Never replace another upload's ID, even on an unexpected race.
        if os.name == 'nt':
            os.rename(stage.name, path)  # Windows rename is exclusive.
        else:
            os.link(stage.name, path)
    finally:
        Path(stage.name).unlink(missing_ok=True)


def _stored(client, target, size, etag):
    try:
        record = client.head_object(**target)
    except Exception as exc:
        if _code(exc) in ('404', 'NoSuchKey'):
            return False
        raise
    if type(record.get('ContentLength')) is not int or record['ContentLength'] != size:
        raise ValueError('Wrong size for existing multipart payload')
    if etag and record.get('ETag') not in (etag, f'"{etag}"'):
        raise ValueError('Wrong multipart completion ETag')
    return True


def _parts(client, upload, size, md5s):
    """Discover verified holes. Never overwrite a mismatched or ambiguous part."""
    parts = {}
    marker = 0
    while True:
        page = client.list_parts(**upload, **(dict(PartNumberMarker=marker) if marker else {}))
        _identity(page, upload)
        rows = page.get('Parts', [])
        start = page.get('PartNumberMarker', marker)
        if (not isinstance(rows, list) or type(page.get('IsTruncated')) is not bool
                or type(start) is not int or start != marker):
            raise ValueError('Invalid multipart listing')
        for row in rows:
            n = row.get('PartNumber') if isinstance(row, dict) else None
            if type(n) is not int or not marker < n <= len(md5s):
                raise ValueError('Unexpected multipart order or number')
            tag = md5s[n-1]
            if (type(row.get('Size')) is not int or row['Size'] != min(PART_SIZE, size - (n-1)*PART_SIZE)
                    or row.get('ETag') not in (tag, f'"{tag}"')):
                raise ValueError('Multipart length or MD5 mismatch')
            parts[n] = dict(PartNumber=n, ETag=row['ETag'])
            marker = n
        if not page['IsTruncated']:
            return parts
        if (not rows or marker == len(md5s) or type(page.get('NextPartNumberMarker')) is not int
                or page['NextPartNumberMarker'] != marker):
            raise ValueError('Ambiguous next multipart page')


def _grant(client, upload, size, number, checksum):
    offset = (number - 1) * PART_SIZE
    length = min(PART_SIZE, size - offset)
    md5_b64 = base64.b64encode(bytes.fromhex(checksum)).decode('ascii')
    params = dict(upload, PartNumber=number, ContentLength=length, ContentMD5=md5_b64)
    url = client.generate_presigned_url('upload_part', Params=params, ExpiresIn=TTL, HttpMethod='PUT')
    # Reject duplicates, additional grants, redirects and ambiguous URL parsing.
    # Do not include the URL or a parser exception in a diagnostic.
    if not isinstance(url, str) or not re.fullmatch(r'[!-~]{1,4096}', url):
        raise ValueError('Invalid multipart grant')
    try:
        target = urlsplit(url)
        args = parse_qs(target.query, strict_parsing=True, keep_blank_values=True,
                        errors='strict', max_num_fields=8)
        stamp, = args['X-Amz-Date']
        date = datetime.strptime(stamp, '%Y%m%dT%H%M%SZ').replace(tzinfo=timezone.utc)
        credential, = args['X-Amz-Credential']
        signature, = args['X-Amz-Signature']
    except (TypeError, KeyError, ValueError, AttributeError):
        raise ValueError('Invalid multipart grant') from None
    endpoint = getattr(getattr(client, 'meta', None), 'endpoint_url', None)
    if (not url.startswith('https://') or '#' in url
            or not re.fullmatch(r'[a-f0-9]{32}\.r2\.cloudflarestorage\.com', target.netloc)
            or isinstance(endpoint, str) and 'https://' + target.netloc != endpoint.rstrip('/')
            or target.path != '/' + upload['Bucket'] + '/' + upload['Key']
            or args.get('partNumber') != [str(number)] or args.get('uploadId') != [upload['UploadId']]
            or args.get('X-Amz-Algorithm') != ['AWS4-HMAC-SHA256']
            or args.get('X-Amz-Expires') != [str(TTL)]
            or args.get('X-Amz-SignedHeaders') != ['content-length;content-md5;host']
            or not re.fullmatch(r'[a-f0-9]{64}', signature)
            or not re.fullmatch(r'\d{8}T\d{6}Z', stamp)
            or abs((datetime.now(timezone.utc) - date).total_seconds()) > 60
            or not re.fullmatch(r'[A-Za-z0-9]+/' + stamp[:8] + '/auto/s3/aws4_request', credential)):
        raise ValueError('Mismatched multipart grant')
    return dict(number=number, offset=offset, size=length, md5=md5_b64, url=url)


def resume(archive, key, size, digest, md5s, state_path, send_batch, *, parallel=4, prefix=None):
    """Grant only the next batch of missing parts. The callback waits for all."""
    if type(parallel) is not int or not 1 <= parallel <= 12:
        raise ValueError('Invalid concurrent part count')
    if (type(size) is not int or not 0 < size <= MAX_BYTES or not callable(send_batch)
            or not isinstance(digest, str) or not re.fullmatch('[a-f0-9]{64}', digest)
            or not isinstance(md5s, list) or len(md5s) != (size + PART_SIZE - 1) // PART_SIZE
            or any(not isinstance(m, str) or not re.fullmatch('[a-f0-9]{32}', m) for m in md5s)
            or not isinstance(key, str) or not re.fullmatch(r'[A-Za-z0-9._/-]{1,1024}', key)
            or any(p in ('', '.', '..') for p in key.split('/'))
            or not re.fullmatch(re.escape(archive.root) + r'data/(?:delta-[a-z0-9-]+-)?'
                                r'(?!000000000000)[0-9]{12}/' + digest + r'\.tar\.gz', key)
            or not re.fullmatch('[a-z0-9][a-z0-9.-]{1,61}[a-z0-9]', archive.bucket)):
        raise ValueError('Invalid multipart snapshot')
    path = Path(state_path)
    client, target = archive.client, dict(Bucket=archive.bucket, Key=key)
    md5s = tuple(md5s)
    scope = dict(target, version=1, size=size, part_size=PART_SIZE, md5s=md5s)
    combined = md5(bytes.fromhex(''.join(md5s)), usedforsecurity=False).hexdigest() + '-' + str(len(md5s))
    if path.is_symlink() or path.exists() and (not path.is_file() or path.stat().st_size > 4096):
        raise ValueError('Invalid multipart journal')
    if path.exists():
        raw = path.read_bytes()
        record = json.loads(raw)
        upload_id = record.get('UploadId') if isinstance(record, dict) else None
        if raw != _state(scope, upload_id):
            raise ValueError('Mismatched multipart journal')
        if _stored(client, target, size, combined):
            return
    else:
        if _stored(client, target, size, None):
            return  # A prior single PUT can own this key. Full GET is still mandatory.
        response = client.create_multipart_upload(**target)
        _identity(response, target)
        upload_id = response.get('UploadId')
        _remember(path, _state(scope, upload_id))

    upload = dict(target, UploadId=upload_id)
    source, reusable = _matching_prefix(archive, key, size, prefix)
    expected = set()
    while True:
        parts = _parts(client, upload, size, md5s)
        if not expected.issubset(parts):
            raise OSError('Acknowledged multipart data is missing')
        if reusable:
            copies = [n for n in range(1, reusable+1) if n not in parts]
            if copies:
                _copy_parts(client, upload, source, copies, md5s, parallel, prefix)
                expected = set(parts).union(copies)
                parts = _parts(client, upload, size, md5s)
                if not expected.issubset(parts):
                    raise OSError('Acknowledged R2 copy is missing')
                prefix.progress(copies)
            reusable = 0
        missing = [n for n in range(1, len(md5s)+1) if n not in parts][:parallel]
        if not missing:
            break
        send_batch([_grant(client, upload, size, n, md5s[n-1]) for n in missing])
        expected = set(parts).union(missing)

    if prefix is not None:
        prefix.guard()
    try:
        client.complete_multipart_upload(**upload, MultipartUpload=dict(Parts=list(parts.values())),
                                         IfNoneMatch='*')
    except Exception:
        if not _stored(client, target, size, combined):
            raise
        return  # Completion reached R2 before the acknowledgement was lost.
    if not _stored(client, target, size, combined):
        raise OSError('Missing completed multipart payload')
