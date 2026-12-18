"""A job exit is a recovery boundary. A transport error is not an exit."""
from contextlib import ExitStack, contextmanager
import json
from pathlib import Path
import re
import time

import cloud_vast as v


class JobFailed(RuntimeError):
    """The worker published a nonzero exit status for a detached job."""


def available(receipt, lease):
    return (lease['market'] == 'on-demand' and lease['deadline'] > time.time()
            and v.watching(receipt)
            and not any(receipt.with_suffix(s).exists() for s in ('.closed', '.closing')))


def check(vast, receipt, lease):
    if not available(receipt, lease):
        raise RuntimeError('Lease unavailable or expired')
    stored = json.loads(receipt.read_bytes())
    if dict(stored, observed=True) != dict(lease, observed=True) or not lease.get('id'):
        raise ValueError('Rental receipt changed')
    # The independent watchdog may have pinned the contract after launch.
    # Record our own positive observation when a short job exits first.
    item = v._observe(vast, stored, receipt)
    if not item or item.get('actual_status') != 'running':
        raise RuntimeError('Worker no longer running')
    v._check_terms(item, lease)
    if not available(receipt, lease):
        raise RuntimeError('Lease expired during inspection')
    return stored


def ticket(lease, scope, fingerprint, workers):
    # The receipt remains in its original directory under the original
    # watchdog. A ticket grants no new spending authority.
    return dict(lease=lease, scope=scope, host=fingerprint, workers=workers)


def claim(vast, root, receipt, scope, folder):
    receipt = receipt.resolve(strict=True)
    if (receipt.name != 'lease.json' or receipt.parent.parent != root
            or not re.fullmatch('attempt-[0-9a-f]{32}', receipt.parent.name)):
        raise ValueError('Expected the original receipt for this experiment')
    lease = json.loads(receipt.read_bytes())
    marker = receipt.with_suffix('.repair')
    data = json.loads(marker.read_bytes())
    if (data['lease'] != lease or data['scope'] != scope or not lease.get('observed')
            or type(lease.get('id')) is not int or not data['host']
            or type(data['workers']) is not int or not 1 <= data['workers'] <= 12):
        raise ValueError('Repair ticket does not match the original worker and plan')
    check(vast, receipt, lease)
    # Only one process can consume this generation. A concurrent claimant
    # must never release a worker now controlled by another driver.
    marker.rename(folder / 'claimed.json')
    return lease, receipt, data['host'], data['workers']


@contextmanager
def session(vast, folder, cmd, disk, image, minutes, ceiling, market, scope, *,
            reuse=None, cushion=.0001):
    from cloud_train import execute
    if reuse is None:
        lease, receipt, offer = v.launch(vast, folder, cmd, disk, image, minutes, ceiling,
                                         market=market, cushion=cushion)
        workers = min(12, int(offer['cpu_cores_effective']) - 2)
        host = None
    else:
        lease, receipt, host, workers = claim(vast, folder.parent, Path(reuse), scope, folder)
        print('reusing', lease['id'], 'original deadline', lease['deadline'], flush=True)
    retained = False
    try:
        with ExitStack() as stack:
            latest = None

            def connection(*, reconnect=False):
                nonlocal host, latest
                ssh = stack.enter_context(v.connect(vast, lease, receipt, reconnect=reconnect or host is not None))
                actual = ssh.get_transport().get_remote_server_key().fingerprint
                if host is not None and actual != host:
                    raise RuntimeError('Worker host key changed')
                host, latest = actual, ssh
                return ssh

            try:
                yield connection, workers
            except JobFailed:
                if latest is None or not available(receipt, lease):
                    raise
                stored = check(vast, receipt, lease)
                probe = 'nvidia-smi --query-gpu=uuid --format=csv,noheader'
                # A failed diagnostics transfer can leave the last session
                # disconnected even though the exit status was conclusive.
                transport = latest.get_transport()
                if not transport or not transport.is_active():
                    connection(reconnect=True)
                if not execute(latest, probe).strip():
                    raise RuntimeError('No GPU after job failure')
                if not available(receipt, lease):
                    raise
                v._write(receipt.with_suffix('.repair'), ticket(stored, scope, host, workers))
                retained = True
                print('worker retained for repair until', lease['deadline'],
                      'resume with --reuse-lease', receipt, flush=True)
                raise
    finally:
        if not retained:
            v.release(vast, receipt)
