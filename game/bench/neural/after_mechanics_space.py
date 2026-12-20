"""Operator-only space gate for the first standalone successor of E770.

The caller holds the authenticated, quoted stream and both successor locks.
Preflight is read-only. Only release may retire copies. Do not retry a partial
commit without inspection. Keep every local and R2 archive, scored endpoint,
receipt and current delta base, including all E721 failure evidence.
"""
from contextlib import ExitStack
from functools import partial
from hashlib import sha256
import json
import os
from pathlib import Path
import time

import async_snapshot
import baseline_plan
import encoder_graph_plan
import group_plan
import heads_replicates as heads
import mechanics_plan as previous
import mechanics_results
import mechanics_space
import phase_weight_plan
import retire_rounds
import retire_sequence as closed
import retire_tapes as tapes
import shared_failed
import shared_retry_plan
from shared_space import _save
import stream_follow as follow
from stream_follow import check, d
import switch_plan
import tiling_plan
import union_plan


MINIMUM = 12_000_000_000
SELECTION = '181673a98f95691f055682fe45866d3ea008426911cd3cf1c7b7ad5b0123b5fe'
HANDOFF = '25c09d8a5fe3f4fc1410586d0185525479ed5217392d71cad150c7dfb77a65b3'
# Closed copies in the retained deployment chain. Their lane inputs have
# already gone. Only the one shared inputs.tar.gz can still be present.
SEEDS = ((tiling_plan, 637, 134_404_073), (union_plan, 14, 68_726_019),
         (encoder_graph_plan, 17, 68_734_958))
# Four schedule copies per study. Size per lane and original report SHA.
SCHEDULES = (
    (tiling_plan, 'tiling.verified.json', 16_598_804,
     '93594abf58fbd8501495be9524ff831f3e77d3177b021bb5006d6cac7eee66d9'),
    (shared_retry_plan, 'shared.verified.json', 16_598_804,
     'ca1a2172e41e9878383c941930513f5e3296dbb9098373ff225690567b586aec'),
    (baseline_plan, 'baseline.verified.json', 16_598_884,
     'e2df4aea712a9d030bd60335887c9663b5742494c4ececd11d953fe6336d72a3'),
    # If the older delta archives are absent these are the remaining
    # independent, already-verified 40-update studies on the same chain.
    (phase_weight_plan, 'phase.verified.json', 16_598_764,
     'fe26900ecf8cbbbbe50903a303b0fa704b25e3f719f10cbb540ba89db772aa41'),
    (group_plan, 'group.verified.json', 16_598_764,
     '615e463a71f7b38d6f342a25e8416158ff3e5888c7f7475e969a39142c2cf6f5'),
    (switch_plan, 'switch.verified.json', 16_598_804,
     'd661dbf5b6018907c260ef970cf6a7326d132965c7c697f1b7752b1eac89911f'),
)


def preflight(folder, key, after, receipt, lease, devices, *, successor):
    """Validate the original campaigns and the new uncopied claim without SSH."""
    check(folder.parent == successor.TARGET.resolve(strict=True) and key == successor.LAUNCH
          and after.parent == previous.TARGET.resolve(strict=True) and after.resolve(strict=True) == after
          and after.parent.parent == Path('.neural').resolve() and len(devices) == len(set(devices)) == 2
          and not os.path.lexists(after/'sequence.json'), 'Expected one standalone successor after E770')
    follow.unstarted(folder, key, after)
    stream = receipt.with_suffix('.stream')
    token = json.loads(closed._file(stream))
    campaign = follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
    claim = shared_failed.PINS['claimed.json']
    check(token['lease'] == lease and token['campaign'] == campaign and token['claimed'] == str(folder/'claimed.json')
          and token['sha256'] == d.digest(folder/'claimed.json') == d.digest(after/'claimed.json') == claim,
          'Changed successor or E770 ownership')
    pin = closed._file(after/'selection.json')
    check(sha256(pin).hexdigest() == SELECTION and json.loads(pin)['plan'] == previous.LAUNCH
          and json.loads(closed._file(after/'deployed.json')) ==
          dict(key=previous.LAUNCH, devices=devices, attempt=after.name), 'Changed E770 deployment')
    shared = shared_retry_plan.TARGET.absolute()/json.loads(pin)['after']['attempt']
    history = mechanics_space._closed(shared, receipt, devices)
    check(shared_failed.captured(history['cloud-shared-e721']), 'Changed E721 failure evidence')
    bases = follow.staging_bases(folder, receipt, lease['id'], after)
    check([p for p, _ in bases] == [after.parent, *(history[name].parent for name in mechanics_space.HISTORY[:3])]
          and all(plan.TARGET.absolute() not in {p for p, _ in bases} for plan, _, _ in SEEDS),
          'Changed delta staging window')
    copies = [after/(label+'.done.json') for label in (
        'cloud-range-e712.workloads', 'cloud-shared-e763.inputs', 'cloud-shared-e763.tapes',
        'cloud-span-e542.workloads')]
    check(sha256(b''.join(map(closed._file, copies))).hexdigest() == HANDOFF, 'Changed previous retirement')
    report = after/'mechanics.verified.json'
    paths = [stream, receipt, folder/'claimed.json', folder/'selection.json', report, *copies]
    for past in (after, *history.values()):
        paths.extend(past/name for name in ('selection.json', 'deployed.json', 'claimed.json'))
    paths.extend(after/p for p in ('campaign.log', 'load.jsonl', 'outbox/uploads.json'))
    paths.extend(after/(job+'.tar.gz') for job in previous.SEEDS)
    stamps = {p: tapes._stamp(p) for p in paths}
    signed = json.loads(closed._file(report))
    check(json.dumps(signed, sort_keys=True, allow_nan=False) ==
          json.dumps(mechanics_results.report(after), sort_keys=True, allow_nan=False),
          'Changed E770 terminal report')
    return token, history, stamps


def _schedule_files(path, job, device, plan, size, sha):
    """Bind each exact schedule to a complete, independently verified 40-update archive."""
    files, hashes = heads.read_archive(path, job, sha, extended=True, curve=True)
    root = job['outputs'][0]
    check(root == '.neural/'+job['name'] and device['archive'] == sha
          and device['window']['manifest'] == hashes['window.json'], 'Wrong archived window')
    targets = {}
    for i in (0, 1):
        name = f'lane{i}-workload.json'
        expected = plan.WORKLOADS[f"{job['name']}-{i}"]
        check(hashes[name] == expected and len(files[name]) == size, 'Wrong schedule or archived bytes')
        targets[root+'/'+name] = expected
    # Recheck every marker's schedule commitment. In strict mode the remote
    # worker must still hold every ready marker and protected checkpoint.
    _, protected = retire_rounds._window_targets(path, job, device)
    return targets, protected


def _schedules(ssh, past, study, store, devices, guard, preview=None):
    plan, filename, size, pin = study
    guard()
    launch = plan.LAUNCH
    check(study in SCHEDULES and past.parent == plan.TARGET.absolute() and store.run == past.parent.name
          and store.lane == 'scratch', 'Wrong schedule deployment')
    outbox = past/'outbox'
    with ExitStack() as locks:
        for directory in (past, outbox):
            closed._file(directory/'uploads.lock')
            locks.enter_context(async_snapshot._claim(directory))
        paths = [past/p for p in (filename, 'selection.json', 'deployed.json', 'load.jsonl',
                                  'campaign.log', 'outbox/uploads.json')]
        raw = {p.name: closed._file(p) for p in paths}
        proof = {k: sha256(v).hexdigest() for k, v in raw.items()}
        check(proof[filename] == pin and raw['load.jsonl'] and json.loads(raw['selection.json'])['plan'] == launch
              and json.loads(raw['deployed.json']) == dict(key=launch, devices=devices, attempt=past.name),
              'Wrong signed schedule report or placement')
        spec = tapes._protocol(past.parent.name, launch)
        terminal = heads.receipts(past/'campaign.log', past, study=spec)
        groups = closed.jobs_for(past.parent, launch, past, store)
        check(spec.rounds == 40 and [len(g) for g in groups] == [1, 1], 'Wrong sparse schedule study')
        closed.drained(raw['uploads.json'], {(launch, j.name): j for j, in groups},
                       {(launch, k): v for k, v in terminal.items()})
        targets, protected, names, stamps = {}, {}, [], {}
        for slot, ((job,), device) in enumerate(zip(groups, json.loads(raw[filename])['devices'], strict=True)):
            check(job.slot == device['slot'] == slot and job.spec == plan.jobs()[slot]
                  and job.name == device['job'] == list(plan.SEEDS)[slot], 'Wrong archived learner')
            path = past/(job.name+'.tar.gz')
            stamps[path] = tapes._stamp(path)
            sha = terminal[job.name]
            retire_rounds._verified(job.archive, path, sha)
            targets[str(slot)], protected[str(slot)] = _schedule_files(path, job.spec, device, plan, size, sha)
            names.append([job.name])

        def verify():
            guard()
            check(all(sha256(closed._file(p)).hexdigest() == proof[p.name] for p in paths)
                  and all(tapes._stamp(p) == stamp for p, stamp in stamps.items()), 'Changed schedule evidence')

        batch = targets, protected, {'0': 2*size, '1': 2*size}
        return tapes._retire(ssh, launch, names, [batch], proof, verify, preview)


def _seed_size(row, plan, missing, size):
    slots = row['slots']
    check(row['launch'] == plan.LAUNCH and row['seed'] is True and row['committed'] is False
          and set(slots) in ({'0', '1'}, {'0', '1', 'inputs'})
          and all(slots[k] == dict(files=0, missing=missing, bytes=0) for k in ('0', '1')),
          'Refusing unexpected lane files during seed retirement')
    present = slots.get('inputs')
    if present is None or present == dict(files=0, missing=1, bytes=0):
        size = 0
    else:
        check(present == dict(files=1, missing=0, bytes=size), 'Unexpected seed archive')
    check(row['total_bytes'] == size, 'Wrong seed size')
    return size


def release(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget, *, successor):
    """Release E770 worker copies, then only the additional groups required by df."""
    guard()
    token, history, stamps = preflight(folder, key, after, receipt, lease, devices, successor=successor)

    def verify():
        guard()
        check(d.v.watching(receipt) and time.time()+420 < d.v.project_deadline(receipt, lease),
              'Insufficient supervised retirement time')
        check(all(tapes._stamp(p) == stamp for p, stamp in stamps.items())
              and not any(os.path.lexists(folder/p) for p in ('staging.json', 'deployed.json'))
              and not any(os.path.lexists(p/'sequence.json') for p in (folder, after, *history.values())),
              'Changed evidence or staging during retirement')
        check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.devices(ssh, lease['gpu']) == devices, 'Changed retirement host or devices')
        guard()

    def recheck():
        verify()
        budget.reserve(0)
        check(shared_failed.captured(history['cloud-shared-e721']), 'Changed E721 failure evidence')
        guard()

    def available():
        verify()
        return int(d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))

    def save(label, stage, row):
        path = folder/f'{label}.{stage}.json'
        _save(path, row)
        stamps[path] = tapes._stamp(path)

    def apply(label, call, preview):
        recheck()
        done = call(preview=preview)
        check(done == dict(preview, committed=True), 'Changed retirement receipt')
        save(label, 'done', done)
        print('Retired', label, done['total_bytes'], 'bytes', flush=True)

    budget.reserve(8_388_608)
    before = available()
    print('Before E770 handoff', before, 'free bytes', flush=True)
    secret, = d.credentials(tools, ['r2-checkpoints'])

    def store(plan):
        return d.archives(plan.TARGET.name, secret)['scratch']

    spec = follow.retirement_plan(after, (), previous.LAUNCH)
    archive = store(previous)
    args = ssh, after, previous.LAUNCH, archive
    calls = dict(tapes=partial(tapes.retire, *args, devices=devices, guard=verify,
                               report=after/'mechanics.verified.json'),
                 inputs=partial(closed.closed_inputs, *args, seed=False, guard=verify))
    previews = {name: call() for name, call in calls.items()}
    t, i = previews['tapes'], previews['inputs']
    check(all(row['committed'] is False and row['launch'] == previous.LAUNCH for row in previews.values())
          and t['files'] == 480 and len(t['batches']) == 2 and t['total_bytes'] > 0
          and i['seed'] is False and i['total_bytes'] == 697_113_574
          and i['slots'] == {k: dict(files=644, missing=0, bytes=348_556_787) for k in ('0', '1')},
          'Unexpected E770 tape or lane inventory')
    # Even the largest admissible window must fit with the reviewed groups.
    extra = sum(n for _, _, n in SEEDS) + sum(4*n for _, _, n, _ in SCHEDULES)
    check(before + t['total_bytes'] + i['total_bytes'] + 148*33_000_000 + extra >= MINIMUM,
          'Insufficient eligible space for a successor')
    for name, preview in previews.items():
        save(previous.TARGET.name+'.'+name, 'preview', preview)
    size = retire_rounds.handoff(ssh, after, spec, archive, devices, recheck)
    print('Retired verified E770 intermediate weights', size, 'bytes', flush=True)
    for name, call in calls.items():
        apply(previous.TARGET.name+'.'+name, call, previews[name])

    free = available()
    for plan, missing, size in SEEDS:
        if free >= MINIMUM:
            break
        past = history[plan.TARGET.name]
        call = partial(closed.closed_inputs, ssh, past, plan.LAUNCH, store(plan), seed=True, guard=verify)
        preview = call()
        if not _seed_size(preview, plan, missing, size):
            continue
        label = plan.TARGET.name+'.seed'
        save(label, 'preview', preview)
        apply(label, call, preview)
        free = available()
    for study in SCHEDULES:
        if free >= MINIMUM:
            break
        plan, _, size, _ = study
        call = partial(_schedules, ssh, history[plan.TARGET.name], study, store(plan), devices, verify)
        preview = call()
        check(preview['launch'] == plan.LAUNCH and preview['committed'] is False and preview['files'] == 4
              and len(preview['batches']) == 1 and preview['total_bytes'] == 4*size, 'Unexpected schedule group')
        label = plan.TARGET.name+'.workloads'
        save(label, 'preview', preview)
        apply(label, call, preview)
        free = available()
    print('After E770 handoff', free, 'free bytes', flush=True)
    check(free >= MINIMUM, 'Insufficient space after all eligible retirements')
    return free
