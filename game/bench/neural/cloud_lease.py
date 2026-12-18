"""A job exit is a recovery boundary. A transport error is not an exit."""
from contextlib import ExitStack, contextmanager
import errno
import json
from pathlib import Path
import re
import sys
import time

import cloud_vast as v


class JobFailed(RuntimeError):
    """The worker published a nonzero exit status for a detached job."""


def transport_error(error):
    if isinstance(error, (FileNotFoundError, FileExistsError, PermissionError)):
        return False
    if isinstance(error, (EOFError, OSError)):
        return True
    # Support offline tooling without importing the optional SSH package.
    ssh_error = getattr(sys.modules.get('paramiko'), 'SSHException', None)
    return isinstance(ssh_error, type) and isinstance(error, ssh_error)


def _disconnected(error):
    """Narrower than the retry policy. Exclude local I/O, authentication and key errors."""
    return (isinstance(error, (EOFError, ConnectionError, TimeoutError))
            or isinstance(error, OSError) and error.errno in (
                errno.ENETUNREACH, errno.EHOSTUNREACH, errno.ENETDOWN, errno.ENOTCONN)
            or type(error) is getattr(sys.modules.get('paramiko'), 'SSHException', None))


def available(receipt, lease):
    return (lease['market'] == 'on-demand' and v.project_deadline(receipt, lease) > time.time()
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


def claim(vast, root, receipt, scope, folder, *, follow=False, gpus=1):
    receipt = receipt.resolve(strict=True)
    project = receipt.with_suffix('.project').is_file()
    if (receipt.name != 'lease.json' or receipt.parent.parent.parent != root.parent
            or (receipt.parent.parent != root and not project)
            or not re.fullmatch('attempt-[0-9a-f]{32}', receipt.parent.name)):
        raise ValueError('Expected the original receipt for this experiment')
    lease = json.loads(receipt.read_bytes())
    if lease.get('gpus', 1) != gpus:
        raise ValueError('Wrong GPU count for this controller')
    interrupted = receipt.with_suffix('.interrupted').is_file()
    if interrupted and not follow:
        raise RuntimeError('Inspect the detached job before another launch')
    if follow and not (project and interrupted):
        raise RuntimeError('Following requires an interrupted project queue')
    idle = project and receipt.with_suffix('.idle').is_file()
    marker = receipt.with_suffix('.interrupted' if follow else '.idle' if idle else '.repair')
    if sum((interrupted, idle, receipt.with_suffix('.repair').exists())) > 1:
        raise RuntimeError('Conflicting handoff markers')
    data = json.loads(marker.read_bytes())
    if project and not idle and data.get('experiment') != root.name:
        raise ValueError('Repair belongs to a different experiment')
    if (data['lease'] != lease or data['scope'] != (None if idle else scope) or not lease.get('observed')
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
            reuse=None, cushion=.0001, until_done=False, follow=False, gpus=1):
    if until_done and market != 'on-demand':
        raise ValueError('Ongoing work requires on-demand service')
    if follow and reuse is None:
        raise ValueError('Cannot follow a job on a new rental')
    if reuse is None:
        lease, receipt, offer = v.launch(vast, folder, cmd, disk, image, minutes, ceiling,
                                         market=market, cushion=cushion, gpus=gpus)
        workers = min(12, int(offer['cpu_cores_effective']) - 2)
        host = None
    else:
        lease, receipt, host, workers = claim(vast, folder.parent, Path(reuse), scope, folder,
                                              follow=follow, gpus=gpus)
        print('reusing', lease['id'], 'protected until', v.project_deadline(receipt, lease), flush=True)
    with manage(vast, folder, lease, receipt, scope, host, workers, until_done=until_done) as job:
        yield job


@contextmanager
def manage(vast, folder, lease, receipt, scope, host, workers, *, until_done=False, attached=None):
    """Supervise one queue on an acquired contract, including a detached job."""
    from cloud_train import execute
    retained = False
    lost = None
    try:
        with ExitStack() as stack:
            latest = attached

            def connection(*, reconnect=False):
                nonlocal host, latest, lost
                try:
                    ssh = stack.enter_context(v.connect(vast, lease, receipt, reconnect=reconnect or host is not None,
                                                        fingerprint=host))
                    actual = ssh.get_transport().get_remote_server_key().fingerprint
                except Exception as err:
                    if _disconnected(err) or isinstance(err, v.SSHUnavailable):
                        lost = err
                    raise
                if host is not None and actual != host:
                    raise RuntimeError('Worker host key changed')
                host, latest = actual, ssh
                if until_done and not receipt.with_suffix('.project').exists():
                    lease.update(check(vast, receipt, lease))
                    v.keep_worker(receipt, lease)
                return ssh

            def park(*, failed, uncertain=False):
                nonlocal lost
                if latest is None or not available(receipt, lease):
                    return
                stored = check(vast, receipt, lease)
                probe = 'nvidia-smi --query-gpu=uuid --format=csv,noheader'
                # A failed diagnostics transfer can leave the last session
                # disconnected even though the exit status was conclusive.
                transport = latest.get_transport()
                if not transport or not transport.is_active():
                    connection(reconnect=True)
                try:
                    devices = execute(latest, probe)
                except Exception as err:
                    # An SSH transport may appear active after its last
                    # channel has failed. The probe has no side effects.
                    if not transport_error(err):
                        raise
                    client = connection(reconnect=True)
                    try:
                        devices = execute(client, probe)
                    except Exception as retry:
                        if _disconnected(retry):
                            lost = retry
                        raise
                if not devices.strip():
                    raise RuntimeError('No GPU at job boundary')
                if not available(receipt, lease):
                    return
                publish(stored, failed, uncertain)

            def publish(stored, failed, uncertain):
                nonlocal retained
                suffix = '.interrupted' if uncertain else '.repair' if failed else '.idle'
                marker = receipt.with_suffix(suffix)
                handoff = ticket(stored, scope if failed else None, host, workers)
                if failed and receipt.with_suffix('.project').exists():
                    handoff['experiment'] = folder.parent.name
                v._write(marker, handoff)
                retained = True
                if uncertain:
                    print('worker retained, check detached job before resuming', receipt, flush=True)
                    return
                print('worker retained for', 'repair' if failed else 'next queue',
                      'protected until', v.project_deadline(receipt, stored),
                      'resume with --reuse-lease', receipt, flush=True)

            try:
                if attached is not None:
                    if not host or attached.get_transport().get_remote_server_key().fingerprint != host:
                        raise RuntimeError('Worker host key changed')
                    lease.update(check(vast, receipt, lease))
                    if until_done and not receipt.with_suffix('.project').exists():
                        v.keep_worker(receipt, lease)
                yield connection, workers
            except JobFailed:
                park(failed=True)
                raise
            except Exception:
                # No exit status means the command may still be running.
                # Keep the instance supervised, but do not grant a new launch.
                if receipt.with_suffix('.project').exists():
                    park(failed=True, uncertain=True)
                raise
            else:
                if receipt.with_suffix('.project').exists():
                    if latest is None:
                        connection()
                    park(failed=False)
    except Exception as err:
        # Wait for the controller (including both lanes) to unwind first.
        # Only an error from the SSH boundary above can take this path.
        # The dual setup wrapper chains its original exception to JobFailed.
        project = receipt.with_suffix('.project')
        if (not retained and lost is not None
                and (err is lost or isinstance(err, JobFailed) and err.__cause__ is lost)
                and host and scope and project.is_file() and available(receipt, lease)
                and not any(receipt.with_suffix(s).exists() for s in ('.idle', '.repair', '.interrupted'))):
            stored = check(vast, receipt, lease)
            now = time.time()
            until = v.project_deadline(receipt, stored)
            v.day_reservation(receipt.parent.parent.parent, now, (until-now)/60,
                              stored.get('hourly_limit', stored['rate'] + .0001), gpus=stored.get('gpus', 1))
            if (project.is_file() and available(receipt, stored)
                    and v.project_deadline(receipt, stored) == until):
                publish(stored, True, True)
        raise
    finally:
        if not retained:
            v.release(vast, receipt)
