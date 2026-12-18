"""Operator-only closure of one drained, stream-fenced predecessor."""
from contextlib import closing
import json
from pathlib import Path
import re
import shlex
import time

import cloud_lease as lease
import cloud_vast as v
import dual_queue as dual
from handoff_budget import _inventory


def _deployment(plans):
    rows, jobs = [], set()
    for root, pin in plans:
        root = Path(root)
        manifest = dual.digest(root / 'jobs.json')
        lanes, key, _ = dual.plan(root)
        if (not re.fullmatch('[a-f0-9]{64}', pin) or key != pin or [len(lane) for lane in lanes] != [1, 1]
                or manifest != dual.digest(root / 'jobs.json')):
            raise ValueError('Unexpected handoff deployment')
        for slot, lane in enumerate(lanes):
            names = [job['name'] for _, job in lane]
            for name in names:
                if name in jobs or not re.fullmatch('[a-z][a-z0-9-]{1,79}', name):
                    raise ValueError('Duplicate or invalid terminal job')
                jobs.add(name)
            rows.append((dual.directory_for(key, str(slot)), manifest, names))
    if len(jobs) != 4:
        raise ValueError('Expected four distinct terminal jobs')
    return rows


# Local files in the worker directories are data, never imported as code.
_CHECK = """
import hashlib,json,os,sys
from pathlib import Path
for folder, expected, jobs in json.loads(sys.argv[1]):
    root = Path(folder)
    manifest = root / 'jobs.json'
    reports = root / 'reports'
    if (root.is_symlink() or reports.is_symlink() or manifest.is_symlink()
            or not manifest.is_file() or manifest.stat().st_size > 8*1024*1024
            or hashlib.sha256(manifest.read_bytes()).hexdigest() != expected
            or any(os.path.lexists(root / name) for name in ('active0', 'active1'))):
        raise RuntimeError('Active or unexpected worker directory')
    for job in jobs:
        path = reports / (job + '.exit')
        if (path.is_symlink() or not path.is_file() or path.stat().st_size > 2
                or path.read_bytes() not in (b'0', b'0\\n')):
            raise RuntimeError('Missing or failed worker exit')
print('idle')
"""


def _idle(ssh, gpu, host, rows):
    transport = ssh.get_transport()
    if not transport or not transport.is_active() or transport.get_remote_server_key().fingerprint != host:
        raise RuntimeError('Original SSH host not confirmed')
    command = shlex.join(['python', '-IBS', '-c', _CHECK, json.dumps(rows)])
    if dual.execute(ssh, command) != 'idle':
        raise RuntimeError('Worker jobs not confirmed idle')
    if dual.execute(ssh, 'nvidia-smi --query-compute-apps=pid --format=csv,noheader,nounits'):
        raise RuntimeError('Active GPU processes on original worker')
    listing = dual.execute(ssh, 'nvidia-smi --query-gpu=uuid,name,utilization.gpu,memory.used '
                                '--format=csv,noheader,nounits')
    ids = set()
    for row in listing.splitlines():
        uid, name, use, memory = map(str.strip, row.split(','))
        if (not re.fullmatch('GPU-[0-9a-fA-F-]{36}', uid) or uid in ids
                or name.removeprefix('NVIDIA GeForce ') != gpu
                or use != '0' or not memory.isdecimal() or int(memory) > 128):
            raise RuntimeError('Unexpected or busy GPU on original worker')
        ids.add(uid)
    if len(ids) != 2:
        raise RuntimeError('Expected two idle devices')


class _OldOnly:
    """Constrain even retries within release() to the exact original ID."""

    def __init__(self, vast, old):
        self.vast = vast
        self.old = old

    def instances(self):
        return self.vast.instances()

    def call(self, method, path, body):
        if (method, path, body) != ('DELETE', 'instances/' + str(self.old['id']), {}):
            raise RuntimeError('Refusing any operation except retirement of the original worker')
        return self.vast.call(method, path, body)


def retire(vast, old_receipt, new_receipt, *, old_id, new_id, host, campaign,
           plans, verify, stopped, commit=False):
    """Inspect the exact pair. Only commit=True authorizes the old release.

    plans contains two (queue root, frozen dual signature) pairs. verify() must
    independently confirm the four terminal archives. stopped() must verify
    the prior controller has exited and cannot start more work. Both must
    return True explicitly. The old stream fence stays in place.
    """
    if (type(commit) is not bool or type(old_id) is not int or type(new_id) is not int
            or old_id == new_id or not callable(stopped) or not callable(verify)):
        raise ValueError('Missing explicit handoff guards')
    before, after = (Path(p).resolve(strict=True) for p in (old_receipt, new_receipt))
    root = before.parent.parent.parent
    now = time.time()
    old, until = v._predecessor(root, before, now)
    new, replacement = v._predecessor(root, after, now)
    token = json.loads(before.with_suffix('.stream').read_bytes())
    if (old['id'] != old_id or new['id'] != new_id or new.get('overlap') != old_id
            or old['machine'] == new['machine'] or old['label'] == new['label']
            or old['submitted'] >= new['submitted'] or until >= replacement
            or token['host'] != host or token['campaign'] != campaign
            or any(p.with_suffix('.project').is_symlink() for p in (before, after))):
        raise RuntimeError('Wrong original lease, stream or replacement')

    def check():
        lease.check_stream(before, token)
        now = time.time()
        if (v._predecessor(root, before, now) != (old, until)
                or v._predecessor(root, after, now) != (new, replacement)
                or stopped() is not True):
            raise RuntimeError('Handoff changed or old controller still active')

    check()
    rows = _deployment(plans)
    _inventory(vast, old, new)
    if verify() is not True:
        raise RuntimeError('Terminal archives not verified')
    check()
    with closing(v.connect(vast, old, before, reconnect=True, fingerprint=host)) as ssh:
        _idle(ssh, old['gpu'], host, rows)
    _inventory(vast, old, new)
    with lease._claim_lock(before):
        check()
    if commit:
        v.release(_OldOnly(vast, old), before)
        if not before.with_suffix('.closed').is_file() or v.owned(vast, old) is not None:
            raise RuntimeError('Could not confirm previous release')
        worker = v.owned(vast, new)
        if (not worker or worker.get('actual_status') != 'running'
                or worker.get('machine_id') != new['machine']
                or v._predecessor(root, after, time.time())[0] != new):
            raise RuntimeError('Replacement no longer healthy')
        v._check_terms(worker, new)
    return dict(retired=commit, original=old_id, replacement=new_id, jobs=sorted(
        name for _, _, names in rows for name in names))
