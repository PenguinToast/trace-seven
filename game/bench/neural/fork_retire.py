"""E1455/E1468/E1501. Retire duplicate worker files for a closed planning wave.

Run from the Windows operator. The default checks identity locally.
--apply also verifies the terminal archives against R2 and the retained
worker before each batch is retired. Keep both inputs and weights by
default during inventory. The original E1455 operation covers round
files. E1468 --inputs selects only redundant private staging copies
after E1455, keeping all scored weights and the shared staging base.
E1501 --second covers both kinds of copies on wave one after Advance
has taken over. Never submit the earlier wave's paths in that mode.
"""
from argparse import ArgumentParser
from functools import partial
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from after_outlook_space import _bounded_study
from span_window import _bind
from fork_space import (QuotedBudget, _read, _regular, _save, check,
                        d, follow, fork_panels, fork_plan, reclaim, space)


REPORT = 'ea364c207576b6089fc12a41b0e3f633f40948f71be21183c0a2350b4317e8bc'


SECOND = '9bd839cd1cc08a6997dbec323796f4922e585dbd7874ba285467bd7a067fd643'
ARCHIVE = '67d7c77fb6f467fb34a3338440ffd2347096532b22b51887dd12b3c08015a4a9'
ADVANCE = 'c7a9903357433439e6348cb128539e9c2e63bf6b69652f5dc1b14393eaa43afa'


def batches(root, launch, names, rounds, report, *, wave=0):
    check(wave in (0, 1) and root == fork_plan.TARGETS[wave].absolute() and launch == fork_plan.PINS[wave][1]
          and names == [['traverse-a'], ['traverse-b']] and len(rounds) == 10, 'Wrong retired wave')
    check(sum(len(row) for targets, _, _ in rounds for row in targets.values()) == 2888
          and sum(sum(sizes.values()) for _, _, sizes in rounds) == (1512815273, 1506193269)[wave], 'Changed tape count or size')
    for targets, protected, sizes in rounds:
        keep = {}
        for slot, (job,) in enumerate(names):
            device = report['devices'][slot]
            check(device['job'] == job, 'Unexpected device assignment')
            scores = {f'.neural/{job}/{lane}/{stem}.pt': device[k][lane]
                      for k, stem in [('midpoints', '0119'), ('endpoints', '0239')]
                      for lane in ('lane0', 'lane1')}
            keep[str(slot)] = protected[str(slot)] | scores
        yield targets, keep, sizes


PRIOR = '24c2a678654e4d82db5d1961339e1febd10a62a8e50ae1dd690e9a6eccdf3def'
PACKAGE = '089a9eb72b0dcffd8caa1c27398e34b4904bcbd97d0b8f28788c640f4339f0de'


def copies(project, names, files, ordinary, *, wave=0):
    """The jobs retain Traverse names but live under a different launch."""
    check(wave in (0, 1) and project == fork_plan.ROOTS[wave] and names == [['traverse-a'], ['traverse-b']],
          'Unexpected planning assignment')
    parents = {f'.neural/study/{job}/{k}.pt' for job, in names for k in ('parent', 'lane1')}
    referee = {p for p in files if p.startswith('.neural/referee-source/')}
    check(len(referee) == 508 and len(ordinary) == 677 and ordinary.items() <= files.items()
          and not ordinary.keys() & (parents | referee)
          and {p for p in files if p.startswith('.neural/study/')} == parents, 'Changed private inputs')
    targets = parents | referee | ordinary.keys()
    check(all(not set(p.split('/')) & {'', '.', '..'} and '\\' not in p and
              (p in parents or p in referee or p.startswith('.neural/bounded-ab-source/')
               or p in ('bun', '.neural/progress-e1366', '.neural/progress-e1366'+'ab'[wave],
                        '.neural/long-d/horizon-past.pt')) for p in targets), 'Unexpected staged path')
    return {p: files[p] for p in sorted(targets)}


def private_inputs(root, launch, names, protected, *, wave=0):
    check(wave in (0, 1) and root == fork_plan.TARGETS[wave].absolute() and launch == fork_plan.PINS[wave][1]
          and d.digest(_regular(root/'inputs.tar.gz')) == (PACKAGE, ARCHIVE)[wave], 'Changed planning archive')
    collect = _bind(reclaim._private, _copies=partial(copies, wave=wave), FULL_COPIES={root.name})
    groups = list(collect(root, launch, names, protected))
    for slot in ('0', '1'):
        paths = [p for targets, _, _ in groups for p in targets[slot]]
        check(len(set(paths)) == len(paths) == 1190 and 'inputs.tar.gz' in paths
              and not protected[slot].keys() & set(paths)
              and sum(sizes[slot] for _, _, sizes in groups) == (528985272, 528985325)[wave], 'Changed input inventory')
    return groups


def private_batches(root, launch, names, rounds, report):
    # Reconstruct and verify the prior scope but never send those paths again.
    _, protected, _ = next(batches(root, launch, names, rounds, report))
    yield from private_inputs(root, launch, names, protected)


def second_batches(root, launch, names, rounds, report):
    # Validate both scopes before the first remote inventory. Keep all
    # eight measured checkpoints even while removing the input copies.
    outputs = list(batches(root, launch, names, rounds, report, wave=1))
    inputs = private_inputs(root, launch, names, outputs[0][1], wave=1)
    for slot in ('0', '1'):
        files = [p for targets, _, _ in outputs + inputs for p in targets[slot]]
        keep = {p for _, protected, _ in outputs for p in protected[slot]}
        check(len(keep) == 484 and not keep.intersection(files) and len(set(files)) == len(files),
              'Changed marker or checkpoint coverage')
    yield from outputs
    yield from inputs


def check_base(ssh, root, launch, guard, *, wave=0):
    def same(bases):
        check(bases == [(fork_plan.TARGETS[wave].absolute(), fork_plan.PINS[wave][1])], 'Wrong shared base')
    _bind(reclaim._seeds, check_bases=same)(ssh, [(root, launch)], guard)


def run(receipt, tools, apply, inputs=False, second=False):
    receipt = receipt.resolve(strict=True)
    check(not (inputs and second), 'Cannot combine wave selections')
    wave = int(second)
    _, closed, old = fork_panels.study(wave)
    plan = closed.plan.LAUNCH
    if second:
        import advance_plan
        live = advance_plan.TARGET.absolute()/'attempt-930a70c4f035435a8532016cd8732f67'
        check(live.resolve(strict=True) == live, 'Linked Advance deployment')
        key, campaign, report = advance_plan.LAUNCH, ADVANCE, SECOND
    else:
        _, current, live = fork_panels.study(1)
        key, campaign, report = current.plan.LAUNCH, fork_panels.SELECTION[1], REPORT
    lease, token = _read(receipt), _read(receipt.with_suffix('.stream'))
    devices = _read(live/'deployed.json')['devices']
    check(lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == 2
          and token['campaign'] == campaign and Path(token['claimed']) == live/'claimed.json'
          and follow.pin_sequence([(live, key, old)], receipt, lease['id'], write=False) == token['campaign']
          and d.digest(_regular(old/closed.receipt)) == report, 'Wrong lease or predecessor')
    for folder, launch in [(old, plan), (live, key)]:
        check(_read(folder/'deployed.json') == dict(attempt=folder.name, key=launch, devices=devices),
              'Changed deployment')

    def guard():
        d.lease.check_stream(receipt, token)
        check(d.v.watching(receipt) and time.time()+420 < d.v.project_deadline(receipt, lease)
              and d.digest(_regular(live/'selection.json')) == token['campaign']
              and d.digest(_regular(old/closed.receipt)) == report, 'Changed supervision or prior result')

    guard()
    if inputs:
        prior = old.parent.parent/('reclaim-e1455-'+old.name)/'complete.json'
        check(d.digest(_regular(prior)) == PRIOR, 'Expected E1455 retirement')
        groups = private_inputs(old.parent, plan, [['traverse-a'], ['traverse-b']], {'0': {}, '1': {}})
        print('Planned private copies', sum(len(x) for targets, _, _ in groups for x in targets.values()),
              sum(sum(sizes.values()) for _, _, sizes in groups), flush=True)
    study = _bounded_study(second_batches if second else private_batches if inputs else batches)
    if second and not apply:
        import retire_tapes
        source = _read(old/closed.receipt)
        jobs = closed.plan.jobs()
        rows = {str(i): retire_tapes._archive(old/(job['name']+'.tar.gz'), job, device['archive'], device, 240)
                for i, (job, device) in enumerate(zip(jobs, source['devices'], strict=True))}
        groups = list(second_batches(old.parent, plan, [[j['name']] for j in jobs],
                                     list(retire_tapes._batches(rows, 240)), source))
        print('Closed tapes and inputs', sum(len(x) for targets, _, _ in groups for x in targets.values()),
              sum(sum(sizes.values()) for _, _, sizes in groups), flush=True)
    print('Checked completed wave and live successor', flush=True)
    if not apply:
        return
    api, secret = d.credentials(tools, ['vast-api-key', 'r2-checkpoints'])
    vast = d.v.Vast(api)
    d.lease.check(vast, receipt, lease)
    budget = QuotedBudget(receipt, vast, lease, guard)
    store = d.archives(old.parent.name, secret)['scratch']
    tag = 'reclaim-e1501-' if second else 'reclaim-e1468-' if inputs else 'reclaim-e1455-'
    evidence = old.parent.parent/(tag+old.name)
    check(evidence.resolve() == evidence, 'Unexpected receipt directory')
    evidence.mkdir(exist_ok=True)
    complete = evidence/'complete.json'
    check(not complete.exists() and not complete.is_symlink(), 'Already completed')
    with d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
        def verify():
            guard()
            check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
                  and d.devices(ssh, lease['gpu']) == devices, 'Wrong worker or devices')

        verify()
        budget.reserve(16_777_216)
        if inputs or second:
            check_base(ssh, old.parent, plan, guard, wave=wave)
        before = reclaim._space(ssh)
        print('Initial free bytes', before, flush=True)
        receipts = study(ssh, old, plan, fork_panels.SELECTION[wave], store, devices, guard, evidence)
        verify()
        if inputs or second:
            check_base(ssh, old.parent, plan, guard, wave=wave)
        free = reclaim._space(ssh)
        binding = dict(selection=token['campaign'], prior=report, devices=devices, before=before)
        if second:
            binding.update(shared=ARCHIVE)
        elif inputs:
            binding.update(previous=PRIOR, shared=PACKAGE)
        record = reclaim._record(evidence, binding, receipts, free)
        _save(complete, record)
        check(_read(complete) == record, 'Changed retirement receipt')
        print('Verified bytes', record['bytes'], 'free', free, 'receipt', d.digest(complete), flush=True)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('--receipt', required=True, type=Path)
    parser.add_argument('--ssm-tools', dest='tools', required=True, type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--inputs', action='store_true')
    mode.add_argument('--second', action='store_true')
    parser.add_argument('--apply', action='store_true')
    run(**vars(parser.parse_args()))
