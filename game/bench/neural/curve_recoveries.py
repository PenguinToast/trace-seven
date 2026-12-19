"""Check original recoveries and accepted replacements from a terminal Scratch curve.

From game/ run python -IB bench/neural/curve_recoveries.py ATTEMPT --exe LISTENER --sha256 PIN
after verifying that study. Each case is evaluated against the current TS
oracle. No weights are loaded and no provisional tape is changed.
"""
import argparse
from hashlib import file_digest
import json
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import digest, require
import heads_replicates as heads


def cases(files, stem):
    """Group disputed and retired games separately, even in the same update."""
    raw = files[stem+'.audit.json']
    marker = json.loads(files[stem+'.ready.json'])
    require(marker['files']['.audit.json'] == digest(raw), 'Changed recovery audit')
    audit = json.loads(raw)
    replayed, disputed = audit['replayed'], audit['disputed']
    require(all(type(i) is int and 0 <= i < 432 for i in replayed)
            and all(type(i) is int for i in disputed)
            and len(set(replayed)) == len(replayed) and len(set(disputed)) == len(disputed)
            and set(disputed) <= set(replayed), 'Bad recovery ordinals')
    modes = []
    if disputed:
        modes.append(('--conflict', set(disputed)))
    if len(replayed) > len(disputed):
        modes.append(('--retired', set(replayed)-set(disputed)))
    return modes


def pairs(rows, mode, ids):
    expected = {'continued'} if mode == '--retired' else {'original', 'invalid-continuation', 'terminal-prefix'}
    require(len(rows) == 2*len(ids), 'Missing original or replacement')
    found = set()
    for original, accepted in zip(rows[::2], rows[1::2], strict=True):
        deal = original['deal']
        require(deal == accepted['deal'] and deal in ids and deal not in found
                and original['kind'] in expected and accepted['kind'] == 'accepted',
                'Wrong case or phase')
        found.add(deal)
        for row in (original, accepted):
            proof, ref = row['result'], row['evidence']
            require(type(proof['passed']) is bool and ref['deal'] == deal and ref['steps'] == proof['steps']
                    and (not proof['passed'] or (proof['checked'] == ref['steps']
                         and proof['listeners'] == proof['states'] == ref['steps']+1)),
                    'Incomplete verification')
    return all(r['result']['passed'] for r in rows)


def review(files, stem, modes, exe):
    with tempfile.TemporaryDirectory() as temp:
        # Fixed names only. No extraction of arbitrary archive paths or weights.
        path = Path(temp)/Path(stem).name
        for suffix in ('.json', '.ready.json', '.audit.json', '.choices.json', '.provisional.json',
                       '.retry.json', '.referee.json', '.disputed.json', '.disputes.json'):
            if stem+suffix in files:
                path.with_suffix(suffix).write_bytes(files[stem+suffix])
        for mode, ids in modes:
            cmd = ['node', '--import', './bench/rust/listener_preload.ts', 'bench/rust/recoveries.ts',
                   '--exe', str(exe), '--listeners', mode, str(path.with_suffix('.json'))]
            if mode == '--conflict':
                cmd.append('--invalid-choice')
            result = subprocess.run(cmd, stdout=subprocess.PIPE, timeout=600)
            rows = [json.loads(line) for line in result.stdout.splitlines()]
            passed = pairs(rows, mode, ids)
            require(result.returncode == int(not passed), 'Diagnostic exit status disagrees with results')
            yield from rows


def run(attempt, exe, sha256):
    def pinned():
        with exe.open('rb') as stream:
            require(file_digest(stream, 'sha256').hexdigest() == sha256, 'Wrong listener binary')
    pinned()
    spec = curve_results.study_for(attempt.parent)
    jobs, _ = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    counts = dict(updates=0, cases=0, steps=0, failed=0)
    for job in jobs:
        name = job['name']
        files, _ = heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], extended=True, curve=True)
        for lane in curve_results.LANES:
            for i in range(spec.rounds):
                stem = f'{lane}/{i:04d}'
                counts['updates'] += 1
                modes = cases(files, stem)
                if not modes:
                    continue
                pinned()
                for row in review(files, stem, modes, exe):
                    counts['cases'] += row['kind'] == 'accepted'
                    counts['failed'] += not row['result']['passed']
                    counts['steps'] += row['evidence']['steps']
                    print(json.dumps(dict(job=name, stem=stem, **row)), flush=True)
        del files
    pinned()
    return dict(archives=receipts, listener=sha256, **counts)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--sha256', required=True)
    args = parser.parse_args()
    totals = run(args.attempt, args.exe.resolve(strict=True), args.sha256)
    print(json.dumps(totals))
    sys.exit(int(totals['failed'] > 0))
