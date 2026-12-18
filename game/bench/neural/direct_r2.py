"""Authorize one write of a frozen snapshot. Only the operator can publish receipts."""
import base64
import json
import re
import shlex
from urllib.parse import parse_qs, urlsplit

from checkpoint_archive import MAX_BYTES
from cloud_vast import command_deadline
import time
from uuid import uuid4
from checkpoint_archive import _code

TTL = 600

# Transport the short-lived capability only on stdin of an authenticated,
# pinned channel. Never include it in an argv, journal, error or worker log.
_SEND = """
import hashlib, base64, http.client, sys, json, os, socket
from urllib.parse import urlsplit
from pathlib import Path
def send(cfg, report):
    p=Path(cfg['path'])
    if not p.is_file() or p.resolve(strict=True)!=p:
        raise ValueError()
    url=urlsplit(cfg['url'])
    with p.open('rb') as src:
        if os.fstat(src.fileno()).st_size!=cfg['size']:
            raise ValueError()
        h=hashlib.sha256()
        while data:=src.read(1024**2):
            h.update(data)
        if h.hexdigest()!=cfg['digest']:
            raise ValueError()
        src.seek(0)
        con=http.client.HTTPSConnection(url.hostname, timeout=90)
        try:
            con.connect()
            con.sock.setsockopt(socket.SOL_SOCKET,socket.SO_SNDBUF,262144)
            con.sock.settimeout(240)
            con.putrequest('PUT',url.path+'?'+url.query,skip_accept_encoding=True)
            con.putheader('Content-MD5',cfg['md5'])
            con.putheader('Content-Length',str(cfg['size']))
            con.putheader('If-None-Match','*')
            con.endheaders()
            remaining=cfg['size']
            while remaining:
                chunk=src.read(min(65536,remaining))
                if not chunk:
                    raise ValueError()
                con.send(chunk)
                remaining-=len(chunk)
                if not remaining or (cfg['size']-remaining)%(1024**2)==0:
                    report.write(str(cfg['size']-remaining)+' ')
                    report.flush()
            return con.getresponse().status
        finally:
            con.close()
cfg=json.loads(sys.stdin.buffer.read(8193))
ack=Path(cfg['path']).with_name(cfg['attempt'])
with ack.open('x') as report:
    pid=os.fork()
    if pid:
        print('queued',flush=True)
        os._exit(0)
    os.setsid()
    with open(os.devnull,'r+b') as null:
        for fd in range(3):
            os.dup2(null.fileno(),fd)
    try:
        result=send(cfg,report)
    except BaseException as exc:
        result=type(exc).__name__
    report.write('result='+str(result)+'\\n')
    report.flush()
    os.fsync(report.fileno())
"""


def authorize(client, bucket, key, size, md5):
    """Require signed overwrite protection, exact size and a transport checksum."""
    if (not re.fullmatch(r'[A-Za-z0-9._/-]{1,1024}', key)
            or any(p in ('', '.', '..') for p in key.split('/'))
            or not key.endswith('.tar.gz') or type(size) is not int or not 0 < size <= MAX_BYTES
            or not isinstance(md5, str) or not re.fullmatch(r'[a-f0-9]{32}', md5)):
        raise ValueError('Invalid upload binding')
    checksum = base64.b64encode(bytes.fromhex(md5)).decode('ascii')
    params = dict(Bucket=bucket, Key=key, ContentLength=size, ContentMD5=checksum, IfNoneMatch='*')
    url = client.generate_presigned_url('put_object', Params=params, ExpiresIn=TTL, HttpMethod='PUT')
    target = urlsplit(url)
    args = parse_qs(target.query, keep_blank_values=True)
    if (target.scheme != 'https' or target.fragment
            or not all(len(args.get(k, [])) == 1 and re.fullmatch(pattern, args[k][0])
                       for k, pattern in [('X-Amz-Signature', '[a-f0-9]{64}'),
                                          ('X-Amz-Credential', r'[A-Za-z0-9]+/\d{8}/auto/s3/aws4_request'),
                                          ('X-Amz-Date', r'\d{8}T\d{6}Z')])
            or not re.fullmatch(r'[a-f0-9]{32}\.r2\.cloudflarestorage\.com', target.netloc)
            or target.path != '/' + bucket + '/' + key or args.get('X-Amz-Expires') != [str(TTL)]
            or args.get('X-Amz-SignedHeaders') != ['content-length;content-md5;host;if-none-match']
            or args.get('X-Amz-Algorithm') != ['AWS4-HMAC-SHA256']):
        raise ValueError('Missing R2 object or header binding')
    return url, checksum


def send(ssh, budget, archive, key, directory, filename, size, digest, md5):
    if (not re.fullmatch(r'/tmp/trace7-[0-9a-f]{24}', directory)
            or not re.fullmatch(r'snapshot(?:-[a-z0-9-]+)?\.tar\.gz', filename)
            or not re.fullmatch('[0-9a-f]{64}', digest)
            or not re.fullmatch(re.escape(archive.root) + r'data/(?:delta-[a-z0-9-]+-)?'
                                r'(?!000000000000)[0-9]{12}/' + digest + r'\.tar\.gz', key)):
        raise ValueError('Invalid frozen snapshot')
    url, checksum = authorize(archive.client, archive.bucket, key, size, md5)
    attempt = 'put-' + uuid4().hex + '.status'
    data = json.dumps(dict(attempt=attempt, path=directory + '/' + filename, url=url, digest=digest,
                           size=size, md5=checksum)).encode()
    if len(data) > 8192:
        raise ValueError('Excessive upload parameters')
    budget.reserve(size)
    with command_deadline(ssh), ssh.get_transport().open_session(timeout=30) as channel:
        channel.settimeout(120)
        channel.exec_command('python -IBc ' + shlex.quote(_SEND))
        channel.sendall(data)
        channel.shutdown_write()
        response = channel.makefile('rb').read(1025)
        if len(response) > 1024 or channel.recv_exit_status() != 0:
            raise OSError('Worker upload interrupted')
    if response.strip() != b'queued':
        raise OSError('Detached upload did not acknowledge launch')
    return attempt


def stored(archive, key, size):
    try:
        head = archive.client.head_object(Bucket=archive.bucket, Key=key)
    except Exception as exc:
        if _code(exc) in ('404', 'NoSuchKey'):
            return False
        raise
    if head.get('ContentLength') != size:
        raise ValueError('Unexpected R2 upload size')
    return True


def wait(archive, key, size, *, seconds=1200, check=None):
    # Keep waiting across SSH failures. A successful HEAD alone never
    # authorizes a restore or a marker. Both still need operator readback.
    deadline = time.monotonic() + seconds
    while True:
        if stored(archive, key, size):
            return
        if check:
            check()
        if time.monotonic() >= deadline:
            raise TimeoutError('R2 upload has not completed')
        time.sleep(5)
