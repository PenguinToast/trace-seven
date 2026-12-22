"""E1359. Recover space for Traverse after a verified negative Outlook screen.

Called only under the new exclusive claim. Outlook's unscored intermediates
are first. If necessary, continue the closed-study reclaim from E1351 at
Cadence. Never replay Summit or Unroll retirement, nor touch a shared seed.
"""
import os
from pathlib import Path

import ascent_space
from after_cadence_space import _window
from closed_generations import BUCKET, _regular
import cloud_queue
import expired_inputs as owner
from expired_inputs import _read
import outlook_plan as source
import retire_rounds
import retire_tapes as tapes
from shared_space import _save
from span_window import _bind
from stitch_space import records
import stream_follow as follow
from stream_follow import check, d
import stream_space as space
import summit_reclaim as prior
import traverse_plan as plan


ATTEMPT = 'attempt-967306230c274e848b9e20e4815e328e'
SELECTION = '5a270f0e54bb10df0d0285e025be2f5e57f54160bb68cb11586377a285a69cfb'
HEADROOM = 'cec1b181ce1ce1209a1763c7df8559970cadc20d4fe28ff9976d88e6f68614b7'
BASES = (source, *prior.BASES[:3])
MINIMUM = 9_000_000_000
OLDER = (space.CADENCE, space.SEQUENCE, space.ASCENT, space.STITCH,
         space.REACH, space.GROW, space.SUSTAIN, space.SWEEP)
validate = _bind(ascent_space.validate, source=source,
                 check=lambda ok, _: check(ok, 'Changed Outlook intermediate retirement'))


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [p.name for p, _ in bases] == [space.OUTLOOK, space.SUMMIT, space.UNROLL, space.CADENCE],
          'Changed Traverse bases after Outlook')


_seeds = _bind(prior._seeds, check_bases=check_bases)


def _previous_record(evidence, binding):
    complete = evidence/'complete.json'
    check(evidence.resolve(strict=True) == evidence and d.digest(_regular(complete)) == HEADROOM,
          'Unreviewed Outlook headroom receipt')
    receipts = [p for p in evidence.iterdir() if p != complete]
    record = _read(complete)
    check(record == prior._record(evidence, binding, receipts, record['free']),
          'Changed Outlook headroom receipt')
    return [*receipts, complete]


def previous_cleanup(after, devices):
    """Authenticate the exact Summit handoff and every earlier retirement receipt."""
    summit = prior.source.TARGET.absolute()/prior.ATTEMPT
    report = summit/'summit.verified.json'
    check(after == source.TARGET.absolute()/ATTEMPT and after.resolve(strict=True) == after
          and d.digest(_regular(after/'selection.json')) == SELECTION
          and d.digest(_regular(summit/'selection.json')) == prior.SELECTION
          and d.digest(_regular(after/'claimed.json')) == d.digest(_regular(summit/'claimed.json'))
          == space.shared_failed.PINS['claimed.json']
          and prior.source.LAUNCH == plan.parents.LAUNCH and d.digest(_regular(report)) == plan.parents.REPORT
          and len(devices) == len(set(devices)) == 2, 'Changed Outlook or Summit handoff')
    for folder, key in ((summit, prior.source.LAUNCH), (after, source.LAUNCH)):
        check(_read(folder/'deployed.json') == dict(key=key, devices=devices, attempt=folder.name),
              'Changed deployment before Traverse')
    for entry, job in zip(_read(report)['devices'], ('summit-a', 'summit-b'), strict=True):
        check(entry['job'] == job and d.digest(_regular(summit/(job+'.tar.gz'))) == entry['archive'],
              'Changed Summit terminal archive')
    binding = dict(launch=source.LAUNCH, campaign=SELECTION, selection=prior.SELECTION,
                   devices=devices, summit=plan.parents.REPORT)
    evidence = after.parent.parent/('reclaim-e1351-'+ATTEMPT)
    return {*prior.previous_cleanup(summit, devices), *records(prior.source, summit),
            report, summit/'load.jsonl', after/'selection.json', after/'claimed.json', after/'deployed.json',
            *(after.parent/name for name in prior.summit.PACKAGE), *_previous_record(evidence, binding)}


def _window_record(after, binding):
    intent, done = (after/f'retire-window.{s}.json' for s in ('intent', 'done'))
    size = validate(_read(intent), _read(done))
    return dict(binding=binding, bytes=size, files={p.name: d.digest(_regular(p)) for p in (intent, done)})


def _window_status(after, binding, marker):
    files = [after/f'retire-window.{s}.json' for s in ('intent', 'done')]
    if not any(map(os.path.lexists, (*files, marker))):
        return None
    check(all(map(os.path.lexists, (*files, marker)))
          and _read(marker) == _window_record(after, binding), 'Inspect incomplete Outlook retirement')
    return d.digest(_regular(marker))


def _bounded_study(batches):
    # _batches is referenced by the inner dispatch, so bind a private
    # globals copy and check that nested interface before installing it.
    study = _bind(prior._study)
    check(any(getattr(c, 'co_name', None) == 'dispatch' and '_batches' in c.co_names
              for c in study.__code__.co_consts), 'Changed closed-study dispatcher')
    study.__globals__['_batches'] = batches
    return study


def _older(ssh, devices, secret, verify, evidence):
    """Resume older transactions under their original archive and worker locks."""
    summit = prior.source.TARGET.absolute()/prior.ATTEMPT
    receipts = []
    pending = set(evidence.iterdir())

    def batches(root, *args):
        # Recheck existing transactions in order. A gap cannot expand the
        # removal set. Check available space again before each new batch.
        for index, batch in enumerate(prior._batches(root, *args)):
            stem = root.name.split('-')[1]+f'-{index:02d}'
            if pending:
                pair = {evidence/f'{stem}.{tag}.json' for tag in ('preview', 'done')}
                check(pair <= pending, 'Inspect incomplete or unexpected older retirement')
                pending.difference_update(pair)
            elif prior._space(ssh) >= MINIMUM:
                return
            yield batch

    study = _bounded_study(batches)
    history = prior._history(summit, devices)
    for project in (space.SUMMIT, space.UNROLL, *OLDER):
        if not pending and prior._space(ssh) >= MINIMUM:
            break
        old, launch, selection = next(history)
        check(old.parent.name == project, 'Unexpected predecessor in reclaim history')
        if project in (space.SUMMIT, space.UNROLL):
            continue
        verify()
        store = d.archives(project, secret)['scratch']
        receipts.extend(study(ssh, old, launch, selection, store, devices, verify, evidence))
        verify()
    check(not pending, 'Unmatched historical receipts')
    return receipts


def _recover(ssh, after, devices, secret, verify, binding, evidence, window):
    """The first pass validates both terminal archives and protects updates 16, 20 and 40."""
    marker = evidence/'window.json'
    older = evidence/'older'
    if window is None:
        check(not any(older.iterdir()), 'Older retirement before Outlook')
        spec = retire_rounds.window_reader(space.OUTLOOK).protocol()
        _window(source, ('outlook-a', 'outlook-b'))
        store = d.archives(space.OUTLOOK, secret)['scratch']
        check(spec.launch == source.LAUNCH and store.bucket == BUCKET
              and store.run == space.OUTLOOK and store.lane == 'scratch', 'Wrong Outlook archive')
        verify()
        size = retire_rounds.handoff(ssh, after, spec, store, devices, verify)
        verify()
        record = _window_record(after, binding)
        check(record['bytes'] == size, 'Changed Outlook retirement size')
        _save(marker, record)
        window = _window_status(after, binding, marker)
    def stable():
        verify()
        check(window == _window_status(after, binding, marker), 'Changed Outlook retirement')

    stable()
    receipts = _older(ssh, devices, secret, stable, older)
    stable()
    return window, receipts


def prepare(ssh, folder, key, after, receipt, lease, devices, tools, guard, budget):
    from after_outlook import decision, previous

    guard()
    check(folder.parent == Path('.neural', space.TRAVERSE).absolute() == plan.TARGET.absolute()
          and key and key == plan.LAUNCH and after == source.TARGET.absolute()/ATTEMPT
          and lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == len(devices) == 2
          and space.LIVE_BYTES + space.upload_limit(space.TRAVERSE) == prior.MINIMUM == MINIMUM
          and (plan.MID, plan.ROUNDS) == (120, 240)
          and tuple(j['name'] for j in plan.jobs()) == ('traverse-a', 'traverse-b')
          and all(cloud_queue.span_job(j) for j in plan.jobs()), 'Changed Traverse scope or reserve')
    token = _read(receipt.with_suffix('.stream'))
    check(token['lease'] == lease and token['claimed'] == str(folder/'claimed.json')
          and token['campaign'] == d.digest(_regular(folder/'selection.json'))
          and token['sha256'] == d.digest(_regular(folder/'claimed.json')) == space.shared_failed.PINS['claimed.json'],
          'Wrong Traverse claim')
    bases = follow.staging_bases(folder, receipt, lease['id'], after)
    check_bases(bases)
    proof = after/'outlook.verified.json'
    paths = {*previous_cleanup(after, devices), *records(source, after), proof, after/'load.jsonl',
             folder/'selection.json', folder/'claimed.json', *(folder.parent/name for name in prior.summit.PACKAGE)}
    stamps = {p: tapes._stamp(_regular(p)) for p in paths}
    binding = dict(launch=key, campaign=token['campaign'], selection=SELECTION, devices=devices,
                   headroom=HEADROOM, outlook=decision(proof, previous.report))
    evidence = folder.parent.parent/('reclaim-e1359-'+folder.name)
    older, marker, complete = (evidence/k for k in ('older', 'window.json', 'complete.json'))
    staging = [folder/k for k in ('staging.json', 'deployed.json')]
    window = _window_status(after, binding, marker)

    def record(receipts, free):
        check(evidence.resolve(strict=True) == evidence and older.resolve(strict=True) == older
              and set(evidence.iterdir()) - {complete} == ({older, marker} if window else {older})
              and (window or not receipts), 'Unexpected Traverse evidence')
        result = prior._record(older, dict(binding, window=window), receipts, free)
        result['bytes'] += _read(marker)['bytes'] if window else 0
        return result

    if any(map(os.path.lexists, (complete, *staging))):
        saved = _read(complete)
        check(saved == record(list(older.iterdir()), saved['free']), 'Changed Traverse receipt')
        if not any(map(os.path.lexists, staging)):
            owner._owner(receipt, token, folder)
            check(d.devices(ssh, lease['gpu']) == devices and prior._space(ssh) >= MINIMUM,
                  'Lost Traverse reserve before staging')
            _seeds(ssh, bases, guard)
        return
    follow._unstaged(folder, key)
    check(follow.pin_sequence([(folder, key, after)], receipt, lease['id'], write=False)
          == token['campaign'], 'Wrong Traverse selection')

    def verify():
        guard()
        owner._owner(receipt, token, folder)
        check(not any(map(os.path.lexists, (complete, *staging)))
              and all(tapes._stamp(_regular(p)) == stamp for p, stamp in stamps.items())
              and ssh.get_transport().get_remote_server_key().fingerprint == token['host']
              and d.v.watching(receipt) and d.devices(ssh, lease['gpu']) == devices,
              'Changed worker, owner or Outlook evidence')
        guard()

    budget.reserve(16_777_216)
    verify()
    _seeds(ssh, bases, verify)
    evidence.mkdir(exist_ok=True)
    check(evidence.resolve(strict=True) == evidence, 'Unsafe Traverse evidence')
    older.mkdir(exist_ok=True)
    check(older.resolve(strict=True) == older and set(evidence.iterdir()) == ({older, marker} if window else {older}),
          'Unexpected Traverse evidence')
    receipts = []
    if prior._space(ssh) < MINIMUM or any(older.iterdir()):
        secret, = d.credentials(tools, ['r2-checkpoints'])
        window, receipts = _recover(ssh, after, devices, secret, verify, binding, evidence, window)
    _seeds(ssh, bases, verify)
    verify()
    result = record(receipts, prior._space(ssh))
    _save(complete, result)
    check(_read(complete) == result, 'Incomplete Traverse receipt')
    print('Verified Traverse headroom after Outlook', result['free'], flush=True)
