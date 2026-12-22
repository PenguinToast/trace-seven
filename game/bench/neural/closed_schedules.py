"""Remove redundant deal schedules from closed 240-update jobs on the retained worker.

Only the deal JSONs committed by the original plans are eligible. Require
the original paired results and both protected trained endpoints on each
device. Never touch staging inputs, weights, reports, or the active jobs.
"""
import argparse
from contextlib import ExitStack
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_snapshot
from expired_inputs import _read
from rated_traffic import QuotedBudget
import retire_tapes
import shared_failed
from shared_space import _save
from stream_follow import check, d


ROOT = Path('.neural')
OWNERS = {
    'cloud-stitch-e1259': '98db48fecab16552705c546dfbaba498ea1d941a5158d3e9708df017b169dd2d',
    'cloud-ascent-e1268': '33ab158f16065ad7a2f2a3a4615dc41368e97238ef67cf9680fbf4ead366f92b',
}
REPORTS = {
    'cloud-circuit-e851': '25353cddefea1b5ef710aad21aa0551ac8757c14dcd85e1610a11db6c35ae69c',
    'cloud-relay-e859': '31e5fb567645c94354a808bf9a96ce097589e65a083cc8c877138d9b28227029',
    'cloud-stride-e900': 'e4462260266a833117b116baf5d502e365edbdbc63c012a12b7076524539eafd',
    'cloud-credit-e991': '9dafe8f373c111f80556babeed973ae754159430163c2cc1bc47ff3f48650b21',
    'cloud-cache-e1027': '144c3f735f5cbdf1fa975965cdfe4086cf173e25e7b677698e9bcc8d9567f01f',
    'cloud-sweep-e1100': 'dab24697d825e3fa2573a494052a2d3ce3aac8054ecf05c02de706abb5ca4d61',
    'cloud-sustain-e1148': '3bc90edfac338a3880ebf11fb90eb0b34859d29d73e595e7f3d8a08915c57fb7',
    'cloud-grow-e1201': 'ed47764421341a82d6ce62c813fd3278e38e634f1b12c802ca194d87b55f835c',
    'cloud-reach-e1239': 'eef5d2e957a5ed86527f64995515da9047e68abf401bafe8f828abac15874808',
}


def inventory(plan, project, rows):
    targets, protected, sizes, jobs = {}, {}, {}, []
    check(project in REPORTS and project not in OWNERS and plan.TARGET == ROOT/project and plan.ROUNDS == 240
          and 99_000_000 < plan.registration.WORKLOAD_BYTES < 100_000_000 and len(rows) == 2,
          'Unexpected schedule source')
    for i, row in enumerate(rows):
        name = project.split('-')[1]+'-'+'ab'[i]
        check(row['slot'] == i and row['job'] == name == plan.jobs()[i]['name']
              and row['games'] == 207360, 'Wrong completed worker')
        jobs.append([name])
        prefix = f'.neural/{name}/lane'
        targets[str(i)] = {f'{prefix}{j}-workload.json': plan.WORKLOADS[f'{name}-{j}'] for j in (0, 1)}
        protected[str(i)] = {f'{prefix}{j}/0239.pt': row['endpoints'][f'lane{j}'] for j in (0, 1)}
        sizes[str(i)] = 2*plan.registration.WORKLOAD_BYTES
        check(all(row['training'][k]['updates'] == 240 for k in ('lane0', 'lane1'))
              and all(re.fullmatch('[a-f0-9]{64}', pin) for pin in (targets[str(i)] | protected[str(i)]).values()),
              'Incomplete training history')
    return jobs, [(targets, protected, sizes)]


def assignments(folder, devices, reports, resolve):
    key, found = OWNERS[folder.parent.name], {}
    for _ in range(32):
        check(folder.parent.parent == ROOT.absolute() and folder.resolve(strict=True) == folder
              and d.digest(folder/'selection.json') == key, 'Changed selection chain')
        current = _read(folder/'selection.json')
        project = folder.parent.name
        check(current['project'] == project and current['attempt'] == folder.name
              and current['lease'] == shared_failed.LEASE, 'Unexpected assignment')
        if project in reports:
            reader, proof = resolve(project)
            plan = reader.plan
            check(project not in found and current['plan'] == plan.LAUNCH
                  and d.digest(folder/proof) == reports[project]
                  and d.digest(folder/'claimed.json') == shared_failed.PINS['claimed.json']
                  and _read(folder/'deployed.json') == dict(attempt=folder.name, devices=devices, key=plan.LAUNCH),
                  'Changed closed deployment')
            found[project] = (folder, plan, _read(folder/proof)['devices'], {proof: reports[project], 'selection': key})
            if found.keys() == reports.keys():
                return found
        previous = current['after']
        check(re.fullmatch('cloud-[a-z0-9-]+', previous['project'])
              and re.fullmatch('attempt-[a-f0-9]{32}', previous['attempt']), 'Unexpected predecessor')
        folder, key = ROOT.absolute()/previous['project']/previous['attempt'], previous['sha256']
    raise ValueError('Missing schedule sources')


def sources(folder, devices):
    verified = assignments(folder, devices, REPORTS, retire_tapes._training_reader)
    return {k: (path, plan.LAUNCH, *inventory(plan, k, rows), proof)
            for k, (path, plan, rows, proof) in verified.items()}


def active(receipt, token, folder):
    shared_failed.guard(receipt, token)
    check(token['campaign'] == OWNERS[folder.parent.name] == d.digest(folder/'selection.json')
          and token['sha256'] == shared_failed.PINS['claimed.json'] == d.digest(folder/'claimed.json')
          and _read(receipt.with_suffix('.owner')) == dict(claimed=str(folder/'claimed.json'), sha256=token['sha256'])
          and d.v.watching(receipt), 'Changed schedule cleanup owner')


def run(receipt, tools, commit, *, copies=False):
    if copies:
        from closed_copies import verified
        return dispatch(receipt, tools, commit, 'copies-e1281', active, verified)
    return dispatch(receipt, tools, commit, 'deals-e1276', active, lambda f, d: (sources(f, d), None))


def dispatch(receipt, tools, commit, tag, active, verified):
    check(tag in ('copies-e1281', 'deals-e1276', 'reserve-e1391'), 'Unexpected receipt group')
    token = _read(receipt.with_suffix('.stream'))
    folder = Path(token['claimed']).parent
    lease = token['lease']
    active(receipt, token, folder)
    devices = _read(folder/'deployed.json')['devices']
    studies, recheck = verified(folder, devices)
    print('Authenticated', tag, sum(sum(row[3][0][2].values()) for row in studies.values()), flush=True)
    if tools is None:
        check(not commit, 'Missing live operator')
        return
    api, = d.credentials(tools, ['vast-api-key'])
    vast = d.v.Vast(api)
    d.lease.check(vast, receipt, lease)
    budget = QuotedBudget(receipt, vast, lease, lambda: active(receipt, token, folder))
    budget.reserve(2_097_152)
    with d.v.connect(vast, lease, receipt, reconnect=True, fingerprint=token['host']) as ssh:
        def guard():
            active(receipt, token, folder)
            if recheck is not None:
                recheck()
            check(ssh.get_transport().get_remote_server_key().fingerprint == token['host'], 'Changed host')

        guard()
        check(d.devices(ssh, lease['gpu']) == devices and len(set(devices)) == 2, 'Different devices')
        for project, (old, launch, names, batches, proof) in studies.items():
            preview, done = (old/f'{tag}.{stage}.json' for stage in ('preview', 'done'))
            with ExitStack() as locks:
                for directory in (old, old/'outbox'):
                    check(shared_failed.regular(directory/'uploads.lock'), 'Missing original upload lock')
                    locks.enter_context(async_snapshot._claim(directory))
                guard()
                if done.exists():
                    check(_read(done) == dict(_read(preview), committed=True) and _read(done)['proof'] == proof,
                          'Changed earlier receipt')
                    continue
                args = ssh, launch, names, batches, proof, guard
                row = retire_tapes._retire(*args, None)
                print(project, row['files'], row['total_bytes'], flush=True)
                if commit:
                    if not preview.exists():
                        _save(preview, row)
                    check(_read(preview) == row, 'Stale preview')
                    result = retire_tapes._retire(*args, row)
                    check(result == dict(row, committed=True), 'Incomplete retirement')
                    _save(done, result)
                    print('Removed and verified', project, flush=True)
        guard()
        print('Worker free bytes', d.execute(ssh, 'df -B1 --output=avail /tmp | tail -1'))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--ssm-tools', type=Path)
    cli.add_argument('--commit', action='store_true')
    args = cli.parse_args()
    run(args.receipt.absolute(), args.ssm_tools, args.commit)
