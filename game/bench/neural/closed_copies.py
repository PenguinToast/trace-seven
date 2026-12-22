"""E1281. Retire worker copies of measured weights only after reading an independent copy.

Use the trusted operator from game/. Without --ssm-tools, just authenticate
local archives. Add that argument for a remote preview and --commit for
strict removal with live ownership, upload locks and readback.
"""
import argparse
from hashlib import file_digest
from pathlib import Path
import re
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import closed_schedules as old
from expired_inputs import _read
import retire_rounds
import retire_tapes
from stream_follow import check, d


SUCCESSORS = dict(zip(('cloud-circuit-e851', 'cloud-relay-e859', 'cloud-stride-e900', 'cloud-credit-e991',
                       'cloud-cache-e1027', 'cloud-sweep-e1100', 'cloud-sustain-e1148'),
                      ('cloud-relay-e859', 'cloud-stride-e900', 'cloud-credit-e991', 'cloud-cache-e1027',
                       'cloud-sweep-e1100', 'cloud-sustain-e1148', 'cloud-grow-e1201'), strict=True))
SHORT = {
    'cloud-forecast-e907': '3ac8fe96832889adbaf86e90fd981b54e746037abea59e3dbdf63b19e7e3060a',
    'cloud-tempo-e983': 'c6627363fbd773fc885d715b76012e82b18b4875467e6ffd7887d7faa57897e6',
    'cloud-anchor-e1010': '133d8960af61744bdedf743459d31457a8eee135b043b0507fe71545896fc4b7',
    'cloud-context-e1047': '48f375c809c16e4d5e28f715fec34df74ecf2f79977424878db87daf99d7a8a2',
    'cloud-placement-e1056': 'fd50fcf5884c7ace08ebab9493c86b09912c9caaa97941342b28ac903ebd5fba',
    'cloud-age-e1115': '51704e8b7312f535f7c2c57c4dd728805126cc5c70fea95946629d59839d5ea9',
    'cloud-lag-e1165': '1d4481888eeb0fd785aaad552f1e3e10d5e6e26041d97609f218c27c2d4e804e',
    'cloud-route-e1174': '930acf4dc9e5cc33098c0f24dfbf6499640efde30e5c5c3fb2fb8a10f3961984',
}
ARCHIVED = {'cloud-lag-e1165', 'cloud-route-e1174', 'cloud-sweep-e1100', 'cloud-sustain-e1148'}
REPORTS = {k: old.REPORTS[k] for k in SUCCESSORS} | SHORT


def reader(project):
    if project in SHORT:
        return retire_rounds.window_reader(project), project.split('-')[1]+'.verified.json'
    return retire_tapes._training_reader(project)


def copies(path, expected, requested, stamps):
    """No extraction. Authenticate each desired member against its original result."""
    before = retire_tapes._stamp(path)
    check(d.digest(path) == expected, 'Changed independent archive')
    sizes = {}
    with tarfile.open(path, 'r|gz') as archive:
        for entry in archive:
            key = entry.name
            if key in requested:
                check(key not in sizes and entry.isreg() and 30_000_000 < entry.size < 33_000_000,
                      'Unexpected trained weight')
                with archive.extractfile(entry) as f:
                    check(file_digest(f, 'sha256').hexdigest() == requested[key], 'Changed retained weight')
                sizes[key] = entry.size
    check(sizes.keys() == requested.keys() and before == retire_tapes._stamp(path), 'Missing independent copy')
    stamps[path] = before
    return sizes


def inventory(folder, plan, rows, stamps, *, preserve_endpoints=False):
    project = folder.parent.name
    short = project in SHORT
    check(project in REPORTS and plan.TARGET.absolute() == folder.parent and len(rows) == 2
          and (plan.MID, plan.ROUNDS) == ((16, 40) if short else (120, 240)), 'Wrong closed study')
    jobs, targets, protected, sizes = [], {}, {}, {}
    next_weights = {}
    for i, row in enumerate(rows):
        name = project.split('-')[1]+'-'+'ab'[i]
        check(row['job'] == plan.jobs()[i]['name'] == name and row['slot'] == i, 'Wrong closed job')
        jobs.append([name])
        slot, root = str(i), f'.neural/{name}/'
        targets[slot], protected[slot], sizes[slot] = {}, {}, 0
        measured = {}
        for j in (0, 1):
            lane = f'lane{j}'
            check(row['training'][lane]['updates'] == plan.ROUNDS, 'Incomplete worker')
            if short:
                targets[slot][root+lane+'-workload.json'] = plan.WORKLOADS[f'{name}-{j}']
                sizes[slot] += plan.registration.WORKLOAD_BYTES
                protected[slot][root+lane+'/0019.pt'] = row['window']['omitted_commitments'][lane+'/0019.pt']
            for key, n in (('midpoints', plan.MID), ('endpoints', plan.ROUNDS)):
                digest = row[key][lane]
                path = root+lane+f'/{n-1:04d}.pt'
                if preserve_endpoints and n == plan.ROUNDS:
                    protected[slot][path] = digest
                elif project in ARCHIVED:
                    measured[path] = digest
                elif not short and n == plan.ROUNDS:
                    successor = SUCCESSORS[project].split('-')[1]+'-'+'ab'[i]
                    source = f'.neural/study/{successor}/'+('lane1.pt' if j else 'parent.pt')
                    next_weights[source] = (slot, path, digest)
                else:
                    protected[slot][path] = digest
        if measured:
            sizes[slot] += sum(copies(folder/(name+'.tar.gz'), row['archive'], measured, stamps).values())
            targets[slot].update(measured)
            if not short:
                protected[slot][root+'scratch.pt'] = row['training']['lane0']['parent']
    if next_weights:
        successor = old.ROOT.absolute()/SUCCESSORS[project]
        wanted = {p: v[2] for p, v in next_weights.items()}
        check(len(wanted) == 4 and wanted.items() <= _read(successor/'files.json').items(), 'Wrong successor')
        lengths = copies(successor/'inputs.tar.gz', _read(successor/'jobs.json')['inputs'], wanted, stamps)
        for p, (slot, path, digest) in next_weights.items():
            targets[slot][path] = digest
            sizes[slot] += lengths[p]
    for s in ('0', '1'):
        check(targets[s] and protected[s] and not set(targets[s]) & set(protected[s])
              and all(re.fullmatch('[a-f0-9]{64}', h) for h in (targets[s] | protected[s]).values()),
              'Invalid copy inventory')
    return jobs, [(targets, protected, sizes)]


def verified(folder, devices):
    check(folder.parent.name == 'cloud-ascent-e1268', 'Wrong active study')
    studies = old.assignments(folder, devices, REPORTS, reader)
    stamps, result = {}, {}
    for project, (base, plan, rows, proof) in studies.items():
        jobs, batches = inventory(base, plan, rows, stamps)
        result[project] = (base, plan.LAUNCH, jobs, batches, proof)

    def recheck():
        check(len(stamps) == 13 and all(retire_tapes._stamp(p) == s for p, s in stamps.items()),
              'Changed independent archive during retirement')

    recheck()
    return result, recheck


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--receipt', type=Path, required=True)
    cli.add_argument('--ssm-tools', type=Path)
    cli.add_argument('--commit', action='store_true')
    args = cli.parse_args()
    old.run(args.receipt.absolute(), args.ssm_tools, args.commit, copies=True)
