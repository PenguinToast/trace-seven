"""E815 operator handoff on the original, supervised two-GPU lease.

The stream owner holds the successor and outbox locks. Require the complete
E803 report and both independently archived outputs before retiring its
intermediate weights, tapes and lane inputs. If necessary, release archived
schedule copies one verified study at a time. Never retire shared delta
bases. A partial retirement requires inspection. Reattachment after a
completed handoff checks the receipts without replaying any removal.
"""
from functools import partial
import json
import os
from pathlib import Path
import time

import archived_workloads as archived
import menu_cost_plan as cost
import menu_cost_results
import retire_rounds
import retire_sequence as closed
import retire_tapes as tapes
import shared_failed
from shared_space import _save
import stream_follow as follow
from stream_follow import check, d


MINIMUM = 12_000_000_000
# E803's authenticated package has 643 eligible files and the compressed
# copy in each lane. The independent, shared inputs.tar.gz stays in place.
LANE_BYTES = 213_972_282 + 134_598_960
REPORT = 'cost.verified.json'
COMPLETE = 'after-cost.complete.json'


def scope(folder, key, after, receipt, instance):
    """Reject another worker or project before acquiring the stream."""
    import interaction_plan
    check(folder.parent == interaction_plan.TARGET.resolve(strict=True)
          and key == interaction_plan.LAUNCH and after.parent == cost.TARGET.resolve(strict=True)
          and after == after.resolve(strict=True) and after.parent.parent == Path('.neural').resolve()
          and instance == shared_failed.INSTANCE and d.digest(receipt) == shared_failed.LEASE
          and d.digest(after/'selection.json') == archived.ANCHOR
          and not any(os.path.lexists(p/'sequence.json') for p in (folder, after)),
          'Unexpected E803 to E815 handoff')


def preflight(folder, key, after, receipt, lease, devices):
    """Rebuild the terminal report from signed training data, never a guessed digest."""
    import balance_plan
    import mechanics_plan
    import shared_retry_plan
    scope(folder, key, after, receipt, lease['id'])
    follow.unstarted(folder, key, after)
    stream = receipt.with_suffix('.stream')
    token = json.loads(closed._file(stream))
    campaign = follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
    check(token['lease'] == lease and token['campaign'] == campaign and token['claimed'] == str(folder/'claimed.json')
          and token['sha256'] == d.digest(folder/'claimed.json') == shared_failed.PINS['claimed.json'],
          'Changed E815 ownership')
    groups = archived.inventory(after, receipt, devices)
    check(shared_failed.captured(shared_failed.FAILED.absolute()), 'Changed E721 failure evidence')
    check(follow.staging_bases(folder, receipt, lease['id'], after) ==
          [(plan.TARGET.absolute(), plan.LAUNCH) for plan in (cost, balance_plan, mechanics_plan, shared_retry_plan)],
          'Changed reserved delta sources')
    report = after/REPORT
    paths = [stream, receipt, folder/'claimed.json', folder/'selection.json', report]
    paths.extend(after/name for name in ('selection.json', 'claimed.json', 'deployed.json', 'campaign.log',
                                         'load.jsonl', 'outbox/uploads.json'))
    paths.extend(after/(job+'.tar.gz') for job in cost.SEEDS)
    stamps = {path: tapes._stamp(path) for path in paths}
    check(json.dumps(json.loads(closed._file(report)), sort_keys=True, allow_nan=False) ==
          json.dumps(menu_cost_results.report(after), sort_keys=True, allow_nan=False),
          'Changed E803 terminal report')
    return token, groups, stamps


def _schedules(ssh, group, store, guard, preview=None):
    # Re-open both locks and recheck the archives on the commit pass.
    with archived.evidence(group, store, guard) as (names, batches, proof, verify):
        return tapes._retire(ssh, group.launch, names, batches, proof, verify, preview)


def _proof(folder, key, after, devices):
    """Tie reattachment to this claim, the predecessor and every committed preview."""
    paths = [folder/'selection.json', folder/'claimed.json', after/REPORT, after/'selection.json',
             after/'deployed.json', after/'claimed.json']
    labels = [cost.TARGET.name+'.'+kind for kind in ('tapes', 'inputs')]
    more = [project+'.workloads' for project in archived.STUDIES]
    labels += more[:sum(os.path.lexists(folder/(label+'.done.json')) for label in more)]
    check({p.name for suffix in ('done', 'preview') for p in folder.glob('*.'+suffix+'.json')} ==
          {label+'.'+suffix+'.json' for label in labels for suffix in ('done', 'preview')},
          'Incomplete or unexpected retirement records')
    pairs = [(after/'retire-window.intent.json', after/'retire-window.done.json')]
    pairs.extend((folder/(label+'.preview.json'), folder/(label+'.done.json')) for label in labels)
    for preview, done in pairs:
        first, last = [json.loads(closed._file(p)) for p in (preview, done)]
        check(first['committed'] is False and last == dict(first, committed=True)
              and first['total_bytes'] > 0, 'Unconfirmed retirement')
        paths.extend((preview, done))
    return dict(launch=key, attempt=folder.name, devices=devices,
                proof={str(p): d.digest(p) for p in paths})


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    """Validate restaging and reattachment before the normal stream checks."""
    guard()
    scope(folder, key, after, receipt, lease['id'])
    complete, staging, deployed = [folder/name for name in (COMPLETE, 'staging.json', 'deployed.json')]
    if any(map(os.path.lexists, (complete, staging, deployed))):
        expected = dict(key=key, devices=devices, attempt=folder.name)
        check(os.path.lexists(complete) and (not os.path.lexists(deployed) or os.path.lexists(staging))
              and all(json.loads(closed._file(p)) == expected for p in (staging, deployed) if os.path.lexists(p))
              and json.loads(closed._file(complete)) == _proof(folder, key, after, devices),
              'Changed E815 retirement or deployment evidence')
        guard()
        return
    release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget)
    guard()
    _save(complete, _proof(folder, key, after, devices))


def release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    guard()
    token, groups, stamps = preflight(folder, key, after, receipt, lease, devices)

    def verify():
        guard()
        check(d.v.watching(receipt) and time.time()+420 < d.v.project_deadline(receipt, lease),
              'Insufficient supervised retirement time')
        check(all(tapes._stamp(p) == stamp for p, stamp in stamps.items())
              and not any(os.path.lexists(folder/p) for p in (COMPLETE, 'staging.json', 'deployed.json'))
              and not any(os.path.lexists(p/'sequence.json') for p in (folder, after)),
              'Changed evidence or staging during retirement')
        check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices, 'Changed retirement host or devices')
        guard()

    def recheck():
        verify()
        budget.reserve(0)
        check(shared_failed.captured(shared_failed.FAILED.absolute()), 'Changed E721 failure evidence')
        guard()

    def available():
        verify()
        return int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))

    def save(label, phase, row):
        path = folder/f'{label}.{phase}.json'
        _save(path, row)
        stamps[path] = tapes._stamp(path)

    def commit(label, call, preview):
        recheck()
        done = call(preview=preview)
        check(done == dict(preview, committed=True), 'Changed retirement receipt')
        save(label, 'done', done)
        print('Retired', label, done['total_bytes'], 'bytes', flush=True)

    budget.reserve(8_388_608)
    before = available()
    print('Before handoff', cost.TARGET.name, before, 'free bytes', flush=True)
    secret, = d.credentials(tools, ['r2-checkpoints'])
    spec = follow.retirement_plan(after, (), cost.LAUNCH)
    archive = d.archives(cost.TARGET.name, secret)['scratch']
    args = ssh, after, cost.LAUNCH, archive
    calls = dict(tapes=partial(tapes.retire, *args, devices=devices, guard=verify, report=after/REPORT),
                 inputs=partial(closed.closed_inputs, *args, seed=False, guard=verify))
    previews = {name: call() for name, call in calls.items()}
    t, i = previews['tapes'], previews['inputs']
    check(all(row['committed'] is False and row['launch'] == cost.LAUNCH for row in previews.values())
          and t['files'] == 480 and len(t['batches']) == 2 and t['total_bytes'] > 0
          and i['seed'] is False and i['total_bytes'] == LANE_BYTES*2
          and i['slots'] == {k: dict(files=644, missing=0, bytes=LANE_BYTES) for k in ('0', '1')},
          'Unexpected E803 tape or input inventory')
    check(before+t['total_bytes']+i['total_bytes']+148*33_000_000+sum(g.size for g in groups) >= MINIMUM,
          'Insufficient eligible space for E815')
    for name, preview in previews.items():
        save(cost.TARGET.name+'.'+name, 'preview', preview)
    size = retire_rounds.handoff(ssh, after, spec, archive, devices, recheck)
    print('Retired verified intermediate weights', cost.TARGET.name, size, 'bytes', flush=True)
    for name, call in calls.items():
        commit(cost.TARGET.name+'.'+name, call, previews[name])
    free = available()
    for group in groups:
        if free >= MINIMUM:
            break
        store = d.archives(group.project, secret)['scratch']
        call = partial(_schedules, ssh, group, store, verify)
        preview = call()
        check(preview['launch'] == group.launch and preview['committed'] is False and preview['files'] == 4
              and len(preview['batches']) == 1 and preview['total_bytes'] == group.size,
              'Unexpected schedule group')
        label = group.project+'.workloads'
        save(label, 'preview', preview)
        commit(label, call, preview)
        free = available()
    print('After handoff', cost.TARGET.name, free, 'free bytes', flush=True)
    check(free >= MINIMUM, 'Insufficient space after all eligible retirements')
    return free
