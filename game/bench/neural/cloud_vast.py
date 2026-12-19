"""One bounded rental. Only the local controller handles API keys."""
from contextlib import contextmanager, nullcontext
from contextvars import ContextVar
import errno
import ipaddress
import json
from decimal import Decimal
import math
import os
import re
import socket
import subprocess
import sys
from threading import Lock
import time
from uuid import uuid4


GPUS = ('RTX 4090', 'RTX 5090')
DUAL_CORES = 32
DUAL_RAM_MB = 48000
SUBMISSION_GRACE = 90
RATE_EPS = 1e-9
IMAGE_SECONDS = 60 * 60
OFFLINE_SECONDS = 10 * 60
SSH_SECONDS = 5 * 60
REPORT_SECONDS = 10 * 60
_watch_deadline = ContextVar('watch_deadline', default=None)


class Rejected(RuntimeError):
    """Explicit provider rejection of a new rental, distinct from lost replies."""


class _InventoryUnavailable(RuntimeError):
    """Only a transient project watchdog read. No verified contract status."""

    def __init__(self, retry_after):
        self.retry_after = retry_after


def _bid(offer, cushion):
    if not math.isfinite(cushion) or cushion < .0001:
        raise ValueError('Expected a positive bid cushion in ticks of .0001')
    ticks = Decimal(str(cushion)) * 10000
    if ticks != int(ticks):
        raise ValueError('Expected a whole number of bid ticks')
    return (int(Decimal(str(offer['min_bid'])) * 10000) + int(ticks)) / 10000


def _rate_limit(offer, ceiling, cushion, market):
    # The offer total uses the minimum bid. The actual bid includes an
    # additional tick and the contract has a separate disk charge.
    storage = offer['storage_total_cost']
    total = offer['dph_total']
    costs = [offer['inet_up_cost'], offer['inet_down_cost']]
    if (not math.isfinite(ceiling) or not 0 < total <= ceiling + RATE_EPS or not 0 <= storage <= total
            or not all(0 <= cost <= .02 for cost in costs)):
        raise RuntimeError('Review current rates before renting')
    if market == 'on-demand':
        return total
    if market != 'bid' or not 0 < offer['min_bid'] <= total:
        raise ValueError('Expected a bid or on-demand offer')
    limit = max(total, float(Decimal(str(_bid(offer, cushion))) + Decimal(str(storage))))
    if limit > ceiling + RATE_EPS:
        raise RuntimeError('Bid plus storage exceeds hourly ceiling')
    return limit


def _request(market, gpus):
    if market not in ('bid', 'on-demand'):
        raise ValueError('Unsupported rental market')
    if type(gpus) is not int or gpus not in (1, 2) or gpus == 2 and market != 'on-demand':
        raise ValueError('Expected one GPU or exactly two on-demand GPUs')


def _resources(item, gpus):
    cores, ram = item.get('cpu_cores_effective'), item.get('cpu_ram')
    return (type(cores) in (int, float) and math.isfinite(cores) and cores >= (DUAL_CORES if gpus == 2 else 8)
            and type(ram) in (int, float) and math.isfinite(ram) and ram >= (DUAL_RAM_MB if gpus == 2 else 24000))


def _check_terms(item, lease):
    gpus = lease.get('gpus', 1)
    _request(lease.get('market', 'bid'), gpus)
    limit = lease.get('hourly_limit', lease['rate'] + .0001)
    bid = lease.get('market', 'bid') == 'bid'
    if (item.get('gpu_name') != lease['gpu'] or item.get('num_gpus') != gpus
            or gpus == 2 and (lease['gpu'] not in GPUS or not _resources(item, gpus))
            or 'overlap' in lease and item.get('machine_id') != lease['machine']
            or item.get('is_bid') != bid
            or not 0 < item.get('dph_total', 0) <= limit + RATE_EPS
            or any(not 0 <= item.get(k, 0) <= .02 for k in ('inet_up_cost', 'inet_down_cost'))):
        raise RuntimeError('Unexpected rental terms')


def eligible(offers, hours, *, market='bid', gpus=1):
    _request(market, gpus)
    for o in offers:
        if (o['gpu_name'] not in GPUS or o['num_gpus'] != gpus or o['direct_port_count'] < 1
                or not _resources(o, gpus) or o['cuda_max_good'] < 12.8
                or hours > 1 and o.get('reliability2', 0) < .98
                or o['duration'] < hours * 3600 or o['cpu_arch'] not in ('amd64', 'x86_64')
                or o['verification'] != 'verified' or not 0 <= o['storage_total_cost'] <= o['dph_total']
                or market == 'bid' and (not 0 < o['min_bid'] <= o['dph_total']
                    or abs(o['min_bid'] + o['storage_total_cost'] - o['dph_total']) > .0001)):
            continue
        yield o


class Vast:
    def __init__(self, key):
        import requests
        self.http = requests.Session()
        self.http.trust_env = False
        self.http.headers['Authorization'] = 'Bearer ' + key
        self.ssh_keys = {}

    def call(self, method, path, body=None, version=0):
        # GET is idempotent. In particular a throttled inventory should
        # neither tear down a healthy job nor replay a rental request.
        import requests
        # A project watchdog retries at the outer loop so it keeps checking
        # expiry and explicit release even during a long provider outage.
        until = _watch_deadline.get() if method == 'GET' and path == 'instances' else None
        timeout = (10, 35)
        if until is not None:
            left = until - time.time()
            if left < 1:
                raise _InventoryUnavailable(10)
            timeout = (min(10, left / 3), min(35, left * 2 / 3))
        for attempt in range(5):
            try:
                r = self.http.request(method, f'https://console.vast.ai/api/v{version}/{path}/',
                                      json=body, timeout=timeout, allow_redirects=False)
            except (requests.Timeout, requests.ConnectionError) as exc:
                if until is not None:
                    if isinstance(exc, requests.exceptions.SSLError):
                        raise
                    raise _InventoryUnavailable(15) from exc
                if method != 'GET' or attempt == 4:
                    raise
                time.sleep(8 * (attempt + 1))
                continue
            retry = (method == 'GET' and r.status_code in (408, 429, 500, 502, 503, 504)
                     or method == 'POST' and r.status_code == 429
                     and (path == 'bundles' or re.fullmatch('instances/[0-9]+/ssh', path)))
            if not retry or attempt == 4:
                break
            delay = str(r.headers.get('Retry-After', ''))
            seconds = min(90, max(15 * (attempt + 1), int(delay) if delay.isdigit() else 0))
            if until is not None:
                raise _InventoryUnavailable(seconds)
            time.sleep(seconds)
        renting = method == 'PUT' and path.startswith('asks/')
        if renting and 400 <= r.status_code < 500 and r.status_code not in (408, 409, 425, 429, 499):
            raise Rejected(f'Vast rejected rental HTTP {r.status_code}')
        if not 200 <= r.status_code < 300:
            raise RuntimeError(f'Vast {method} {path} HTTP {r.status_code}')
        data = r.json()
        if data.get('success') is False:
            if renting and not data.get('new_contract'):
                raise Rejected('Vast rejected rental')
            raise RuntimeError(f'Vast rejected {method} {path}')
        return data

    def offers(self, disk, hours, *, market='bid', gpus=1):
        _request(market, gpus)
        body = dict(type=market, verified={'eq': True}, rentable={'eq': True},
                    rented={'eq': False}, gpu_name={'in': list(GPUS)}, num_gpus={'eq': gpus},
                    disk_space={'gte': disk}, allocated_storage=disk, order=[['dph_total', 'asc']], limit=1000)
        if gpus == 2:
            body.update(cpu_cores_effective={'gte': DUAL_CORES}, cpu_ram={'gte': DUAL_RAM_MB})
        rows = self.call('POST', 'bundles', body)['offers']
        result = sorted(eligible(rows, hours, market=market, gpus=gpus),
                        key=lambda o: (o['dph_total'], o['inet_down_cost'], o['inet_up_cost'], -o['cpu_cores_effective']))
        for gpu in GPUS:
            best = next((o for o in result if o['gpu_name'] == gpu), None)
            if best:
                print('lowest', gpu, {k: best.get(k) for k in ('id', 'min_bid', 'dph_total', 'inet_down_cost',
                                                            'inet_up_cost', 'cpu_cores_effective')}, flush=True)
        if not result:
            raise RuntimeError('No usable verified ' + market + ' offer')
        return result

    def instances(self):
        data = self.call('GET', 'instances', version=1)
        if data.get('next_token'):
            raise RuntimeError('Cannot safely reconcile a partial instance list')
        return data['instances']

    def instance(self, lease):
        ident = lease['id']
        item = self.call('GET', f'instances/{ident}')['instances']
        if not isinstance(item, dict) or item.get('id') != ident or item.get('label') != lease['label']:
            raise RuntimeError('Instance identity mismatch')
        return item

    def rent(self, offer, disk, image, label, *, cushion=.0001, market='bid'):
        _request(market, offer.get('num_gpus', 1))
        body = dict(client_id='me', image=image, disk=disk, runtype='ssh_direct',
                    label=label, cancel_unavail=True, env={})
        if market == 'bid':
            body['price'] = _bid(offer, cushion)
        elif market != 'on-demand':
            raise ValueError('Unsupported rental market')
        instance = self.call('PUT', f"asks/{int(offer['id'])}", body)['new_contract']
        if type(instance) is not int or instance <= 0:
            raise RuntimeError('Unknown contract ID')
        return instance


def owned(vast, lease):
    label = lease['label']
    ident = lease.get('id')
    if (not re.fullmatch(r'trace7-neural-[0-9a-f]{32}', label)
            or ident is not None and (type(ident) is not int or ident <= 0)):
        raise ValueError('Not a training lease')
    # A renamed contract must neither be deleted nor mistaken for absent.
    rows = vast.instances()
    if not isinstance(rows, list) or any(type(r.get('id')) is not int or r['id'] <= 0 for r in rows):
        raise RuntimeError('Invalid contract inventory')
    items = [r for r in rows if r.get('label') == label or r['id'] == ident]
    if len(items) > 1 or (items and (items[0].get('label') != label or ident not in (None, items[0]['id']))):
        raise RuntimeError('Ambiguous contract, refusing action')
    return items[0] if items else None


def _write(receipt, lease):
    tmp = receipt.with_suffix('.' + uuid4().hex + '.tmp')
    tmp.write_text(json.dumps(lease))
    tmp.replace(receipt)


def _observe(vast, lease, receipt):
    item = owned(vast, lease)
    if item and not lease.get('observed'):
        # Pin an ID recovered from a lost PUT before any DELETE. After an
        # interruption both label and ID must still match for another try.
        lease.update(id=item['id'], observed=True)
        _write(receipt, lease)
    return item


def release(vast, receipt):
    receipt.with_suffix('.closing').touch()
    absent = 0
    for _ in range(10):
        if receipt.with_suffix('.closed').exists():
            return
        lease = json.loads(receipt.read_bytes())
        try:
            item = _observe(vast, lease, receipt)
            if not item and (lease.get('rejected') or lease.get('observed') and lease.get('id')):
                absent += 1
                if absent >= (2 if lease.get('observed') else 5):
                    receipt.with_suffix('.closed').write_text(str(time.time()))
                    print('released', lease.get('id', 'rejected request'), flush=True)
                    return
            elif item:
                absent = 0
                vast.call('DELETE', 'instances/' + str(item['id']), {})
        except Exception as exc:
            absent = 0
            print('rechecking release', type(exc).__name__, flush=True)
        time.sleep(4)
    raise RuntimeError('Check Vast for ' + lease['label'] + ' immediately')


def _lock_watch(file):
    """The OS drops the watchdog's exclusive lock on process exit."""
    if sys.platform == 'win32':
        import msvcrt
        file.seek(0)
        try:
            msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError as exc:
            if exc.errno != errno.EACCES:
                raise
            return False
    else:
        import fcntl
        try:
            fcntl.flock(file, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return False
    return True


def watching(receipt):
    if not receipt.with_suffix('.ready').is_file():
        return False
    try:
        with receipt.with_suffix('.watch').open('r+b') as guard:
            return not _lock_watch(guard)
    except FileNotFoundError:
        return False


def project_deadline(receipt, lease):
    """The original receipt stays immutable across renewals and queue changes."""
    if receipt is None:
        return lease['deadline']
    path = receipt.with_suffix('.project')
    if not path.exists():
        return lease['deadline']
    grant = json.loads(path.read_bytes())
    until = grant['until']
    if (lease.get('market') != 'on-demand' or not lease.get('observed') or not lease.get('id')
            or grant['lease'] != lease or not math.isfinite(until) or until < lease['deadline']):
        raise ValueError('Project authorization does not match contract')
    return until


def keep_worker(receipt, lease):
    if (lease.get('market') != 'on-demand' or not lease.get('observed') or not lease.get('id')
            or not watching(receipt) or time.time() >= lease['deadline']
            or json.loads(receipt.read_bytes()) != lease
            or any(receipt.with_suffix(s).exists() for s in ('.closing', '.closed'))):
        raise RuntimeError('Need a verified, supervised on-demand worker')
    _write(receipt.with_suffix('.project'), dict(lease=lease, until=lease['deadline']))


def renew(receipt, lease, now):
    """Recheck the budget for this contract before moving its stop time.

    day_reservation charges the prior 24 hours plus the whole prospective
    period, including another traffic allowance. No renewal after expiry.
    """
    until = project_deadline(receipt, lease)
    if (not receipt.with_suffix('.project').exists() or not now < until <= now + 3600
            or any(receipt.with_suffix(s).exists() for s in ('.closing', '.closed'))):
        return until
    for minutes in (360, 180, 60, 15):
        next_stop = now + minutes * 60
        if next_stop <= until:
            break
        try:
            charge = day_reservation(receipt.parent.parent.parent, now, minutes, lease['hourly_limit'],
                                     gpus=lease.get('gpus', 1))
        except RuntimeError:
            continue
        _write(receipt.with_suffix('.project'), dict(lease=lease, until=next_stop, reserved_24h=charge))
        print('renewed', lease['id'], 'through', next_stop, 'reserved', round(charge, 4), flush=True)
        return next_stop
    return until


def watchdog(vast, receipt):
    with receipt.with_suffix('.watch').open('a+b') as guard:
        if not _lock_watch(guard):
            raise RuntimeError('A watchdog already owns this lease')
        _supervise(vast, receipt)


def _supervise(vast, receipt):
    receipt.with_suffix('.ready').touch()
    next_check = 0
    while not receipt.with_suffix('.closed').exists():
        lease = json.loads(receipt.read_bytes())
        now = time.time()
        try:
            deadline = project_deadline(receipt, lease)
        except Exception as exc:
            print('cannot verify project authorization', type(exc).__name__, flush=True)
            deadline = now
        stop = (now >= deadline or receipt.with_suffix('.closing').exists()
                or not lease.get('id') and now >= lease.get('submitted', deadline) + SUBMISSION_GRACE)
        if not stop and lease.get('id') and now >= next_check:
            try:
                ongoing = receipt.with_suffix('.project').is_file() and lease.get('observed') is True
                token = _watch_deadline.set(deadline if ongoing else None)
                try:
                    item = _observe(vast, lease, receipt)
                finally:
                    _watch_deadline.reset(token)
                if item:
                    _check_terms(item, lease)
                if (ongoing or receipt.with_suffix('.repair').exists()) and (
                        not item or item.get('actual_status') != 'running'):
                    stop = True
                elif ongoing and time.time() < deadline:
                    deadline = renew(receipt, lease, time.time())
                next_check = now + 90
            except _InventoryUnavailable as exc:
                print('inventory unavailable, keeping existing deadline', deadline, flush=True)
                next_check = time.time() + exc.retry_after
            except Exception as exc:
                print('cannot verify rental', type(exc).__name__, flush=True)
                stop = True
            stop = stop or time.time() >= deadline or receipt.with_suffix('.closing').exists()
        if stop:
            try:
                release(vast, receipt)
                return
            except RuntimeError as exc:
                # An ambiguous PUT can take longer than the initial release
                # polling window to appear. Keep watching the unique label.
                print(exc, flush=True)
                # A known billed contract needs continued release attempts.
                # .closing forbids handoff or renewal while we reconcile.
                known_project = (lease.get('observed') is True and lease.get('id')
                                 and receipt.with_suffix('.project').is_file())
                if time.time() >= deadline + SUBMISSION_GRACE and not known_project:
                    raise
        time.sleep(10 if stop else min(10, max(0, deadline - time.time())))


def _reserve(folder, lease, *, overlap=None):
    # Serialize the scan and reservation across experiments on this machine.
    # An unresolved receipt remains a blocker after a process restart.
    root = folder.parent.parent
    if root.name != '.neural' or not re.fullmatch('attempt-[a-f0-9]{32}', folder.name):
        raise ValueError('Expected local experiment attempt directory')
    receipt = folder / 'lease.json'
    lock = root / '.vast-reserve'
    lock.mkdir()
    try:
        active = [prior.resolve() for prior in root.glob('*/attempt-*/lease.json')
                  if not prior.with_suffix('.closed').exists()]
        if receipt.exists() or active != ([] if overlap is None else [overlap.resolve()]):
            raise RuntimeError('Resolve existing local rental receipt before launching')
        _write(receipt, lease)
    finally:
        lock.rmdir()
    return receipt


def _recent_rejections(folder, market):
    return _rejected_offers(folder.parent.parent, market)


def _rejected_offers(root, market):
    cutoff = time.time() - 15 * 60
    rejected = set()
    for path in root.glob('*/attempt-*/lease.json'):
        closed = path.with_suffix('.closed')
        if not closed.is_file() or closed.stat().st_mtime < cutoff:
            continue
        previous = json.loads(path.read_bytes())
        # Legacy bid receipts had no explicit rejection flag. A closed offer
        # with no assigned contract can be skipped conservatively as well.
        if (previous.get('market', 'bid') == market and not previous.get('id')
                and (previous.get('rejected') or 'submitted' not in previous)):
            rejected.add(previous.get('offer'))
    return rejected


def _watch(vast, folder, cmd, receipt, lease):
    # A separate local process handles expiry even if the worker or driver hangs.
    with (folder / 'watchdog.log').open('xb') as log:
        watcher = subprocess.Popen([sys.executable, '-B', '-u', *cmd, 'watch', str(receipt)],
                                   stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                   start_new_session=True, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    for _ in range(60):
        if watcher.poll() is not None:
            raise RuntimeError('Watchdog failed before launch')
        if receipt.with_suffix('.ready').exists():
            break
        time.sleep(1)
    else:
        raise RuntimeError('Watchdog did not start')
    # During a handoff launch() repeats the stronger, exact predecessor
    # check immediately after starting this independent watchdog.
    if 'overlap' not in lease and any(str(row.get('label')).startswith('trace7-neural-') for row in vast.instances()):
        raise RuntimeError('Found an existing neural rental')
    if (watcher.poll() is not None or receipt.with_suffix('.closed').exists()
            or receipt.with_suffix('.closing').exists() or time.time() + 45 >= lease['deadline']):
        raise RuntimeError('Insufficient remaining watchdog coverage')


DAILY_LIMIT = 30.0
HANDOFF_LIMIT = 40.0
# One project-wide storage/request allowance per rolling day. At the maximum
# accepted network tariff reserve 62.5 GB per GPU, including image ingress.
R2_RESERVE = 1.0
TRAFFIC_RESERVE = 1.25


def _predecessor(root, receipt, now):
    path = receipt.resolve(strict=True)
    if (path.name != 'lease.json' or path.parent.parent.parent != root.resolve()
            or root.name != '.neural' or not re.fullmatch('attempt-[a-f0-9]{32}', path.parent.name)
            or not path.with_suffix('.project').is_file() or not watching(path)
            or any(path.with_suffix(s).exists() for s in ('.closing', '.closed'))):
        raise RuntimeError('Need an active, supervised project for handoff')
    old = json.loads(path.read_bytes())
    if (old.get('market') != 'on-demand' or old.get('gpus') != 2 or old.get('observed') is not True
            or not re.fullmatch('trace7-neural-[a-f0-9]{32}', old.get('label', ''))
            or any(type(old.get(k)) is not int or old[k] <= 0 for k in ('id', 'machine'))
            or not 0 < old['submitted'] <= now or not 0 < old['rate'] <= old['hourly_limit']
            or not math.isfinite(old['hourly_limit'])):
        raise RuntimeError('Expected an observed dual project lease')
    until = project_deadline(path, old)
    if not now < until <= now + 86400:
        raise RuntimeError('Invalid predecessor deadline')
    return old, until


def _country(row):
    code = str(row.get('geolocation', '')).split(',')[-1].strip().upper()
    return code if re.fullmatch('[A-Z]{2}', code) else None


def _live_country(vast, old):
    rows = vast.instances()
    if not isinstance(rows, list) or any(type(r.get('id')) is not int or r['id'] <= 0 for r in rows):
        raise RuntimeError('Invalid contract inventory')
    items = [r for r in rows if str(r.get('label')).startswith('trace7-neural-') or r['id'] == old['id']]
    if (len(items) != 1 or items[0].get('label') != old['label'] or items[0]['id'] != old['id']
            or items[0].get('machine_id') != old['machine'] or items[0].get('actual_status') != 'running'
            or not _country(items[0])):
        raise RuntimeError('Expected only the healthy original project rental')
    _check_terms(items[0], old)
    return _country(items[0])


def day_reservation(root, now, minutes, rate, *, gpus=1, overlap=None):
    """Charge the whole contract's disk-inclusive hourly rate once, even for two GPUs."""
    _request('on-demand', gpus)
    if not 0 < minutes <= 1440 or not math.isfinite(rate) or rate <= 0:
        raise ValueError('Invalid reservation')
    total = minutes / 60 * rate
    limit = DAILY_LIMIT
    remaining = None
    if overlap is not None:
        # Keep the increment bounded even if the predecessor watchdog
        # independently renews against its ordinary $30 limit.
        if gpus != 2 or total > HANDOFF_LIMIT - DAILY_LIMIT:
            raise RuntimeError('Invalid dual handoff budget')
        old, until = _predecessor(root, overlap, now)
        remaining = overlap.resolve()
        limit = HANDOFF_LIMIT
    total += TRAFFIC_RESERVE * gpus + R2_RESERVE
    for path in root.glob('*/attempt-*/lease.json'):
        prior = json.loads(path.read_bytes())
        if not prior.get('id') or not prior.get('label', '').startswith('trace7-neural-'):
            continue
        closed = path.with_suffix('.closed')
        end = closed.stat().st_mtime if closed.exists() else now
        if remaining is not None and path.resolve() == remaining:
            if prior != old or closed.exists():
                raise RuntimeError('Predecessor changed during handoff')
            # This adds only the remaining term. History and the prior
            # dual traffic allowance are charged once by the usual ledger.
            end = until
            remaining = None
        if end <= now - 86400:
            continue
        begin = max(now - 86400, prior.get('submitted', prior['deadline'] - 3600))
        total += max(0, end - begin) / 3600 * prior.get('hourly_limit', prior['rate'] + .0001)
        count = prior.get('gpus', 1)
        _request(prior.get('market', 'bid'), count)
        total += TRAFFIC_RESERVE * count
    if remaining is not None or not 0 < total <= limit:
        raise RuntimeError('Project daily budget would be exceeded')
    return total


def select_offer(vast, root, disk, minutes, ceiling, *, cushion=.0001, market='bid', gpus=1,
                 overlap=None, min_upload_mbps=None, offer_id=None):
    """Read-only selection against the project ledger, usable while the prior rental is active."""
    _request(market, gpus)
    if offer_id is not None and (overlap is None or type(offer_id) is not int or offer_id <= 0):
        raise ValueError('Expected a positive handoff offer ID')
    if overlap is not None and min_upload_mbps is None:
        min_upload_mbps = 200
    if min_upload_mbps is not None and (type(min_upload_mbps) not in (int, float)
            or not math.isfinite(min_upload_mbps) or min_upload_mbps <= 0):
        raise ValueError('Invalid minimum bandwidth')
    if overlap is not None:
        if gpus != 2 or min_upload_mbps < 200:
            raise ValueError('Handoff requires dual on-demand and at least 200 Mbps both ways')
        old, _ = _predecessor(root, overlap, time.time())
        country = _live_country(vast, old)
    excluded = _rejected_offers(root, market)
    stalled = {int(p.read_text()) for p in root.glob('*/attempt-*/lease.stalled')
               if time.time() - p.stat().st_mtime < 86400}
    # Vast.offers sorts by disk-inclusive hourly price, then transfer rates and cores.
    offer = next((o for o in vast.offers(disk, minutes / 60, market=market, gpus=gpus)
                  if o['id'] not in excluded and o.get('machine_id') not in stalled
                  and o.get('num_gpus', 1) == gpus
                  and (offer_id is None or o['id'] == offer_id)
                  and (overlap is None or (type(o.get('machine_id')) is int and o['machine_id'] > 0
                       and o['machine_id'] != old['machine'] and _country(o) not in (None, country)))
                  and (min_upload_mbps is None or all(type(o.get(k)) in (int, float)
                       and math.isfinite(o[k]) and o[k] >= min_upload_mbps for k in ('inet_up', 'inet_down')))
                  and 0 <= o['inet_down_cost'] <= .02 and 0 <= o['inet_up_cost'] <= .02), None)
    if offer is None:
        raise RuntimeError('No suitable offers outside the recent rejection window')
    return offer, _rate_limit(offer, ceiling, cushion, market)


def launch(vast, folder, cmd, disk, image, minutes, ceiling, *, cushion=.0001, market='bid', gpus=1,
           overlap=None, min_upload_mbps=None, offer_id=None):
    _request(market, gpus)
    root = folder.parent.parent
    if overlap is not None:
        old, _ = _predecessor(root, overlap, time.time())
    elif any(str(row.get('label')).startswith('trace7-neural-') for row in vast.instances()):
        raise RuntimeError('Found an existing neural rental')
    offer, limit = select_offer(vast, root, disk, minutes, ceiling, cushion=cushion, market=market,
                                gpus=gpus, overlap=overlap, min_upload_mbps=min_upload_mbps, offer_id=offer_id)
    lease = dict(label='trace7-neural-' + uuid4().hex, deadline=time.time() + minutes * 60,
                 offer=offer['id'], gpu=offer['gpu_name'], rate=offer['dph_total'], hourly_limit=limit,
                 market=market, gpus=gpus, machine=offer.get('machine_id'))
    if overlap is not None:
        lease['overlap'] = old['id']
    receipt = _reserve(folder, lease, overlap=overlap)
    try:
        lease['reserved_24h'] = day_reservation(root, time.time(), minutes, limit, gpus=gpus, overlap=overlap)
        _watch(vast, folder, cmd, receipt, lease)
        if overlap is not None:
            if (_live_country(vast, old) == _country(offer) or old['machine'] == lease['machine']
                    or _predecessor(root, overlap, time.time())[0] != old or not watching(receipt)):
                raise RuntimeError('Handoff supervision or predecessor changed')
            lease['reserved_24h'] = day_reservation(root, time.time(), minutes, limit, gpus=gpus, overlap=overlap)
            if (time.time() + 45 >= lease['deadline']
                    or any(receipt.with_suffix(s).exists() for s in ('.closing', '.closed'))):
                raise RuntimeError('Insufficient remaining watchdog coverage')
        lease['submitted'] = time.time()
        _write(receipt, lease)
    except BaseException:
        # No PUT could have been sent yet.
        receipt.with_suffix('.closed').touch()
        raise
    try:
        lease['id'] = vast.rent(offer, disk, image, lease['label'], cushion=cushion, market=market)
        _write(receipt, lease)
        if (time.time() >= lease['deadline'] or receipt.with_suffix('.closing').exists()
                or receipt.with_suffix('.closed').exists()):
            raise RuntimeError('Lease expired during submission')
        print('rented', lease, flush=True)
        return lease, receipt, offer
    except BaseException as exc:
        if isinstance(exc, Rejected):
            lease['rejected'] = True
            _write(receipt, lease)
        release(vast, receipt)  # Reconcile a lost PUT response by exact unique label.
        raise


def proxy_endpoint(item):
    """Only the Vast-assigned relay, on a connection with an existing host pin."""
    host = item.get('ssh_host')
    port = str(item.get('ssh_port', ''))
    if (isinstance(host, str) and re.fullmatch(r'ssh[0-9]*\.vast\.ai', host)
            and re.fullmatch('[0-9]{1,5}', port) and 0 < int(port) < 65536):
        return host, int(port)
    return None


# The lease and dual-worker wrappers deliberately take only reconnect=True.
# Scope the preference to one synchronous call in the affected lane. Never
# carry an endpoint forward: connect must validate the new instance response.
_retry_route = ContextVar('retry_route', default=None)


def alternate_route(ssh):
    return vars(ssh).get('_trace7_alternate_route')


def retry_alternate(connect_worker, route):
    token = _retry_route.set(route)
    try:
        return connect_worker(reconnect=True)
    finally:
        _retry_route.reset(token)


class SSHUnavailable(RuntimeError):
    """The shared SSH setup window elapsed before an authorized worker could be reached."""


class PinnedHost:
    def __init__(self, expected):
        self.expected = expected

    def missing_host_key(self, client, hostname, key):
        if not self.expected or key.fingerprint != self.expected:
            raise ValueError('Worker host key changed before authentication')


class _ProgressSocket:
    """Bound silent requests using Paramiko's existing short socket polls.

    Its reader runs even while the caller waits for an exec/subsystem reply
    or exit status. Keepalives are outbound and must not reset that deadline.
    Ordinary SFTP reads already have channel timeouts. Between calls a worker
    can train or wait for the next poll indefinitely without an active timer.
    """
    def __init__(self, sock):
        self._sock = sock
        self._lock = Lock()
        self._waiting = None
        self._blocked = None
        self._stalled = False

    def __getattr__(self, attr):
        return getattr(self._sock, attr)

    @contextmanager
    def waiting(self, seconds):
        with self._lock:
            if self._stalled:
                raise TimeoutError('SSH transport stopped making progress')
            self._waiting = seconds
            self._received = time.monotonic()
        try:
            yield
        finally:
            with self._lock:
                self._waiting = None
                if self._stalled:
                    # A closed channel may otherwise report an apparent exit -1.
                    raise TimeoutError('SSH transport stopped making progress')

    def _abort(self):
        self._stalled = True
        try:
            self._sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
        # Paramiko treats socket.timeout as an ordinary poll and retries it.
        raise ConnectionAbortedError('SSH transport stopped making progress')

    def recv(self, *args):
        try:
            data = self._sock.recv(*args)
        except (TimeoutError, BlockingIOError):
            with self._lock:
                if self._waiting is not None and time.monotonic() - self._received >= self._waiting:
                    self._abort()
            raise
        if data:
            with self._lock:
                self._received = time.monotonic()
        return data

    def send(self, *args):
        # Packetizer.write_all retries socket timeouts even after the channel
        # deadline. Only bound continuous backpressure, never total upload time.
        try:
            sent = self._sock.send(*args)
        except (TimeoutError, BlockingIOError):
            with self._lock:
                now = time.monotonic()
                if self._blocked is None:
                    self._blocked = now
                elif now - self._blocked >= 90:
                    self._abort()
            raise
        self._blocked = None
        return sent


def command_deadline(ssh):
    wire = getattr(ssh.get_transport(), 'sock', None)
    return wire.waiting(120) if isinstance(wire, _ProgressSocket) else nullcontext()


def _transport(sock, **kwargs):
    import paramiko

    class Transport(paramiko.Transport):
        def open_sftp_client(self):
            # Channel timeouts are not set until after SFTP version negotiation.
            with self.sock.waiting(90):
                return super().open_sftp_client()

    client = Transport(_ProgressSocket(sock), **kwargs)
    # Prefer the library's authenticated encryption for long SFTP transfers.
    options = client.get_security_options()
    options.ciphers = sorted(options.ciphers, key=lambda name: (
        name != 'aes256-gcm@openssh.com', name != 'aes128-gcm@openssh.com'))
    return client


def connect(vast, lease, receipt=None, *, reconnect=False, fingerprint=None):
    # Fresh keypair exists only in RAM. Attach to this instance, never the account.
    import paramiko

    # One ephemeral key per controller and contract. Reattaching a public
    # key on every interrupted download can take multiple polling periods.
    keys = vars(vast).get('ssh_keys', {})
    key = keys.get(lease['id'])
    attached = key is not None
    if not attached:
        key = paramiko.RSAKey.generate(3072)
    path = f"instances/{lease['id']}/ssh"
    start = time.time()
    image_deadline = start + IMAGE_SECONDS
    ssh_deadline = start + SSH_SECONDS if reconnect else None
    offline_deadline = None
    report_at = start + REPORT_SECONDS
    changed_at, message = start, None
    last = None
    auth_failed = False
    prefer_proxy = bool(fingerprint) and (os.getenv('TRACE7_VAST_PROXY') == '1'
                                          or vars(vast).get('relay_id') == lease['id'])
    hint = _retry_route.get()
    if reconnect and fingerprint and hint and hint[:2] == (lease['id'], fingerprint):
        prefer_proxy = hint[2]
        print('snapshot reconnect prefers', 'Vast relay' if prefer_proxy else 'direct', flush=True)
    while True:
        # A cold image can spend many minutes on one layer without
        # updating status_msg. Only start the SSH timer once running.
        setup_deadline = ssh_deadline or min(image_deadline, offline_deadline or image_deadline)
        until = min(project_deadline(receipt, lease), setup_deadline)
        if time.time() >= until:
            break
        item = vast.instance(lease)
        now = time.time()
        if now >= until:
            break
        if item:
            _check_terms(item, lease)
            status = item.get('actual_status')
            if status != last:
                print('instance', status, 'after', int(now - start), 's', flush=True)
                last = status
                offline_deadline = now + OFFLINE_SECONDS if status == 'offline' else None
            if status == 'running' and ssh_deadline is None:
                ssh_deadline = now + SSH_SECONDS
            if message != item.get('status_msg'):
                message, changed_at = item.get('status_msg'), now
            if now >= report_at:
                # Don't print untrusted build output or infer a hang from silence.
                print('startup', status, int(now - start), 's, status unchanged for',
                      int(now - changed_at), 's', flush=True)
                report_at = now + REPORT_SECONDS
            # During image startup the daemon can briefly report offline.
            # Wait for direct SSH unless the contract has been stopped.
            if item.get('intended_status') == 'stopped' and item.get('cur_state') == 'stopped':
                raise RuntimeError('Instance unavailable')
            if not attached:
                vast.call('POST', path, dict(ssh_key=key.get_name() + ' ' + key.get_base64()))
                attached = True
            ports = (item.get('ports') or {}).get('22/tcp')
            if status == 'running' and ports:
                ip = ipaddress.ip_address(item['public_ipaddr'])
                port = int(ports[0]['HostPort'])
                if not ip.is_global or not 0 < port < 65536:
                    raise ValueError('Expected public direct SSH address')
                relay = proxy_endpoint(item) if fingerprint else None
                via_proxy = prefer_proxy and relay is not None
                if via_proxy:
                    ip, port = relay
                client = paramiko.SSHClient()
                # First use is always direct. Check the known server key before
                # authenticating on every subsequent transport, including a relay.
                client.set_missing_host_key_policy(PinnedHost(fingerprint) if fingerprint else paramiko.AutoAddPolicy())
                try:
                    client.connect(str(ip), port, username='root', pkey=key, allow_agent=False,
                                   transport_factory=_transport, channel_timeout=30,
                                   look_for_keys=False, timeout=10, banner_timeout=15, auth_timeout=15)
                    channel = client.get_transport()
                    channel.set_keepalive(15)
                    actual = channel.get_remote_server_key().fingerprint
                    if relay or (not fingerprint and proxy_endpoint(item)):
                        client._trace7_alternate_route = (lease['id'], actual, not via_proxy)
                    keys[lease['id']] = key
                    if fingerprint:
                        vast.relay_id = lease['id'] if via_proxy else None
                    print('host', actual, flush=True)
                    return client
                except (OSError, paramiko.SSHException) as exc:
                    print('SSH pending', type(exc).__name__, flush=True)
                    client.close()
                    # A freshly attached key may take one poll to reach a
                    # responsive server. Switching routes cannot accelerate that.
                    auth_failed = isinstance(exc, paramiko.AuthenticationException)
                    if relay and not auth_failed:
                        prefer_proxy = not via_proxy
                        print('retrying pinned SSH', 'via Vast' if prefer_proxy else 'direct', flush=True)
                except ValueError:
                    client.close()
                    raise
        time.sleep(max(0, min(15, until - time.time())))
    # Repeatedly selecting one unreachable host consumes time and transfer
    # allowances. A lease ending during setup is not evidence against a host.
    machine = lease.get('machine')
    if (receipt is not None and setup_deadline < lease['deadline'] and not reconnect
            and type(machine) is int and machine > 0):
        receipt.with_suffix('.stalled').write_text(str(machine))
    reason = ('lease expired' if project_deadline(receipt, lease) <= setup_deadline else 'SSH' if ssh_deadline
              else 'offline' if offline_deadline == setup_deadline else 'image load')
    error = SSHUnavailable if reason == 'SSH' and not auth_failed else RuntimeError
    raise error('No direct SSH within setup window: ' + reason)
