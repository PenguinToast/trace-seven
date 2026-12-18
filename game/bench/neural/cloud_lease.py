"""A job exit is a recovery boundary. A transport error is not an exit."""
from contextlib import ExitStack, contextmanager
import errno
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys
import tempfile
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


@contextmanager
def _claim_lock(receipt):
    # Distinct from the live watchdog. Never hold this lock during a remote call.
    with receipt.with_suffix('.claim.lock').open('a+b') as guard:
        if not v._lock_watch(guard):
            raise RuntimeError('Project lease claim in progress')
        yield


def _save_marker(path, record):
    temp = tempfile.NamedTemporaryFile('w', dir=path.parent, delete=False)
    try:
        with temp:
            json.dump(record, temp, allow_nan=False)
            temp.flush()
            os.fsync(temp.fileno())
        os.replace(temp.name, path)
    finally:
        Path(temp.name).unlink(missing_ok=True)


def _owner(claimed, raw):
    return dict(claimed=str(claimed.resolve()), sha256=sha256(raw).hexdigest())


def _stream_token(receipt, campaign, host, claimed, *, handoff=False):
    claimed = Path(claimed).resolve(strict=True)
    if (receipt.name != 'lease.json' or claimed.name != 'claimed.json'
            or receipt.parent.parent.parent != claimed.parent.parent.parent
            or not all(re.fullmatch('attempt-[0-9a-f]{32}', p.parent.name) for p in (receipt, claimed))
            or not isinstance(host, str) or not host or not re.fullmatch('[0-9a-f]{64}', campaign)):
        raise ValueError('Invalid campaign or original claim')
    lease = json.loads(receipt.read_bytes())
    if (not receipt.with_suffix('.project').is_file() or not lease.get('observed')
            or type(lease.get('id')) is not int or not lease['id'] or not available(receipt, lease)):
        raise RuntimeError('Need a supervised project lease')

    def checked(raw):
        data = json.loads(raw)
        if (data['lease'] != lease or data['host'] != host
                or type(data['workers']) is not int or not 1 <= data['workers'] <= 12):
            raise ValueError('Campaign ticket does not match original worker')
        return data

    raw = claimed.read_bytes()
    prior = checked(raw)
    experiment = claimed.parent.parent.name
    if prior.get('experiment', experiment) != experiment:
        raise ValueError('Different campaign predecessor')
    owner = _owner(claimed, raw)
    latest = receipt.with_suffix('.owner')
    # Pre-existing controllers have already consumed a ticket before this
    # fence was introduced. In that case the caller pins their exact claim.
    if os.path.lexists(latest) and json.loads(latest.read_bytes()) != owner:
        raise RuntimeError('A newer controller claimed this worker')
    markers = [receipt.with_suffix(ext) for ext in ('.idle', '.interrupted', '.repair')
               if os.path.lexists(receipt.with_suffix(ext))]
    if len(markers) > 1 or (handoff and not markers):
        raise RuntimeError('Expected a single project handoff')
    if markers:
        marker, = markers
        current = checked(marker.read_bytes())
        if (marker.is_symlink() or current['workers'] != prior['workers']
                or marker.suffix == '.repair'
                or marker.suffix == '.idle' and current['scope'] is not None
                or marker.suffix == '.interrupted' and (
                    current.get('experiment') != experiment or not current['scope']
                    or prior['scope'] is not None and current['scope'] != prior['scope'])):
            raise ValueError('Wrong project handoff ticket')
    return dict(version=1, lease=lease, campaign=campaign, host=host, **owner)


def hold_stream(receipt, campaign_sha, host, claimed):
    """Fence ordinary claims while a campaign overlaps its predecessor's backup."""
    receipt = Path(receipt).resolve(strict=True)
    with _claim_lock(receipt):
        token = _stream_token(receipt, campaign_sha, host, claimed)
        path = receipt.with_suffix('.stream')
        if not os.path.lexists(path):
            _save_marker(path, token)
        elif path.is_symlink() or json.loads(path.read_bytes()) != token:
            raise RuntimeError('Different stream campaign holds this worker')
        return token


def check_stream(receipt, token, *, handoff=False):
    """Check continuing ownership and supervision without renewing the lease."""
    receipt = Path(receipt).resolve(strict=True)
    path = receipt.with_suffix('.stream')
    if (path.is_symlink() or not path.is_file() or json.loads(path.read_bytes()) != token
            or _stream_token(receipt, token['campaign'], token['host'], token['claimed'],
                             handoff=handoff) != token):
        raise RuntimeError('Missing or changed stream hold')


def unhold_stream(receipt, token, *, drained, return_idle=False):
    """Expose a prior handoff or return a consumed idle ticket after a drain."""
    if drained is not True:
        raise RuntimeError('Campaign must finish all uploads before handoff')
    receipt = Path(receipt).resolve(strict=True)
    with _claim_lock(receipt):
        check_stream(receipt, token, handoff=not return_idle)
        if return_idle:
            original = json.loads(Path(token['claimed']).read_bytes())
            if (original.get('scope') is not None or any(os.path.lexists(receipt.with_suffix(s))
                                                         for s in ('.repair', '.idle', '.interrupted'))):
                raise RuntimeError('Expected sole ownership of a clean handoff')
        # If publication fails, the owner fence and original claim still
        # identify the only controller allowed to resume. No waiter can
        # consume an idle ticket while the old hold is still present.
        receipt.with_suffix('.stream').unlink()
        if return_idle:
            _save_marker(receipt.with_suffix('.idle'), original)


def claim(vast, root, receipt, scope, folder, *, follow=False, gpus=1, predecessor=None):
    receipt = receipt.resolve(strict=True)
    project = receipt.with_suffix('.project').is_file()
    if (receipt.name != 'lease.json' or receipt.parent.parent.parent != root.parent
            or (receipt.parent.parent != root and not project)
            or not re.fullmatch('attempt-[0-9a-f]{32}', receipt.parent.name)):
        raise ValueError('Expected the original receipt for this experiment')
    lease = json.loads(receipt.read_bytes())
    if lease.get('gpus', 1) != gpus:
        raise ValueError('Wrong GPU count for this controller')
    if project and os.path.lexists(receipt.with_suffix('.stream')):
        raise RuntimeError('A stream campaign holds this worker')
    interrupted = receipt.with_suffix('.interrupted').is_file()
    if interrupted and not follow:
        raise RuntimeError('Inspect the detached job before another launch')
    if follow and not (project and interrupted):
        raise RuntimeError('Following requires an interrupted project queue')
    idle = project and receipt.with_suffix('.idle').is_file()
    if predecessor is not None and (not idle or follow):
        raise ValueError('An ordered claim requires a clean project handoff')
    marker = receipt.with_suffix('.interrupted' if follow else '.idle' if idle else '.repair')
    if sum((interrupted, idle, receipt.with_suffix('.repair').exists())) > 1:
        raise RuntimeError('Conflicting handoff markers')
    raw = marker.read_bytes()
    data = json.loads(raw)
    if project and not idle and data.get('experiment') != root.name:
        raise ValueError('Repair belongs to a different experiment')
    if (data['lease'] != lease or data['scope'] != (None if idle else scope) or not lease.get('observed')
            or type(lease.get('id')) is not int or not data['host']
            or type(data['workers']) is not int or not 1 <= data['workers'] <= 12):
        raise ValueError('Repair ticket does not match the original worker and plan')
    check(vast, receipt, lease)
    # Only one process can consume this generation. A concurrent claimant
    # must never release a worker now controlled by another driver.
    target = folder / 'claimed.json'
    if project:
        with _claim_lock(receipt):
            if os.path.lexists(receipt.with_suffix('.stream')):
                raise RuntimeError('A stream campaign holds this worker')
            if marker.read_bytes() != raw or not available(receipt, lease):
                raise RuntimeError('Project handoff changed during inspection')
            if predecessor is not None:
                last = json.loads(receipt.with_suffix('.owner').read_bytes())
                # A restart can find its own fence if the operator stopped
                # between publishing the new owner and renaming the ticket.
                if last != predecessor and (last != _owner(target, raw) or os.path.lexists(target)):
                    raise RuntimeError('Different predecessor returned the worker')
            # Fence the old claim before consuming the ticket. A crash between
            # these writes leaves the ticket available for an ordinary retry.
            _save_marker(receipt.with_suffix('.owner'), _owner(target, raw))
            marker.rename(target)
    else:
        marker.rename(target)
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
