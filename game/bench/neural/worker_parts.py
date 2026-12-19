"""Send sealed snapshot ranges from a pinned worker when the link is slow.

The operator owns the upload ID and commits the final object. The worker
sees only the signed ranges it is presently trying. No SSH payload relay.
"""
import base64
import json
import re
import shlex

from checkpoint_archive import MAX_BYTES
from cloud_train import execute
from cloud_vast import command_deadline
import multipart_r2


# Keep an advisory lock until all the outstanding HTTPS calls have returned.
# A reconnect must get the same lock *before* listing any parts. Require a
# lock acknowledgement before sending URLs, so a delayed worker cannot start
# writing *after* a successful reconciliation.
_MANIFEST = """
import fcntl,hashlib,json,sys
from pathlib import Path
p=Path(sys.argv[1])
if p.resolve(strict=True)!=p or not p.is_file():
    raise ValueError('Not a regular snapshot')
with p.open('rb') as f:
    try:
        fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB)
    except BlockingIOError:
        print('busy')
        sys.exit(0)
    parts,through=[],[]
    h=hashlib.sha256()
    if p.stat().st_size!=int(sys.argv[2]):
        raise ValueError('Unexpected size')
    while b:=f.read(int(sys.argv[3])):
        parts.append(hashlib.md5(b).hexdigest())
        h.update(b)
        through.append(h.hexdigest())
    print(json.dumps([h.hexdigest(),parts,through]))
"""

_SEND_PARTS = """
import base64, concurrent.futures as pool, fcntl, hashlib, http.client, json, os, socket, sys
from pathlib import Path
from urllib.parse import urlsplit
def put(part):
    data=os.pread(src.fileno(),part['size'],part['offset'])
    if len(data)!=part['size'] or hashlib.md5(data).digest()!=base64.b64decode(part['md5'],validate=True):
        return False
    url=urlsplit(part['url'])
    if url.scheme!='https' or not url.query:
        return False
    conn=http.client.HTTPSConnection(url.hostname,timeout=90)
    try:
        # A multi-MiB kernel queue can keep draining for minutes after
        # request() returns. Keep outstanding writes small before waiting
        # for the service's final response.
        conn.connect()
        conn.sock.setsockopt(socket.SOL_SOCKET,socket.SO_SNDBUF,262144)
        conn.sock.settimeout(240)
        headers={'Content-Length':str(len(data)),'Content-MD5':part['md5']}
        # Bound a stalled write, not total transit time on a slow uplink.
        chunks=(memoryview(data)[i:i+65536] for i in range(0,len(data),65536))
        conn.request('PUT',url.path+'?'+url.query,body=chunks,headers=headers)
        return conn.getresponse().status==200
    except Exception:
        return False
    finally:
        conn.close()
try:
    p=Path(sys.argv[1])
    if p.resolve(strict=True)!=p or not p.is_file():
        raise ValueError()
    with p.open('rb') as src:
        fcntl.flock(src,fcntl.LOCK_EX|fcntl.LOCK_NB)
        print('locked',flush=True)
        cfg=json.loads(sys.stdin.buffer.read(32769))
        if cfg['path']!=str(p) or not 1<=len(cfg['parts'])<=12:
            raise ValueError()
        with pool.ThreadPoolExecutor(len(cfg['parts'])) as threads:
            pending=[threads.submit(put,part) for part in cfg['parts']]
            while pool.wait(pending,timeout=15).not_done:
                print('waiting',flush=True)
            ok=all(f.result() for f in pending)
    print('accepted' if ok else 'failed',flush=True)
except Exception:
    print('failed',flush=True)
"""


def manifest(ssh, path, size, digest):
    part = multipart_r2.PART_SIZE
    if (not re.fullmatch(r'/tmp/trace7-[0-9a-f]{24}/snapshot(?:-[a-z0-9-]+)?\.tar\.gz', path)
            or type(size) is not int or not 0 < size <= MAX_BYTES or not re.fullmatch('[0-9a-f]{64}', digest)):
        raise ValueError('Invalid snapshot binding')
    raw = execute(ssh, shlex.join(['python', '-IBc', _MANIFEST, path, str(size), str(part)]))
    if raw == 'busy':
        raise BlockingIOError('Prior range upload is still active')
    actual, hashes, through = json.loads(raw)
    if (digest != actual or not isinstance(hashes, list) or len(hashes) != (size+part-1)//part
            or not isinstance(through, list) or len(through) != len(hashes) or through[-1] != digest
            or not all(isinstance(h, str) and re.fullmatch('[0-9a-f]{64}', h) for h in through)
            or not all(isinstance(m, str) and re.fullmatch('[0-9a-f]{32}', m) for m in hashes)):
        raise ValueError('Changed frozen snapshot or part manifest')
    return hashes, through


def _require_authority(check, *args):
    # OSError from a local ledger or deadline file is not a transport failure.
    # Do not let either the range reconciliation or the outer queue retry it.
    try:
        check(*args)
    except (OSError, EOFError) as exc:
        raise RuntimeError('Cannot verify range transfer authority') from exc


def _batch(ssh, path, size, hashes, budget, guard, batch):
    width = multipart_r2.PART_SIZE
    if not 1 <= len(batch) <= 12 or len({row['number'] for row in batch}) != len(batch):
        raise ValueError('Unexpected batch')
    for row in batch:
        i = row['number'] - 1
        if (type(row['number']) is not int or not 0 <= i < len(hashes)
                or type(row['offset']) is not int or row['offset'] != i*width
                or type(row['size']) is not int or row['size'] != min(width, size-i*width)
                or base64.b64encode(bytes.fromhex(hashes[i])).decode('ascii') != row['md5']):
            raise ValueError('Incorrect range grant')
    data = json.dumps(dict(path=path, parts=batch)).encode()
    if len(data) > 32768:
        raise ValueError('Excessive part authorization')
    _require_authority(guard)
    _require_authority(budget.reserve, sum(row['size'] for row in batch))
    with command_deadline(ssh), ssh.get_transport().open_session(timeout=30) as channel:
        channel.settimeout(120)
        channel.exec_command(shlex.join(['python', '-IBc', _SEND_PARTS, path]))
        reader = channel.makefile('rb')
        if reader.readline(32) != b'locked\n':
            raise BlockingIOError('Worker did not acquire range lock')
        _require_authority(guard)
        channel.sendall(data)
        channel.shutdown_write()
        while True:
            line = reader.readline(32)
            if line == b'waiting\n':
                _require_authority(guard)
                continue
            if line != b'accepted\n' or reader.read(1) or channel.recv_exit_status() != 0:
                raise OSError('Worker range transfer incomplete')
            return


def transfer(ssh, budget, guard, archive, key, path, state, size, digest, progress, *,
             parallel=4, previous=None, copied=None):
    _require_authority(guard)
    hashes, through = manifest(ssh, path, size, digest)
    prefix = (multipart_r2.Prefix(previous, through, lambda: _require_authority(guard), copied)
              if previous is not None else None)
    pending = None

    def confirmed():
        nonlocal pending
        if pending is not None:
            progress(pending)
            pending = None

    def upload(batch):
        nonlocal pending
        confirmed()
        numbers = [row['number'] for row in batch]
        try:
            _batch(ssh, path, size, hashes, budget, guard, batch)
        except OSError:
            _require_authority(guard)
            if manifest(ssh, path, size, digest) != (hashes, through):
                raise ValueError('Changed range manifest on reconciliation')
            # No further grants or completion until resume() has re-listed
            # this upload and verified every expected number, size and ETag.
            # A hole raises and leaves retry to the existing bounded queue.
            pending = numbers
        else:
            progress(numbers)
        _require_authority(guard)

    multipart_r2.resume(archive, key, size, digest, hashes, state, upload, parallel=parallel, prefix=prefix)
    confirmed()
