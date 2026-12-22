"""E1386. Keep planning policies near the ordinary time limit per GPU.

Use fork_budget.py --follow on the trusted operator. Select among
verified publications by elapsed training time alone.
"""
from argparse import ArgumentParser
from hashlib import file_digest
import json
from math import isfinite
from pathlib import Path
import shutil
import sys
import tarfile
from tempfile import TemporaryDirectory
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim, _encode
from checkpoint_window import digest, regular, require
import circuit_panels
import fork_assignment
import fork_panels
import fork_receipt
from peer_follow import save
import published_window
import traverse_results


ROOT = Path('.neural/planning-budget-e1386')
LANES = ('lane0', 'lane1')
TOTAL = 2*traverse_results.plan.ROUNDS


def journal(lines, name):
    """Only publication counts. Backup timestamps include upload latency."""
    records = []
    for line in lines:
        parts = line.split()
        if parts[:3] == [name, 'backed', 'up']:
            parts.pop(2)
        elif parts[:2] != [name, 'completed']:
            continue
        require(len(parts) == 6 and len(parts[4]) == 64, 'Malformed publication')
        count = int(parts[3])
        if parts[1] == 'completed':
            require(count in (0, TOTAL), 'Short terminal publication')
            count = TOTAL
        require(0 < count <= TOTAL and (not records or count >= records[-1][0])
                and int(parts[2]) == len(records)+1, 'Regressed or missed publication')
        records.append((count, parts[4]))
    return records


def tips(count):
    require(2 <= count <= TOTAL, 'Both learners must have a checkpoint')
    return {lane: f'{lane}/{(count-1-slot)//2:04d}' for slot, lane in enumerate(LANES)}


def eligible(elapsed, cap):
    require(all(isfinite(t) and t > 0 for t in (elapsed, cap)), 'Invalid training clock')
    return .925*cap <= elapsed <= cap


def choose(counts, files, cap):
    """Use all publications, even if the live observer missed a backup."""
    require(TOTAL in counts, 'Missing final publication')
    choice = None
    for n in sorted(counts):
        if n < 2:
            continue
        markers = {lane: json.loads(files[key+'.ready.json']) for lane, key in tips(n).items()}
        elapsed = max(m['wall_s'] for m in markers.values())
        if eligible(elapsed, cap):
            choice = dict(count=n, games=n*432, seconds=elapsed, limit=cap, fraction=elapsed/cap,
                          checkpoints={k: m['files']['.pt'] for k, m in markers.items()})
    return choice


def checked(attempt, receipt, results):
    report = json.loads(regular(attempt/receipt).read_bytes())
    require(report == json.loads(json.dumps(results.report(attempt), allow_nan=False))
            and tuple(d['job'] for d in report['devices']) == tuple(fork_receipt.ORDER)
            and report['games'] == 2*TOTAL*432, 'Different terminal report')
    return {d['job']: d for d in report['devices']}


def retain(path, name, wanted, folder):
    """Stream only the two verified model members. Never deserialize weights."""
    pending = {f'.neural/{name}/{stem}.pt': pin for stem, pin in wanted.items()}
    require(len(pending) == len(set(pending.values())) == 2, 'Expected two separate learners')
    with tarfile.open(regular(path), 'r|gz') as source:
        for member in source:
            if member.name not in pending:
                continue
            require(member.isfile() and 0 < member.size <= 64 << 20, 'Unexpected checkpoint member')
            pin = pending.pop(member.name)
            circuit_panels.pin(folder/(pin+'.pt'), source.extractfile(member).read(), pin)
            if not pending:
                return
    raise ValueError('Missing live checkpoints')


def capture(attempt, field, job, course, scripts, cap, count, sha):
    name = job['name']
    path = regular(attempt/(name+'.tar.gz'))
    require(0 < path.stat().st_size <= 768 << 20, 'Unexpected archive size')
    # Release the live Windows file before any long-running review.
    with TemporaryDirectory(dir=ROOT) as tmp:
        folder = Path(tmp)
        archive = folder/path.name
        shutil.copyfile(path, archive)
        with archive.open('rb') as f:
            if file_digest(f, 'sha256').hexdigest() != sha:
                return False  # A newer publication is arriving.
        shutil.copyfile(regular(attempt/'campaign.log'), folder/'campaign.log')
        files, window, archive_sha = published_window.read(folder, job)
        stats = field.results._review(files, window, job, course, scripts)
        require(archive_sha == sha and window['count'] == count, 'Different published prefix')
        clock = stats['pace']
        if clock and eligible(clock['wall_s'], cap):
            wanted = {stem: json.loads(files[stem+'.ready.json'])['files']['.pt']
                      for stem in tips(count).values()}
            retain(archive, name, wanted, ROOT/'weights')
            print('Captured', field.receipt, name, count, clock['wall_s'], cap, sha, flush=True)
        else:
            print('Outside budget window', name, count, clock and clock['wall_s'], cap, flush=True)
        return True


def published(attempt, field, name):
    """Require the complete operator upload record before selecting a time."""
    raw = regular(attempt/'outbox/uploads.json').read_bytes()
    rows = json.loads(raw)['rows']
    require(raw == _encode(dict(version=1, rows=rows, sha256=fork_assignment.digest(_encode(rows)))),
            'Changed upload record')
    items = []
    for row in rows:
        item = row['item']
        if item['job'] != name:
            continue
        meta = item['metadata']
        require(item['plan'] == field.plan.LAUNCH and meta['attempt'] == attempt.name
                and item['step'] == len(items)+1 and tuple(fork_receipt.ORDER)[item['slot']] == name
                and row['record'] == dict(complete=item['terminal'], step=item['step'], sha256=item['digest']),
                'Pending or unmatched publication')
        items.append((meta['count'], item['digest']))
    lines = regular(attempt/'campaign.log').read_text().splitlines()
    require(items and items == journal(lines, name), 'Changed publication sequence')
    return items


def saved(files):
    clock = json.loads(files['study.json'])['clock']
    return {e['index']+1: e['clock']-clock['start'] for run in clock['runs']
            for e in run['events'] if e['event'] == 'saved'}


def caps():
    root = traverse_results.plan.TARGET.absolute()/fork_assignment.ATTEMPT
    require(digest(root/'selection.json') == fork_assignment.SELECTION, 'Wrong ordinary training run')
    ordinary = checked(root, 'traverse.verified.json', traverse_results)
    limits = {}
    jobs, _, _ = traverse_results._inputs(root)
    for job in jobs:
        name = job['name']
        d = ordinary[name]
        if d['resumed']:
            limits[name] = None
            continue
        files, manifest, sha = published_window.read(root, job)
        require(sha == d['archive'] and manifest['terminal'], 'Different ordinary archive')
        limits[name] = dict(marker=max(d['training'][lane]['wall_s'] for lane in LANES),
                            saved=saved(files)[TOTAL], full=d['totals']['seconds'], archive=sha)
        del files
    return limits


def deployment(path):
    return json.loads(regular(path/'deployed.json').read_bytes())['devices']


def finalize(wave, field, attempt, jobs, limits):
    d = checked(attempt, field.receipt, field.results)
    base = traverse_results.plan.TARGET.absolute()/fork_assignment.ATTEMPT
    require(deployment(base) == deployment(attempt), 'Changed physical GPU assignments')
    result = {}
    for job in jobs:
        name = job['name']
        entries = published(attempt, field, name)
        files, window, sha = published_window.read(attempt, job)
        require(window['terminal'] and entries[-1] == (TOTAL, sha) and sha == d[name]['archive'],
                'Expected matching terminal archive')
        cap = limits[name]
        counts = dict(entries)
        point = None
        if cap and not d[name]['resumed']:
            point = choose(counts, files, cap['marker'])
        if point:
            n = point['count']
            gates = saved(files)
            alternate = max((i for i in counts if i >= 2 and eligible(gates[i], cap['saved'])), default=None)
            point.update(saved_s=gates[n], gate_count=alternate, publication=counts[n],
                         updates={k: int(v.split('/')[1])+1 for k, v in tips(n).items()})
            if n == TOTAL:
                require(point['checkpoints'] == d[name]['endpoints'], 'Changed terminal weights')
            else:
                for pin in point['checkpoints'].values():
                    require(digest(ROOT/'weights'/(pin+'.pt')) == pin, 'Changed budget checkpoint')
        result[name] = dict(method=fork_receipt.ORDER[name][wave], limit=cap, chosen=point,
                            terminal=sha, resumed=d[name]['resumed'])
        del files
    return result


def follow(wave, limits):
    _, field, attempt = fork_panels.study(wave)
    jobs, course, scripts = field.results._inputs(attempt)
    log = attempt/'campaign.log'
    seen = {}
    while not (attempt/field.receipt).exists():
        if log.is_file():
            lines = regular(log).read_text().splitlines(keepends=True)
            for job in jobs:
                name = job['name']
                entries = journal((line for line in lines if line.endswith('\n')), name)
                if not entries or not limits[name]:
                    continue
                count, sha = entries[-1]
                if sha != seen.get(name) and 2 <= count < TOTAL:
                    if capture(attempt, field, job, course, scripts, limits[name]['marker'], count, sha):
                        seen[name] = sha
        time.sleep(30)
    result = finalize(wave, field, attempt, jobs, limits)
    target = ROOT/f'wave{wave}.json'
    if not target.exists():
        save(target, result, exclusive=True)
    require(json.loads(regular(target).read_bytes()) == result, 'Changed selection')
    print('Selected', wave, json.dumps(result), flush=True)


def run():
    require(ROOT.resolve() == ROOT.absolute() and (ROOT/'weights').resolve() == (ROOT/'weights').absolute(),
            'Unsafe budget observer path')
    ROOT.mkdir(exist_ok=True)
    with _claim(ROOT):
        base = traverse_results.plan.TARGET/fork_assignment.ATTEMPT
        while not (base/'traverse.verified.json').exists():
            time.sleep(30)
        limits = caps()
        print('Ordinary device limits', limits, flush=True)
        for wave in (0, 1):
            follow(wave, limits)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('--follow', action='store_true')
    if cli.parse_args().follow:
        run()
    else:
        print(json.dumps(caps(), allow_nan=False))
