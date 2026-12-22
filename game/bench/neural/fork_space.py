"""E1389. Recover the claimed first planning deployment before staging.

Run on the trusted operator with --receipt LEASE --ssm-tools SSM.
Default checks inputs only. --resume retires verified duplicate worker
files and resumes the original claim on the same two GPUs.
"""
from argparse import ArgumentParser
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import after_outlook
import after_outlook_space as prior
from async_snapshot import _claim
from closed_generations import _regular
import expired_inputs as owner
from expired_inputs import _read
import fork_assignment
import fork_panels
import fork_plan
from rated_traffic import QuotedBudget
from shared_space import _save
from span_window import _bind
import stream_follow as follow
from stream_follow import check, d
import stream_space as space
import summit_reclaim as reclaim


REPORTS = {
    space.TRAVERSE: '8fdc89aed92eedac449dfc4f864cfc032165089c28955afca97535da03f29f2d',
    space.OUTLOOK: 'd09f4bb5ade3bee84afcdd6ab6924e5549ad6afa9fc0393dcfeca749c0668878',
}
SHORT = {space.OUTLOOK: REPORTS[space.OUTLOOK]}
PRIOR = '01f33ffc71e628068796742a729649fff8eb8104af51f79ef07c77e9432c9cb7'
BASES = (fork_plan.original, *prior.BASES[:3])
MINIMUM = 9_000_000_000
copies = _bind(reclaim._copies, STUDIES=tuple(REPORTS), SHORT=SHORT)
private = _bind(reclaim._private, _copies=copies)
batches = _bind(reclaim._batches, _private=private, SHORT=SHORT)
study = prior._bounded_study(batches)
study.__globals__['SHORT'] = SHORT


def check_bases(bases):
    check(bases == [(p.TARGET.absolute(), p.LAUNCH) for p in BASES]
          and [p.name for p, _ in bases] == [space.TRAVERSE, space.OUTLOOK, space.SUMMIT, space.UNROLL],
          'Different planning seeds')


seeds = _bind(reclaim._seeds, check_bases=check_bases)


def sources(after, devices):
    proof = after.parent.parent/('reclaim-e1359-'+after.name)/'complete.json'
    check(d.digest(_regular(proof)) == PRIOR, 'Changed previous retirement')
    for base, attempt, pin in [(BASES[0], fork_assignment.ATTEMPT, fork_assignment.SELECTION),
                               (BASES[1], after_outlook.ATTEMPT, after_outlook.SELECTION)]:
        path = base.TARGET.absolute()/attempt
        name = base.TARGET.name
        label = name.split('-')[1]
        check(d.digest(_regular(path/'selection.json')) == pin
              and d.digest(_regular(path/'claimed.json')) == space.shared_failed.PINS['claimed.json']
              and _read(path/'deployed.json') == dict(attempt=attempt, key=base.LAUNCH, devices=devices)
              and d.digest(_regular(path/(label+'.verified.json'))) == REPORTS[name],
              'Changed previous handoff or training report')
        yield path, base.LAUNCH, pin


def recover(folder, after, receipt, tools, key):
    token = _read(receipt.with_suffix('.stream'))
    lease = token['lease']
    devices = _read(after/'deployed.json')['devices']
    bases = follow.staging_bases(folder, receipt, lease['id'], after)
    check_bases(bases)
    check(lease['id'] == space.shared_failed.INSTANCE and lease['gpus'] == len(set(devices)) == len(devices) == 2
          and space.LIVE_BYTES + space.upload_limit(folder.parent.name) == MINIMUM
          and token['campaign'] == fork_panels.SELECTION[0] == d.digest(_regular(folder/'selection.json'))
          and key == fork_plan.PINS[0][1] and after == BASES[0].TARGET.absolute()/fork_assignment.ATTEMPT,
          'Unexpected planning lease or selection')
    old = list(sources(after, devices))

    def guard():
        owner._owner(receipt, token, folder)
        follow._unstaged(folder, key)
        check(d.v.watching(receipt) and d.digest(_regular(folder/'selection.json')) == token['campaign'],
              'Changed owner or deployment')

    guard()
    api, secret = d.credentials(tools, ['vast-api-key', 'r2-checkpoints'])
    vast = d.v.Vast(api)
    d.lease.check(vast, receipt, lease)
    budget = QuotedBudget(receipt, vast, lease, guard)
    evidence = folder.parent.parent/('reclaim-e1389-'+folder.name)
    check(evidence.resolve() == evidence, 'Unexpected receipt folder')
    evidence.mkdir(exist_ok=True)
    complete = evidence/'complete.json'
    with d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
        def verify():
            guard()
            check(ssh.get_transport().get_remote_server_key().fingerprint == token['host']
                  and d.devices(ssh, lease['gpu']) == devices, 'Changed worker')

        verify()
        budget.reserve(16_777_216)
        seeds(ssh, bases, guard)
        free = reclaim._space(ssh)
        print('Initial free bytes', free, flush=True)
        binding = dict(selection=token['campaign'], prior=PRIOR, reports=REPORTS, devices=devices)
        if complete.exists():
            saved = _read(complete)
            check(free >= MINIMUM and saved == reclaim._record(evidence, binding,
                  [p for p in evidence.iterdir() if p != complete], saved['free']), 'Changed completion')
            return
        receipts = []
        for prior_path, launch, pin in old:
            verify()
            store = d.archives(prior_path.parent.name, secret)['scratch']
            receipts.extend(study(ssh, prior_path, launch, pin, store, devices, guard, evidence))
            print('Verified retirement', prior_path.parent.name, reclaim._space(ssh), flush=True)
        verify()
        seeds(ssh, bases, guard)
        free = reclaim._space(ssh)
        print('Final free bytes', free, flush=True)
        record = reclaim._record(evidence, binding, receipts, free)
        _save(complete, record)
        check(_read(complete) == record, 'Changed headroom receipt')


def run(receipt, tools, resume):
    receipt = receipt.resolve(strict=True)
    after = BASES[0].TARGET.absolute()/fork_assignment.ATTEMPT
    _, field, folder = fork_panels.study(0)
    key = field.plan.LAUNCH
    check(follow.pin_sequence([(folder, key, after)], receipt, space.shared_failed.INSTANCE, write=False)
          == fork_panels.SELECTION[0], 'Different first planning campaign')
    follow._unstaged(folder, key)
    old = list(sources(after, _read(after/'deployed.json')['devices']))
    print('Checked original selection and', len(old), 'closed sources', flush=True)
    if resume:
        publish = follow.terminal_reporter(folder)
        with _claim(folder):
            with _claim(folder/'outbox'):
                recover(folder, after, receipt, tools, key)
            follow.run(folder, receipt, key, space.shared_failed.INSTANCE, tools, after=after, quoted=True)
        print('Verified planning wave zero', publish()['games'], flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--receipt', required=True, type=Path)
    cli.add_argument('--ssm-tools', dest='tools', type=Path, required=True)
    cli.add_argument('--resume', action='store_true')
    run(**vars(cli.parse_args()))
