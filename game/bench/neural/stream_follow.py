"""Run a fresh dual plan after an existing project worker hands back both GPUs.

No rental, renewal or release operations. Reuse the original project
watchdog and traffic ledger. On failure leave the claim, immutable uploads
and detached jobs intact for inspection and reattachment on the same host.
"""
import argparse
from contextlib import contextmanager, ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shlex
import sys
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
import dual_queue as d
from stream_queue import Schedule, jobs_for


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def wait_for_space(ssh, guard, schedule, *, minimum=12_000_000_000):
    """A chained handoff can coincide with several immutable snapshots.

    Let the independent uploader finish while the operator still owns
    the stream. Only measured free bytes can admit the next deployment.
    """
    waiting = False
    while True:
        guard()
        free = int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))
        if waiting or free < minimum:
            schedule.queue.check()
        if free >= minimum:
            guard()
            return
        pending = schedule.queue.pending_bytes
        if not pending:
            # The final upload may have completed during the df round trip.
            guard()
            check(int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1')) >= minimum,
                  'Insufficient space for outputs and pending snapshots')
            guard()
            return
        if not waiting:
            print('Waiting for snapshot space', free, 'free bytes,', pending, 'pending', flush=True)
            waiting = True
        time.sleep(5)


def _layout(root, key):
    from stream_space import PLANNING
    if root.name in (*PLANNING, 'cloud-forecast-e907', 'cloud-tempo-e983', 'cloud-credit-e991', 'cloud-anchor-e1010',
                     'cloud-cache-e1027', 'cloud-context-e1047', 'cloud-placement-e1056', 'cloud-sweep-e1100', 'cloud-age-e1115',
                     'cloud-sustain-e1148', 'cloud-lag-e1165', 'cloud-route-e1174', 'cloud-grow-e1201', 'cloud-reach-e1239', 'cloud-stitch-e1259',
                     'cloud-ascent-e1268', 'cloud-summit-e1293', 'cloud-traverse-e1343', 'cloud-advance-e1442', 'cloud-voyage-e1505', 'cloud-line-e1534', 'cloud-sequence-e1276', 'cloud-unroll-e1278', 'cloud-outlook-e1351', 'cloud-cadence-e1304'):
        if root.name in PLANNING:
            import fork_plan
            reader = fork_plan.readers(fork_plan.ROOTS.index(root.name))
        elif root.name == 'cloud-stitch-e1259':
            import stitch_results as reader
        elif root.name == 'cloud-cadence-e1304':
            import cadence_results as reader
        elif root.name == 'cloud-outlook-e1351':
            import outlook_results as reader
        elif root.name == 'cloud-unroll-e1278':
            import unroll_results as reader
        elif root.name == 'cloud-sequence-e1276':
            import sequence_results as reader
        elif root.name == 'cloud-traverse-e1343':
            import traverse_results as reader
        elif root.name == 'cloud-advance-e1442':
            import advance_results as reader
        elif root.name == 'cloud-voyage-e1505':
            import voyage_results as reader
        elif root.name == 'cloud-line-e1534':
            import line_results as reader
        elif root.name == 'cloud-summit-e1293':
            import summit_results as reader
        elif root.name == 'cloud-ascent-e1268':
            import ascent_results as reader
        elif root.name == 'cloud-reach-e1239':
            import reach_results as reader
        elif root.name == 'cloud-grow-e1201':
            import grow_results as reader
        elif root.name == 'cloud-route-e1174':
            import route_results as reader
        elif root.name == 'cloud-lag-e1165':
            import lag_results as reader
        elif root.name == 'cloud-sustain-e1148':
            import sustain_results as reader
        elif root.name == 'cloud-age-e1115':
            import age_results as reader
        elif root.name == 'cloud-sweep-e1100':
            import sweep_results as reader
        elif root.name == 'cloud-placement-e1056':
            import placement_results as reader
        elif root.name == 'cloud-context-e1047':
            import context_results as reader
        elif root.name == 'cloud-cache-e1027':
            import cache_results as reader
        elif root.name == 'cloud-anchor-e1010':
            import anchor_results as reader
        elif root.name == 'cloud-credit-e991':
            import credit_results as reader
        elif root.name == 'cloud-tempo-e983':
            import tempo_results as reader
        else:
            import forecast_results as reader
        spec = reader.protocol()
        plan = reader.plan
        check(key == spec.launch and plan.fingerprint(list(plan.read_plan(root))) == spec.manifest,
              'Expected the sealed '+root.name.split('-')[1]+' assignment')
    groups, signature, payload = d.plan(root)
    check(key == signature and len(groups) == 2 and all(groups), 'Expected two pinned, nonempty lanes')
    # d.plan validates dependencies and cache ownership. Recover the original
    # jobs.json order used by queue_pack even when the lanes are interleaved.
    ordered = sorted((entry for lane in groups for entry in lane), key=lambda item: item[0])
    check([i for i, _ in ordered] == list(range(len(ordered))), 'Invalid pinned job indices')
    return groups, [spec for _, spec in ordered], payload


def pinned(root, key):
    _, jobs, payload = _layout(root, key)
    return jobs, payload


def selection(folder, receipt, key, instance):
    root = folder.parent
    check(re.fullmatch(r'attempt-[0-9a-f]{32}', folder.name)
          and receipt.name == 'lease.json' and receipt.parent.parent.parent == root.parent
          and root.parent == Path('.neural').resolve() and root.name.startswith('cloud-'),
          'Expected a project receipt and attempt under this checkout')
    lease = json.loads(receipt.read_bytes())
    check(lease['id'] == instance and lease['gpus'] == 2 and lease['observed']
          and receipt.with_suffix('.project').is_file() and d.lease.available(receipt, lease),
          'Wrong or unavailable project lease')
    check(not (root / 'jobs.json').is_symlink(), 'Unexpected queue symlink')
    pinned(root, key)
    return dict(lease=d.digest(receipt), plan=key, attempt=folder.name, project=root.name)


def _require_head(earlier, prior):
    """Only the first attempt in a --then campaign can publish a claim."""
    path = earlier / 'sequence.json'
    check(not path.is_symlink(), 'Unexpected predecessor sequence symlink')
    if not path.exists():
        return
    entries = json.loads(path.read_bytes())
    check(isinstance(entries, list) and len(entries) > 1 and all(
        isinstance(e, dict) and isinstance(e.get('identity'), dict)
        and e['identity'].get('lease') == prior['lease'] for e in entries),
        'Invalid predecessor sequence')
    matches = [i for i, entry in enumerate(entries) if
               (entry['identity'].get('project'), entry['identity'].get('attempt')) ==
               (prior['project'], prior['attempt'])]
    check(len(matches) == 1 and entries[matches[0]].get('sha256') == prior['sha256']
          and entries[matches[0]]['identity'].get('plan') == prior['plan'],
          'Predecessor selection does not match its sequence')
    if matches[0] != 0:
        head = entries[0]['identity']
        check(re.fullmatch(r'cloud-[a-z0-9-]+', str(head.get('project')))
              and re.fullmatch(r'attempt-[0-9a-f]{32}', str(head.get('attempt'))),
              'Invalid predecessor sequence head')
        first = earlier.parent.parent / head['project'] / head['attempt']
        raise RuntimeError(f'{earlier} is a --then member without its own claim. '
                           f'Use the campaign head --after {first} and a fresh attempt if already pinned.')


def predecessor(folder, receipt, instance, earlier, *, require_head=True):
    """Internal staging and --then links follow adjacent plans, not claims."""
    pin = earlier / 'selection.json'
    check(earlier.parent != folder.parent and not pin.is_symlink(), 'Expected another queued experiment')
    raw = pin.read_bytes()
    prior = json.loads(raw)
    # A predecessor can itself have a predecessor. Pin its entire
    # selection, but only this adjacent claim needs to be consumed.
    prior.pop('after', None)
    expected = selection(earlier, receipt, prior['plan'], instance)
    check(expected == prior, 'Different predecessor selection or lease')
    result = dict(expected, sha256=sha256(raw).hexdigest())
    if require_head:
        _require_head(earlier, result)
    return result


def wait_turn(folder, receipt, instance, earlier):
    prior = predecessor(folder, receipt, instance, earlier)
    claimed = earlier / 'claimed.json'
    print('Waiting for prior claim', earlier.name, flush=True)
    while not claimed.exists():
        # selection.json may have appeared before the campaign was bound.
        _require_head(earlier, prior)
        check(d.lease.available(receipt, json.loads(receipt.read_bytes()))
              and d.digest(receipt) == prior['lease'] and receipt.with_suffix('.project').is_file()
              and not any(receipt.with_suffix(s).exists() for s in ('.repair', '.interrupted')),
              'Prior claim unavailable')
        time.sleep(5)
    check(not claimed.is_symlink() and predecessor(folder, receipt, instance, earlier) == prior,
          'Predecessor changed while queued')
    return d.lease._owner(claimed, claimed.read_bytes())


def staging_bases(folder, receipt, instance, after):
    """Use up to four pinned earlier packages, newest first. Never read training outputs."""
    if not after:
        return []
    prior = json.loads((folder / 'selection.json').read_bytes())['after']
    check(prior == predecessor(folder, receipt, instance, after, require_head=False), 'Prior inputs changed')
    return check_bases(folder, receipt, instance, after, prior)


def check_bases(folder, receipt, instance, after, prior):
    """Walk an authenticated predecessor chain, before claim and again at staging."""
    bases = []
    while True:
        bases.append((after.parent, prior['plan']))
        if len(bases) >= 4:
            break
        raw = (after / 'selection.json').read_bytes()
        check(sha256(raw).hexdigest() == prior['sha256'], 'Earlier input selection changed')
        prior = json.loads(raw).get('after')
        if not prior:
            break
        # More distant ancestors are optional. A removed cache should
        # not make an otherwise independent later experiment unusable.
        if (not re.fullmatch(r'cloud-[a-z0-9-]+', prior.get('project', ''))
                or not re.fullmatch(r'attempt-[0-9a-f]{32}', prior.get('attempt', ''))):
            break
        candidate = folder.parent.parent / prior['project'] / prior['attempt']
        if (candidate.resolve() != candidate or not (candidate / 'selection.json').is_file()
                or not (candidate.parent / 'inputs.tar.gz').is_file()):
            break
        check(prior == predecessor(after, receipt, instance, candidate, require_head=False), 'Earlier input plan changed')
        after = candidate
    return bases


def sequence(folder, key, after, then):
    plans = [(folder, key), *then]
    check(len({p.parent for p, _ in plans}) == len(plans) == len({k for _, k in plans})
          and (not after or after.parent not in {p.parent for p, _ in plans}),
          'Expected distinct experiments in a linear sequence')
    return [(p, k, plans[i-1][0] if i else after) for i, (p, k) in enumerate(plans)]


def pin_sequence(plans, receipt, instance, *, write):
    """Keep each original attempt and bind the entire list to a single lease claim."""
    head = plans[0][0]
    resuming = (head / 'claimed.json').exists()
    entries = []
    for target, signature, previous in plans:
        identity = selection(target, receipt, signature, instance)
        if previous:
            identity['after'] = predecessor(target, receipt, instance, previous, require_head=target == head)
        pin = target / 'selection.json'
        check(not pin.is_symlink(), 'Unexpected selection symlink')
        if pin.exists():
            check(json.loads(pin.read_bytes()) == identity, 'Changed schedule or lease')
        else:
            check(write and not resuming and not any(p.name != 'uploads.lock' for p in target.iterdir()),
                  'Unknown working directory')
            d.lease._save_marker(pin, identity)
        entries.append(dict(identity=identity, sha256=d.digest(pin)))

    for target, _, _ in plans:
        path = target / 'sequence.json'
        check(not path.is_symlink(), 'Unexpected sequence symlink')
        if path.exists():
            check(len(plans) > 1 and json.loads(path.read_bytes()) == entries,
                  'Changed sequence or owner')
        elif len(plans) > 1:
            check(write and not resuming and all(p.name in ('selection.json', 'uploads.lock')
                                                for p in target.iterdir()),
                  'Cannot regroup a claimed or active plan')
        if target != head:
            check(not (target / 'claimed.json').exists() and not (target / 'outbox').exists(),
                  'Another controller has used this attempt')
    if len(plans) == 1:
        return entries[0]['sha256']
    if write:
        for target, _, _ in plans:
            path = target / 'sequence.json'
            if not path.exists():
                d.lease._save_marker(path, entries)
    return sha256(json.dumps(entries, sort_keys=True).encode()).hexdigest()


def acquire(folder, receipt, key, instance, tools, *, after=None, then=(), retained=None):
    plans = sequence(folder, key, after, then)
    campaign = pin_sequence(plans, receipt, instance, write=True)
    claimed = folder / 'claimed.json'
    expected = None
    if retained is not None:
        d.lease.check_stream(receipt, retained)
        check(claimed.is_file() and retained['campaign'] == campaign and Path(retained['claimed']) == claimed,
              'Changed retained claim')
    elif not claimed.exists():
        expected = wait_turn(folder, receipt, instance, after) if after else None
        d.queue.wait_for_idle(receipt, folder.parent)
    check(pin_sequence(plans, receipt, instance, write=False) == campaign, 'Lease changed while waiting')
    api, secret = d.credentials(tools, ['vast-api-key', 'r2-checkpoints'])
    vast = d.v.Vast(api)
    stores = {k: d.archives(p.parent.name, secret)['scratch'] for p, k, _ in plans}
    d.check_archive_usage(stores[key])
    if retained is None and not claimed.exists():
        check(not any(d.QueueArchive(stores[k], job['name'], k)._records()
                      for p, k, _ in plans for job in pinned(p.parent, k)[0]),
              'Plan has prior recovery data')
        d.lease.claim(vast, folder.parent, receipt, key, folder, gpus=2, predecessor=expected)
    check(not receipt.with_suffix('.idle').exists(), 'This handoff has already finished')
    data = json.loads(claimed.read_bytes())
    check(data['scope'] is None and data['lease']['id'] == instance, 'Expected the original clean handoff')
    d.lease.check(vast, receipt, data['lease'])
    if retained is not None:
        d.lease.check_stream(receipt, retained)
        token = retained
    else:
        token = d.lease.hold_stream(receipt, campaign, data['host'], claimed)
    return vast, stores, data, token


def retirement_plan(after, then, launch):
    """Only an explicitly pinned, separate, completed predecessor can be retired."""
    if launch is None:
        return None
    import retire_rounds
    check(after is not None and not then and not (after/'sequence.json').exists(),
          'Window retirement requires one independent predecessor')
    check(after.parent.name != 'cloud-route-e1174',
          'E1174 requires a verified successor before retirement')
    check(after.parent.name != 'cloud-lag-e1165',
          'E1165 intermediates require the guarded E1174 space check')
    check(after.parent.name != 'cloud-grow-e1201', 'Grow retires checkpoints online')
    check(after.parent.name not in ('cloud-traverse-e1343', 'cloud-advance-e1442', 'cloud-voyage-e1505', 'cloud-line-e1534', 'cloud-forkfirst-e1367', 'cloud-forksecond-e1367'),
          'These sustained courses retire checkpoints online')
    check(after.parent.name != 'cloud-summit-e1293', 'Summit retires checkpoints online')
    check(after.parent.name != 'cloud-ascent-e1268', 'Ascent retires checkpoints online')
    check(after.parent.name != 'cloud-reach-e1239', 'Reach retires checkpoints online')
    check(after.parent.name != 'cloud-sustain-e1148',
          'E1148 already retires superseded checkpoints online')
    check(after.parent.name != 'cloud-age-e1115',
          'E1115 intermediates require the guarded E1148 space check')
    check(after.parent.name != 'cloud-sweep-e1100',
          'E1100 already retires superseded checkpoints online')
    check(after.parent.name != 'cloud-placement-e1056',
          'E1056 intermediates require the guarded E1100 space check')
    check(after.parent.name != 'cloud-context-e1047',
          'E1047 intermediates require the guarded E1056 space check')
    spec = retire_rounds.window_reader(after.parent.name).protocol()
    check(spec.launch == launch and after.resolve(strict=True) == after
          and not (after/'selection.json').is_symlink()
          and json.loads((after/'selection.json').read_bytes())['plan'] == launch,
          'Different predecessor window')
    return spec


def _unstaged(folder, key):
    fields = {'selection.json', 'claimed.json', 'uploads.lock', 'campaign.log', 'outbox'}
    outbox = folder/'outbox'
    check(folder.resolve(strict=True) == folder and {p.name for p in folder.iterdir()} == fields
          and not any(p.is_symlink() for p in folder.iterdir())
          and outbox.is_dir() and {p.name for p in outbox.iterdir()} == {'uploads.lock'}
          and all(p.is_file() and p.resolve(strict=True) == p and p.stat().st_nlink == 1
                  for p in [*(folder/name for name in fields-{'outbox'}), outbox/'uploads.lock'])
          and (folder/'campaign.log').read_text().splitlines()
          == ['dual plan '+folder.parent.name+' '+key, 'attempt '+str(folder)],
          'Inspect previous retirement or deployment before resuming')


def unstarted(folder, key, after):
    """Allow an inspected preflight failure only before any retirement intent or deployment."""
    _unstaged(folder, key)
    check(not any(os.path.lexists(after/('retire-window.'+suffix+'.json')) for suffix in ('intent', 'done')),
          'Inspect previous retirement or deployment before resuming')


# One inspected, fully committed handoff. A different instance, attempt,
# selection or even a self-consistent replacement receipt is ineligible.
_UNION_PINS = {
    'claimed.json': 'cd3aa3cfb36862e3cded8d11ae0762d3d0f0a223447b732df8746b03edb12da2',
    'selection.json': '632cb360a9dd766667dd6978475b4e59fae78f492aec21c9705ffe8f47231f20',
}
_TILING_PINS = {
    'deployed.json': '9abf6324e25720b9cbee72a416284dc8cb5a01e9ca9c7857415e4b3ac86d7888',
    'tiling.verified.json': '93594abf58fbd8501495be9524ff831f3e77d3177b021bb5006d6cac7eee66d9',
    'retire-window.intent.json': 'ba855da88649e452004446b857759c321f51f4d04b3586d9c7f4b3c0f060d964',
    'retire-window.done.json': '6f713ed817fb696b49ad3dcd7747b06eab9131fc1faaf3488648415a1fdf8de6',
}


def retired_union(folder, key, after, receipt, instance, launch, *, devices=None):
    """Recheck E606's existing fence without claiming, retiring or staging anything."""
    import tiling_plan
    import union_plan
    check(key == union_plan.LAUNCH and folder.parent == union_plan.TARGET.resolve()
          and launch == tiling_plan.LAUNCH and after.parent == tiling_plan.TARGET.resolve()
          and after.resolve(strict=True) == after and not os.path.lexists(after/'sequence.json'),
          'Expected the independent E599 to E606 handoff')
    _unstaged(folder, key)
    check(all(p.stat().st_size == 0 for p in (folder/'uploads.lock', folder/'outbox/uploads.lock')),
          'Changed E606 lock')
    rows = {}
    for root, pins in ((folder, _UNION_PINS), (after, _TILING_PINS)):
        for name, pin in pins.items():
            path = root/name
            check(path.is_file() and path.resolve(strict=True) == path and path.stat().st_nlink == 1,
                  'Missing or unsafe handoff record '+name)
            raw = path.read_bytes()
            check(sha256(raw).hexdigest() == pin, 'Changed handoff record '+name)
            rows[name] = json.loads(raw)
    intent, done = rows['retire-window.intent.json'], rows['retire-window.done.json']
    check(intent['launch'] == launch and intent['committed'] is False and done == dict(intent, committed=True)
          and intent['seed'] is False and intent['total_bytes'] == 4_631_660_000
          and intent['slots'] == {s: dict(files=74, missing=0, bytes=2_315_830_000) for s in ('0', '1')},
          'Incomplete E599 retirement')
    assigned = rows['deployed.json']['devices']
    check(rows['deployed.json'] == dict(key=launch, attempt=after.name, devices=assigned)
          and len(assigned) == len(set(assigned)) == 2 and (devices is None or devices == assigned),
          'Changed E599 devices')
    campaign = pin_sequence(sequence(folder, key, after, ()), receipt, instance, write=False)
    stream = receipt.with_suffix('.stream')
    check(stream.is_file() and stream.resolve(strict=True) == stream and stream.stat().st_nlink == 1
          and not any(os.path.lexists(receipt.with_suffix(s)) for s in ('.idle', '.repair', '.interrupted')),
          'Expected retained E606 stream')
    token = json.loads(stream.read_bytes())
    d.lease.check_stream(receipt, token)
    check(token['campaign'] == campaign and Path(token['claimed']) == folder/'claimed.json'
          and rows['claimed.json']['lease']['id'] == instance and rows['claimed.json']['scope'] is None,
          'Lost retained E606 claim')
    return token


def run(folder, receipt, key, instance, tools, *, after=None, then=(), quoted=False, retire_window=None,
        retry_preflight=False, retry_after_retirement=False):
    mixed = folder.parent.name == 'cloud-mixed-e1205'
    if mixed or any(p.parent.name == 'cloud-mixed-e1205' for p, _ in then):
        import mixed_follow
        check(mixed and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone mixed control')
        mixed_follow.gate(folder, receipt, key, instance, after)
    from stream_space import PLANNING
    planning = folder.parent.name in PLANNING
    if planning or any(p.parent.name in PLANNING for p, _ in then):
        import fork_follow
        check(planning and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone planning wave')
        fork_follow.gate(folder, receipt, key, instance, after)
    grow = folder.parent.name == 'cloud-grow-e1201'
    if grow or any(p.parent.name == 'cloud-grow-e1201' for p, _ in then):
        import grow_follow
        check(grow and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Grow continuation')
        grow_follow.gate(folder, receipt, key, instance, after)
    cadence = folder.parent.name == 'cloud-cadence-e1304'
    if cadence or any(p.parent.name == 'cloud-cadence-e1304' for p, _ in then):
        import cadence_follow
        check(cadence and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Cadence comparison')
        cadence_follow.gate(folder, receipt, key, instance, after)
    outlook = folder.parent.name == 'cloud-outlook-e1351'
    if outlook or any(p.parent.name == 'cloud-outlook-e1351' for p, _ in then):
        check(outlook and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Outlook comparison')
        import outlook_follow
        outlook_follow.gate(folder, receipt, key, instance, after)
    unroll = folder.parent.name == 'cloud-unroll-e1278'
    if unroll or any(p.parent.name == 'cloud-unroll-e1278' for p, _ in then):
        check(unroll and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Unroll comparison')
        if after.parent.name == 'cloud-cadence-e1304':
            import after_cadence as unroll_operator
            import after_cadence_space as unroll_storage
        else:
            import unroll_follow as unroll_operator
            import unroll_space as unroll_storage
        unroll_operator.gate(folder, receipt, key, instance, after)
    sequence_pilot = folder.parent.name == 'cloud-sequence-e1276'
    if sequence_pilot or any(p.parent.name == 'cloud-sequence-e1276' for p, _ in then):
        import sequence_follow
        check(sequence_pilot and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Sequence comparison')
        sequence_follow.gate(folder, receipt, key, instance, after)
    stitch = folder.parent.name == 'cloud-stitch-e1259'
    if stitch or any(p.parent.name == 'cloud-stitch-e1259' for p, _ in then):
        import stitch_follow
        check(stitch and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Stitch comparison')
        stitch_follow.gate(folder, receipt, key, instance, after)
    ordinary_roots = ('cloud-advance-e1442', 'cloud-voyage-e1505', 'cloud-line-e1534')
    ordinary = folder.parent.name in ordinary_roots
    if ordinary or any(p.parent.name in ordinary_roots for p, _ in then):
        check(ordinary and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone ordinary continuation')
        if folder.parent.name == 'cloud-line-e1534':
            import line_follow as continuation
        elif folder.parent.name == 'cloud-voyage-e1505':
            import voyage_follow as continuation
        else:
            import advance_follow as continuation
        continuation.gate(folder, receipt, key, instance, after)
    traverse = folder.parent.name == 'cloud-traverse-e1343'
    if traverse or any(p.parent.name == 'cloud-traverse-e1343' for p, _ in then):
        check(traverse and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Traverse continuation')
        if after.parent.name == 'cloud-outlook-e1351':
            import after_outlook as traverse_operator
        else:
            import traverse_follow as traverse_operator
        traverse_operator.gate(folder, receipt, key, instance, after)
    summit = folder.parent.name == 'cloud-summit-e1293'
    if summit or any(p.parent.name == 'cloud-summit-e1293' for p, _ in then):
        check(summit and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Summit continuation')
        import after_unroll
        import summit_follow
        summit_operator = after_unroll if after.name == after_unroll.ATTEMPT else summit_follow
        summit_operator.gate(folder, receipt, key, instance, after)
    ascent = folder.parent.name == 'cloud-ascent-e1268'
    if ascent or any(p.parent.name == 'cloud-ascent-e1268' for p, _ in then):
        import ascent_follow
        check(ascent and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Ascent continuation')
        ascent_follow.gate(folder, receipt, key, instance, after)
    reach = folder.parent.name == 'cloud-reach-e1239'
    if reach or any(p.parent.name == 'cloud-reach-e1239' for p, _ in then):
        import reach_follow
        check(reach and quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone Reach continuation')
        reach_follow.gate(folder, receipt, key, instance, after)
    if any(p.parent.name == 'cloud-response-e1189' for p in (folder, *(p for p, _ in then))):
        import response_follow
        check(quoted and not then and retire_window is None and after is not None
              and not retry_preflight and not retry_after_retirement, 'Expected one standalone response study')
        response_follow.gate(folder, receipt, key, instance, after)
    check(all(p.parent.name != 'cloud-shared-e721' for p in (folder, *(p for p, _ in then))),
          'E721 is evidence only. Use the corrected live actor in E763.')
    if any(p.parent.name == 'cloud-interaction-e815' for p in (folder, *(p for p, _ in then))):
        import after_cost_space
        check(quoted and not then and retire_window is None and after is not None, 'Unexpected E815 chain')
        after_cost_space.scope(folder, key, after, receipt, instance)
    if any(p.parent.name == 'cloud-late-e834' for p in (folder, *(p for p, _ in then))):
        import after_interaction_space
        check(quoted and not then and retire_window is None and after is not None, 'Unexpected E834 chain')
        after_interaction_space.scope(folder, key, after, receipt, instance)
    streamed_roots = ('cloud-stream-e844', 'cloud-frontier-e849', 'cloud-circuit-e851', 'cloud-relay-e859',
                      'cloud-stride-e900', 'cloud-forecast-e907', 'cloud-tempo-e983', 'cloud-credit-e991',
                      'cloud-anchor-e1010', 'cloud-cache-e1027', 'cloud-context-e1047', 'cloud-placement-e1056', 'cloud-sweep-e1100', 'cloud-age-e1115',
                      'cloud-sustain-e1148', 'cloud-lag-e1165', 'cloud-route-e1174')
    streamed = folder.parent.name in streamed_roots
    # The standalone frozen-Runner study has its own predecessor gate and
    # archive format. Share only the disk budget and guarded pilot cleanup.
    response_route = (folder.parent.name == 'cloud-response-e1189' and after.parent.name == 'cloud-route-e1174')
    if response_route or grow or reach or ascent or summit or traverse or ordinary or planning or mixed or stitch or sequence_pilot or unroll or outlook or cadence:
        import stream_space
        upload_limit = stream_space.upload_limit(folder.parent.name)
    if streamed or any(p.parent.name in streamed_roots for p, _ in then):
        import stream_space
        check(streamed and quoted and not then and retire_window is None and after is not None,
              'Expected standalone stream crossover')
        # prepare() reconstructs the full signed result once under the new claim.
        stream_space.scope(folder, key, after, receipt, instance, verify_archive=False)
        upload_limit = stream_space.upload_limit(folder.parent.name)
    cleanup = retirement_plan(after, then, retire_window)
    fresh = not (retry_preflight or retry_after_retirement or os.path.lexists(folder/'claimed.json'))
    retained = None
    if retry_after_retirement:
        check(not retry_preflight and cleanup is not None and quoted and not then, 'Expected one retired handoff')
        retained = retired_union(folder, key, after, receipt, instance, cleanup.launch)
    elif retry_preflight:
        check(cleanup is not None and quoted and not then, 'Expected one inspected handoff')
        unstarted(folder, key, after)
        campaign = pin_sequence(sequence(folder, key, after, then), receipt, instance, write=False)
        token = json.loads(receipt.with_suffix('.stream').read_bytes())
        d.lease.check_stream(receipt, token)
        check(token['campaign'] == campaign and Path(token['claimed']) == folder/'claimed.json',
              'Lost the original claim')
    else:
        check(cleanup is None or not (folder/'claimed.json').exists(),
              'Only a fresh successor may retire the predecessor. Inspect any prior intent before resuming.')
    order = sequence(folder, key, after, then)
    vast, stores, original, token = acquire(folder, receipt, key, instance, tools, after=after, then=then,
                                            retained=retained)
    lease, host = original['lease'], original['host']
    mutex = threading.Lock()

    def guard():
        d.lease.check_stream(receipt, token)
        check(not any(receipt.with_suffix(s).exists() for s in ('.repair', '.interrupted', '.idle'))
              and time.time() + 30 < d.v.project_deadline(receipt, lease), 'Worker handoff or deadline')

    @contextmanager
    def session():
        with mutex:
            guard()
            ssh = d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=host)
        with ssh:
            check(ssh.get_transport().get_remote_server_key().fingerprint == host, 'Host identity changed')
            yield ssh

    if quoted:
        from rated_traffic import QuotedBudget
        budget = QuotedBudget(receipt, vast, lease, guard)
    else:
        budget = d.TransferBudget(receipt)
    plans = [jobs_for(p.parent, k, p, stores[k]) for p, k, _ in order]
    prior = {k: previous for _, k, previous in order}
    with session() as ssh:
        devices = d.devices(ssh, lease['gpu'])
    for target, signature, _ in order:
        log = target / 'campaign.log'
        if not log.exists():
            with log.open('x') as out:
                print('dual plan', target.parent.name, signature, file=out)
                print('attempt', target, file=out)

    def prepare(plan):
        folder, key = plan[0][0].folder, plan[0][0].key
        root, after = folder.parent, prior[key]
        monitor = d.directory_for(key, folder.name)
        groups, jobs, payload = _layout(root, key)
        check([[(j.index, j.spec) for j in lane] for lane in plan] == groups, 'Changed job order or lane')
        for slot, lane in enumerate(plan):
            check(all(j.slot == slot and j.directory == d.directory_for(key, str(slot))
                      for j in lane), 'Unexpected lane workspace')
        deployed = folder / 'deployed.json'
        target = dict(key=key, devices=devices, attempt=folder.name)
        with ExitStack() as stack:
            def connect(*, reconnect=True):
                return stack.enter_context(session())

            ssh = connect()
            check(d.devices(ssh, lease['gpu']) == devices, 'Device assignment changed')
            if cadence:
                import cadence_space
                cadence_space.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if outlook:
                outlook_follow.storage.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if unroll:
                unroll_storage.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if sequence_pilot:
                import sequence_space
                sequence_space.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if stitch:
                import stitch_space
                stitch_space.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if traverse:
                traverse_operator.storage.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if summit:
                summit_operator.storage.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if ascent:
                import ascent_space
                ascent_space.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if reach:
                import reach_space
                reach_space.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if streamed or mixed:
                stream_space.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if root.name == 'cloud-interaction-e815':
                # Reattachment checks the completed handoff. Never repeat
                # retirement after staging starts, even on a transport retry.
                after_cost_space.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if root.name == 'cloud-late-e834':
                after_interaction_space.prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if retry_after_retirement:
                check(retired_union(folder, key, after, receipt, instance, cleanup.launch, devices=devices) == token,
                      'Changed retained stream')
            if deployed.exists():
                check(not retry_after_retirement, 'E606 has already been deployed')
                check(json.loads(deployed.read_bytes()) == target, 'Deployment identity changed')
                checks = shlex.quote(''.join(f'{d.digest(p)}  {p.name}\n' for p in payload))
                for lane in plan:
                    d.execute(ssh, f'cd {lane[0].directory} && printf %s {checks} | sha256sum -c --quiet -')
                return True
            if cleanup is not None:
                # The successor owns the stream but has not staged any inputs.
                # Recover space here so admission never waits on a later job.
                import retire_rounds
                def check_owner():
                    guard()
                    check(d.v.watching(receipt) and time.time()+420 < d.v.project_deadline(receipt, lease)
                          and ssh.get_transport().get_remote_server_key().fingerprint == host
                          and d.devices(ssh, lease['gpu']) == devices
                          and predecessor(folder, receipt, instance, after)['plan'] == cleanup.launch
                          and pin_sequence(order, receipt, instance, write=False) == token['campaign'],
                          'Changed contract, worker or predecessor during retirement')
                    d.lease.check(vast, receipt, lease)
                    guard()

                check(not (folder/'staging.json').exists(), 'Do not retry retirement while restaging')
                if retry_after_retirement:
                    check_owner()
                else:
                    budget.reserve(524288)
                    secret, = d.credentials(tools, ['r2-checkpoints'])
                    archive = d.archives(cleanup.root, secret)['scratch']
                    size = retire_rounds.handoff(ssh, after, cleanup, archive, devices, check_owner)
                    print('Retired verified predecessor intermediates', cleanup.launch, size, flush=True)
            if root.name == 'cloud-range-e712' and not (folder/'staging.json').exists():
                import range_space
                check(quoted and not then and cleanup is None and after is not None, 'Unexpected E712 chain')
                range_space.release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if root.name == 'cloud-shared-e721' and not (folder/'staging.json').exists():
                import shared_space
                check(quoted and not then and cleanup is None and after is not None, 'Unexpected E721 chain')
                shared_space.release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if root.name == 'cloud-mechanics-e770' and not (folder/'staging.json').exists():
                import mechanics_space
                check(quoted and not then and cleanup is None and after is not None, 'Unexpected E770 chain')
                mechanics_space.release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
            if root.name == 'cloud-balance-e786' and not (folder/'staging.json').exists():
                import after_mechanics_space
                import balance_plan
                check(quoted and not then and cleanup is None and after is not None, 'Unexpected E786 chain')
                after_mechanics_space.release(ssh, folder, key, after, receipt, lease, devices, tools,
                                              guard, budget, successor=balance_plan)
            if root.name == 'cloud-cost-e803' and not (folder/'staging.json').exists():
                import after_mechanics_space
                import menu_cost_plan
                check(quoted and not then and cleanup is None and after is not None, 'Unexpected E803 chain')
                after_mechanics_space.release(ssh, folder, key, after, receipt, lease, devices, tools,
                                              guard, budget, successor=menu_cost_plan)
            if streamed or response_route or grow or reach or ascent or summit or traverse or ordinary or planning or mixed or stitch or sequence_pilot or unroll or outlook or cadence:
                check(schedule.upload_bytes == upload_limit, 'Unexpected snapshot budget')
                pilots = {stream_space.CONTEXT: stream_space.context_space,
                          stream_space.PLACEMENT: stream_space.placement_space,
                          stream_space.SWEEP: stream_space.sweep_space,
                          stream_space.SUSTAIN: stream_space.sustain_space,
                          stream_space.ROUTE: stream_space.route_space,
                          stream_space.RESPONSE: stream_space.response_space}
                if root.name in pilots and not os.path.lexists(folder/'staging.json'):
                    def check_pilot():
                        guard()
                        if root.name != stream_space.CONTEXT:
                            stream_space.owner._owner(receipt, token, folder)
                        check(d.v.watching(receipt) and time.time()+420 < d.v.project_deadline(receipt, lease)
                              and ssh.get_transport().get_remote_server_key().fingerprint == host
                              and d.devices(ssh, lease['gpu']) == devices
                              and pin_sequence(order, receipt, instance, write=False) == token['campaign'],
                              'Changed pilot lease or staging authorization')
                        d.lease.check(vast, receipt, lease)
                        guard()

                    pilots[root.name](ssh, folder, after, devices, tools, check_pilot, budget)
                if root.name == stream_space.LAG and fresh and os.environ.get('TRACE7_E1158') == '1':
                    # scope() has checked the signed Sustain outputs and origins.
                    # This diagnosis has no authority to change the learner.
                    import routed_handoff
                    guard()
                    stream_space.owner._owner(receipt, token, folder)
                    if routed_handoff.eligible(folder, receipt, lease):
                        try:
                            routed_handoff.once(ssh, devices, budget, guard)
                        except Exception as error:
                            print('E1158 trial unavailable', type(error).__name__, flush=True)
                        guard()
                        ssh = connect()
                        check(d.devices(ssh, lease['gpu']) == devices, 'Device changed during E1158 trial')
                if (root.name == stream_space.AGE and not os.path.lexists(folder/'staging.json')
                        and os.environ.get('TRACE7_E1114') == '1'):
                    # Only after the E1100 training and backup proofs, under the
                    # new exclusive claim. A failed diagnostic cannot select a
                    # different learner or change the staging requirements.
                    import actor_handoff
                    guard()
                    if d.v.watching(receipt) and time.time()+420 < d.v.project_deadline(receipt, lease):
                        try:
                            actor_handoff.once(ssh, devices, budget, guard)
                        except Exception as error:
                            print('E1114 replay unavailable', type(error).__name__, flush=True)
                        guard()
                        ssh = connect()
                        check(d.devices(ssh, lease['gpu']) == devices, 'Device changed during replay')
                wait_for_space(ssh, guard, schedule, minimum=stream_space.LIVE_BYTES+upload_limit)
            else:
                wait_for_space(ssh, guard, schedule)
            if retry_after_retirement:
                check(retired_union(folder, key, after, receipt, instance, cleanup.launch, devices=devices) == token,
                      'Changed handoff before staging')
            staging = folder / 'staging.json'
            retry = staging.is_file()
            if retry:
                check(json.loads(staging.read_bytes()) == target, 'Changed staging identity')
            for lane in plan:
                check(not any(j.archive._records() for j in lane), 'Unexpected earlier generation')
                directory = lane[0].directory
                if retry:
                    # Both lanes wait on this entire preparation. Preserve
                    # any failed staging directory and refuse signs of use.
                    unused = ' && '.join(f'test ! -e .once-{j.name} && test ! -e reports/{j.name}.log && '
                                         f'test ! -e reports/{j.name}.exit' for j in lane)
                    d.execute(ssh, f'test ! -L {directory} && (test ! -e {directory} || '
                              f'(cd {directory} && test ! -e active{lane[0].slot} && {unused}))')
                else:
                    d.execute(ssh, f'test ! -e {directory} && test ! -L {directory}')
            if not retry:
                d.lease._save_marker(staging, target)
            bases = staging_bases(folder, receipt, instance, after)
            ssh, seed = d.stage_inputs(connect, ssh, root, key, True, budget, bases=bases)
            flags = []
            # Deploy once per device. Later jobs need the same workspace
            # for the base panels, control cache and paired comparison.
            for slot, lane in enumerate(plan):
                guard()
                directory = lane[0].directory
                flags.append(directory + '/active' + str(slot))
                pending = [(j.index, j.spec, j.archive, None) for j in lane]
                ssh = d.queue.deploy(connect, ssh, d.environment(directory, devices[slot]), directory,
                                     folder, jobs, pending, payload, {}, retry, {}, budget=budget,
                                     manifest=f'uploaded-{slot}.sha256', seed=seed)
            if retry and d.execute(ssh, f'if test -d {monitor}; then echo existing; fi') == 'existing':
                d.execute(ssh, f'test ! -L {monitor} && cd {monitor} && test -f ready && '
                          'test ! -e stop && test ! -e reports/sample.exit')
            else:
                d.sample_start(connect, ssh, monitor, devices, budget, flags)
            pinned(root, key)
            d.lease._save_marker(deployed, target)
        return True

    def finish(plan):
        folder = plan[0][0].folder
        monitor = d.directory_for(plan[0][0].key, folder.name)
        for attempt in range(4):
            try:
                with session() as ssh:
                    d.sample_read(ssh, monitor, folder, budget, finish=True)
                return
            except Exception as exc:
                if attempt == 3 or not d.lease.transport_error(exc):
                    raise

    schedule = Schedule(plans, devices, folder / 'outbox', session, guard, budget, prepare, finish,
                        poll=10, period=240 if mixed or folder.parent.name == 'cloud-response-e1189' else 420,
                        paired=bool(then),
                        **({'upload_bytes': upload_limit} if streamed or response_route or grow or reach or ascent or summit or traverse or ordinary or planning or mixed or stitch or sequence_pilot or unroll or outlook or cadence else {}))
    records = schedule.run()
    guard()
    d.lease.check(vast, receipt, lease)
    with session() as ssh:
        check(d.devices(ssh, lease['gpu']) == devices, 'Expected original pair at handoff')
    guard()
    d.lease.unhold_stream(receipt, token, drained=True, return_idle=True)
    print('Verified transfers and returned retained worker', len(records), flush=True)


def terminal_reporter(target):
    """Bind the result reader and its shared validators before a long reattachment.

    The operator checkout can advance during training. Importing a new reader
    at shutdown could pair it with an earlier in-memory validator.
    """
    root = target.parent.name
    if root == 'cloud-response-e1189':
        from response_follow import report
        group = 'response'
    elif root == 'cloud-mixed-e1205':
        from mixed_follow import report
        group = 'mixed'
    elif root == 'cloud-grow-e1201':
        from grow_results import report
        group = 'grow'
    elif root == 'cloud-cadence-e1304':
        from cadence_results import report
        group = 'cadence'
    elif root == 'cloud-outlook-e1351':
        from outlook_results import report
        group = 'outlook'
    elif root == 'cloud-unroll-e1278':
        from unroll_results import report
        group = 'unroll'
    elif root == 'cloud-sequence-e1276':
        from sequence_results import report
        group = 'sequence'
    elif root == 'cloud-stitch-e1259':
        from stitch_results import report
        group = 'stitch'
    elif root in ('cloud-forkfirst-e1367', 'cloud-forksecond-e1367'):
        import fork_plan
        wave = fork_plan.ROOTS.index(root)
        report, group = fork_plan.readers(wave).report, fork_plan.GROUPS[wave]
    elif root == 'cloud-voyage-e1505':
        from voyage_results import report
        group = 'voyage'
    elif root == 'cloud-line-e1534':
        from line_results import report
        group = 'line'
    elif root == 'cloud-advance-e1442':
        from advance_results import report
        group = 'advance'
    elif root == 'cloud-traverse-e1343':
        from traverse_results import report
        group = 'traverse'
    elif root == 'cloud-summit-e1293':
        from summit_results import report
        group = 'summit'
    elif root == 'cloud-ascent-e1268':
        from ascent_results import report
        group = 'ascent'
    elif root == 'cloud-reach-e1239':
        from reach_results import report
        group = 'reach'
    elif root == 'cloud-route-e1174':
        from route_results import report
        group = 'route'
    elif root == 'cloud-lag-e1165':
        from lag_results import report
        group = 'lag'
    elif root == 'cloud-sustain-e1148':
        from sustain_results import report
        group = 'sustain'
    elif root == 'cloud-age-e1115':
        from age_results import report
        group = 'age'
    elif root == 'cloud-sweep-e1100':
        from sweep_results import report
        group = 'sweep'
    elif root == 'cloud-placement-e1056':
        from placement_results import report
        group = 'placement'
    elif root == 'cloud-context-e1047':
        from context_results import report
        group = 'context'
    elif root == 'cloud-cache-e1027':
        from cache_results import report
        group = 'cache'
    elif root == 'cloud-anchor-e1010':
        from anchor_results import report
        group = 'anchor'
    elif root == 'cloud-credit-e991':
        from credit_results import report
        group = 'credit'
    elif root == 'cloud-tempo-e983':
        from tempo_results import report
        group = 'tempo'
    elif root == 'cloud-forecast-e907':
        from forecast_results import report
        group = 'forecast'
    elif root == 'cloud-stride-e900':
        from stride_results import report
        group = 'stride'
    elif root == 'cloud-relay-e859':
        from relay_results import report
        group = 'relay'
    elif root == 'cloud-circuit-e851':
        from circuit_results import report
        group = 'circuit'
    else:
        return None
    from peer_follow import save

    def publish():
        result = report(target)
        proof = target/(group+'.verified.json')
        save(proof, result, exclusive=True)
        check(json.loads(proof.read_bytes()) == json.loads(json.dumps(result, allow_nan=False)),
              'Changed '+group+' proof')
        return result

    return publish


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--receipt', required=True, type=Path)
    parser.add_argument('--plan', required=True)
    parser.add_argument('--instance', required=True, type=int)
    parser.add_argument('--ssm-tools', required=True, type=Path)
    parser.add_argument('--after', type=Path, help='Consume the handoff from this attempt (campaign head for --then)')
    parser.add_argument('--then', nargs=2, action='append', default=[], metavar=('ATTEMPT', 'SHA'),
                        help='Run another independent dual plan after both prior lanes freeze, sharing the outbox')
    parser.add_argument('--retire-window', metavar='PRIOR_SHA',
                        help='After handoff, irreversibly retire the prior window\'s unscored weights before staging')
    parser.add_argument('--quoted-bandwidth', action='store_true',
                        help='Use verified per-contract rates for new reservations under the same dollar cap')
    parser.add_argument('--run', action='store_true', help='Wait for a clean handoff and run. Default validates only.')
    args = parser.parse_args()
    target = args.folder.resolve()
    path = args.receipt.resolve(strict=True)
    selection(target, path, args.plan, args.instance)
    after = args.after.resolve(strict=True) if args.after else None
    if after:
        predecessor(target, path, args.instance, after)
    then = [(Path(p).resolve(), k) for p, k in args.then]
    retirement_plan(after, then, args.retire_window)
    order = sequence(target, args.plan, after, then)
    for extra, signature in then:
        selection(extra, path, signature, args.instance)
    print('Validated retained dual plan', args.plan, *(k for _, k in then), flush=True)
    if args.run:
        publish = terminal_reporter(target)
        with ExitStack() as locks:
            for attempt, _, _ in order:
                attempt.mkdir(exist_ok=True)
                locks.enter_context(_claim(attempt))
            run(target, path, args.plan, args.instance, args.ssm_tools, after=after, then=then,
                quoted=args.quoted_bandwidth, retire_window=args.retire_window)
        if publish is not None:
            result = publish()
            print('Verified', result['games'], target.parent.name, 'games', flush=True)
