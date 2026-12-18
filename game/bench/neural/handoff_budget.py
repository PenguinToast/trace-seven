"""One operator-authorized extension to drain a fenced predecessor.

extend(vast, old_receipt, new_receipt, until) checks live inventory and
returns a quote. Repeat with commit=True to recheck and change only the
predecessor's project deadline. Times are Unix seconds. The stream owner
remains responsible for transfer-only operation and timely release.
"""
import json
import math
from pathlib import Path
import time

import cloud_lease as lease
import cloud_vast as v


def _inventory(vast, old, new):
    rows = vast.instances()
    if not isinstance(rows, list):
        raise RuntimeError('Invalid contract inventory')
    ids = {old['id'], new['id']}
    rows = [r for r in rows if str(r.get('label')).startswith('trace7-neural-') or r.get('id') in ids]
    if len(rows) != 2 or any(type(row.get('id')) is not int for row in rows) or {row['id'] for row in rows} != ids:
        raise RuntimeError('Expected only the two handoff rentals')
    for contract in (old, new):
        row = next(r for r in rows if r['id'] == contract['id'])
        if (row.get('label') != contract['label'] or row.get('machine_id') != contract['machine']
                or row.get('actual_status') != 'running'):
            raise RuntimeError('Worker identity or health changed')
        v._check_terms(row, contract)


def _quote(root, now, active):
    # Same ledger as day_reservation, but both rentals already exist.
    # Price each through its own stop, with no synthetic third reservation.
    history = future = traffic = 0.
    seen = set()
    for path in root.glob('*/attempt-*/lease.json'):
        record = json.loads(path.read_bytes())
        closed = path.with_suffix('.closed')
        if path in active:
            expected, stop = active[path]
            if closed.exists() or expected != record:
                raise RuntimeError('Handoff lease changed')
            seen.add(path)
            end = now
        elif not closed.is_file():
            raise RuntimeError('Unexpected open rental receipt')
        else:
            end = closed.stat().st_mtime
            if (end <= now - 86400 or not record.get('id')
                    or not record.get('label', '').startswith('trace7-neural-')):
                continue
        count = record.get('gpus', 1)
        v._request(record.get('market', 'bid'), count)
        rate = record.get('hourly_limit', record['rate'] + .0001)
        start = record.get('submitted', record['deadline'] - 3600)
        if not (0 < rate < math.inf and 0 < start <= end):
            raise RuntimeError('Invalid ledger terms')
        history += (end - max(now - 86400, start)) / 3600 * rate
        if path in active:
            future += (stop - now) / 3600 * rate
        traffic += count * v.TRAFFIC_RESERVE
    total = history + future + traffic + v.R2_RESERVE
    if seen != active.keys() or not 0 < total <= v.HANDOFF_LIMIT:
        raise RuntimeError('Handoff daily budget would be exceeded or ledger incomplete')
    return dict(history=history, future=future, traffic=traffic, r2=v.R2_RESERVE,
                reserved_24h=total)


def extend(vast, old_receipt, new_receipt, until, *, commit=False):
    """Check or atomically authorize a single extension, never a new rental."""
    if type(commit) is not bool or type(until) not in (int, float) or not math.isfinite(until):
        raise ValueError('Expected absolute deadline and explicit boolean commit')
    before, after = (Path(r).resolve(strict=True) for r in (old_receipt, new_receipt))
    root = before.parent.parent.parent
    old_project = before.with_suffix('.project')
    new_project = after.with_suffix('.project')
    if any(p.is_symlink() for p in (old_project, new_project, before.with_suffix('.stream'))):
        raise ValueError('Expected original project files')
    now = time.time()
    old, current = v._predecessor(root, before, now)
    new, replacement = v._predecessor(root, after, now)
    original = json.loads(old_project.read_bytes())
    if ('handoff_extension' in original or original['until'] != current
            or new.get('overlap') != old['id'] or old['submitted'] >= new['submitted']
            or any(old[key] == new[key] for key in ('id', 'machine', 'label'))):
        raise RuntimeError('Expected an unextended project and its distinct replacement')
    if not current < until <= current + 3 * 3600 or not until < replacement:
        raise ValueError('Extension must add at most three hours and end before replacement expiry')
    token = json.loads(before.with_suffix('.stream').read_bytes())
    lease.check_stream(before, token)
    _inventory(vast, old, new)  # Never hold the claim lock across a remote call.
    # hold_stream has already created this lock. Never create a missing
    # lock or contend with a controller claiming or releasing the fence.
    with before.with_suffix('.claim.lock').open('r+b') as lock:
        if not v._lock_watch(lock):
            raise RuntimeError('Concurrent project claim')
        now = time.time()
        quote = _quote(root, now, {before: (old, until), after: (new, replacement)})
        lease.check_stream(before, token)
        if (v._predecessor(root, before, now) != (old, current)
                or v._predecessor(root, after, now) != (new, replacement)
                or json.loads(old_project.read_bytes()) != original
                or current <= time.time() + 3600):
            raise RuntimeError('Grant changed or watchdog renewal window reached')
        extension = dict(previous=current, until=until, replacement=new['id'],
                         replacement_until=replacement, checked=now, **quote)
        if commit:
            lease._save_marker(old_project, dict(original, until=until, handoff_extension=extension,
                                                 reserved_24h=quote['reserved_24h']))
        return dict(committed=commit, **extension)


def reallocate(vast, old_receipt, new_receipt, until, *, commit=False):
    """Bridge a renewal gap with unused compute from the *same* handoff.

    Both original contracts, full history and their traffic allowances stay
    charged. No new contract, reset of the transfer ledger, or extra funds.
    Require a normal one-hour renewal quote before the proposed stop.
    """
    if type(commit) is not bool or type(until) not in (int, float) or not math.isfinite(until):
        raise ValueError('Expected an absolute deadline and explicit boolean commit')
    before, after = (Path(p).resolve(strict=True) for p in (old_receipt, new_receipt))
    root = before.parent.parent.parent
    closed = before.with_suffix('.closed')
    previous, project = (p.with_suffix('.project') for p in (before, after))
    if (before.name != 'lease.json' or before == after
            or any(p.is_symlink() or not p.is_file() for p in (previous, project, closed))):
        raise ValueError('Missing original grants or closed receipt')
    old = json.loads(before.read_bytes())
    grant, current = json.loads(previous.read_bytes()), json.loads(project.read_bytes())
    original = grant['handoff_extension']
    new, stop = v._predecessor(root, after, time.time())
    ended = closed.stat().st_mtime
    if (old != grant['lease'] or new.get('overlap') != old['id']
            or old['gpus'] != 2 or old['market'] != 'on-demand' or not old['observed']
            or any(old[k] == new[k] for k in ('machine', 'id', 'label'))
            or original['replacement'] != new['id'] or original['replacement_until'] != stop
            or not old['submitted'] < new['submitted'] <= original['checked'] <= ended <= time.time()
            or not ended < original['until'] == grant['until'] < stop
            or 'reallocated' in current or not stop < until <= stop + 2*3600):
        raise RuntimeError('Wrong contract pair or already adjusted')
    rows = [r for r in vast.instances() if r.get('id') in (old['id'], new['id'])
            or str(r.get('label', '')).startswith('trace7-neural-')]
    if (len(rows) != 1 or rows[0].get('id') != new['id'] or rows[0].get('label') != new['label']
            or rows[0].get('actual_status') != 'running'):
        raise RuntimeError('Expected only the healthy replacement')
    v._check_terms(rows[0], new)
    with lease._claim_lock(after):
        now = time.time()
        if (v._predecessor(root, after, now) != (new, stop) or now + 3600 >= stop
                or json.loads(project.read_bytes()) != current or closed.stat().st_mtime != ended
                or json.loads(previous.read_bytes()) != grant or json.loads(before.read_bytes()) != old):
            raise RuntimeError('Changed lease or inside watchdog renewal window')
        unused = (original['until'] - ended) * old['hourly_limit'] / 3600
        extra = (until - stop) * new['hourly_limit'] / 3600
        quote = _quote(root, now, {after: (new, until)})
        if (not 0 < extra <= unused
                or not quote['reserved_24h'] <= original['reserved_24h'] == grant['reserved_24h'] <= v.HANDOFF_LIMIT):
            raise RuntimeError('Cannot increase the handoff reservation')
        normal = v.day_reservation(root, until - 900, 60, new['hourly_limit'], gpus=2)
        result = dict(original=old['id'], previous=stop, until=until, checked=now,
                      unused=unused, extra=extra, projected_renewal=normal, **quote)
        if commit:
            lease._save_marker(project, dict(current, until=until, reallocated=result,
                                             reserved_24h=quote['reserved_24h']))
        return dict(committed=commit, **result)
