"""E1455. Remove redundant round files for the completed first planning wave.

Run from the Windows operator. The default checks identity locally.
--apply also verifies the terminal archives against R2 and the retained
worker before each batch is retired. Keep both inputs and weights.
"""
from argparse import ArgumentParser
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from after_outlook_space import _bounded_study
from fork_space import (QuotedBudget, _read, _regular, _save, check,
                        d, follow, fork_panels, fork_plan, reclaim, space)


REPORT = 'ea364c207576b6089fc12a41b0e3f633f40948f71be21183c0a2350b4317e8bc'


def batches(root, launch, names, rounds, report):
    check(root == fork_plan.TARGETS[0].absolute() and launch == fork_plan.PINS[0][1]
          and names == [['traverse-a'], ['traverse-b']] and len(rounds) == 10, 'Wrong retired wave')
    check(sum(len(row) for targets, _, _ in rounds for row in targets.values()) == 2888
          and sum(sum(sizes.values()) for _, _, sizes in rounds) == 1512815273, 'Changed tape count or size')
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


def run(receipt, tools, apply):
    receipt = receipt.resolve(strict=True)
    _, first, old = fork_panels.study(0)
    _, second, live = fork_panels.study(1)
    plan, key = first.plan.LAUNCH, second.plan.LAUNCH
    lease, token = _read(receipt), _read(receipt.with_suffix('.stream'))
    devices = _read(live/'deployed.json')['devices']
    check(lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == 2
          and token['campaign'] == fork_panels.SELECTION[1] and Path(token['claimed']) == live/'claimed.json'
          and follow.pin_sequence([(live, key, old)], receipt, lease['id'], write=False) == token['campaign']
          and d.digest(_regular(old/first.receipt)) == REPORT, 'Wrong lease or predecessor')
    for folder, launch in [(old, plan), (live, key)]:
        check(_read(folder/'deployed.json') == dict(attempt=folder.name, key=launch, devices=devices),
              'Changed deployment')

    def guard():
        d.lease.check_stream(receipt, token)
        check(d.v.watching(receipt) and time.time()+420 < d.v.project_deadline(receipt, lease)
              and d.digest(_regular(live/'selection.json')) == token['campaign']
              and d.digest(_regular(old/first.receipt)) == REPORT, 'Changed supervision or prior result')

    guard()
    study = _bounded_study(batches)
    print('Checked completed wave and live successor', flush=True)
    if not apply:
        return
    api, secret = d.credentials(tools, ['vast-api-key', 'r2-checkpoints'])
    vast = d.v.Vast(api)
    d.lease.check(vast, receipt, lease)
    budget = QuotedBudget(receipt, vast, lease, guard)
    store = d.archives(old.parent.name, secret)['scratch']
    evidence = old.parent.parent/('reclaim-e1455-'+old.name)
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
        before = reclaim._space(ssh)
        print('Initial free bytes', before, flush=True)
        receipts = study(ssh, old, plan, fork_panels.SELECTION[0], store, devices, guard, evidence)
        verify()
        free = reclaim._space(ssh)
        binding = dict(selection=token['campaign'], prior=REPORT, devices=devices, before=before)
        record = reclaim._record(evidence, binding, receipts, free)
        _save(complete, record)
        check(_read(complete) == record, 'Changed retirement receipt')
        print('Verified bytes', record['bytes'], 'free', free, 'receipt', d.digest(complete), flush=True)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('--receipt', required=True, type=Path)
    parser.add_argument('--ssm-tools', dest='tools', required=True, type=Path)
    parser.add_argument('--apply', action='store_true')
    run(**vars(parser.parse_args()))
