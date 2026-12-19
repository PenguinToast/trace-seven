"""Check original recoveries and accepted replacements from a published Scratch curve.

From game/ run python -IB bench/neural/curve_recoveries.py ATTEMPT --exe LISTENER --sha256 PIN
after verifying that study. Each case is evaluated against the current TS
oracle. No weights are loaded and no provisional tape is changed.
"""
import argparse
from hashlib import file_digest, sha256 as hash_bytes
import json
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import digest, require
import heads_replicates as heads


def oracle_hash():
    """Invalidate incremental evidence on a changed referee, trace writer or Node version."""
    from controls import reference_hash
    here = Path(__file__).resolve()
    h = hash_bytes(reference_hash().encode())
    h.update(subprocess.check_output(['node', '--version']).strip())
    for path in [here, here.with_name('published_window.py'), *sorted((here.parents[1]/'rust').glob('*.ts'))]:
        h.update(path.name.encode()+b'\0'+path.read_bytes().replace(b'\r\n', b'\n')+b'\0')
    return h.hexdigest()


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


def run(attempt, exe, sha256, *, window_job=None, after=None):
    def pinned():
        with exe.open('rb') as stream:
            require(file_digest(stream, 'sha256').hexdigest() == sha256, 'Wrong listener binary')
    pinned()
    spec = curve_results.study_for(attempt.parent)
    jobs, _ = heads.plan(attempt.parent, study=spec)
    counts = dict(updates=0, cases=0, steps=0, failed=0)
    if window_job is None:
        require(after is None, 'Partial recovery needs a specific job')
        receipts = heads.receipts(attempt/'campaign.log', attempt, study=spec)
    else:
        import published_window
        jobs = [j for j in jobs if j['name'] == window_job]
        require(len(jobs) == 1, 'Unknown recovery job')
    for job in jobs:
        name = job['name']
        if window_job is None:
            files, _ = heads.read_archive(attempt/(name+'.tar.gz'), job, receipts[name], extended=True, curve=True)
            stems = [f'{lane}/{i:04d}' for lane in curve_results.LANES for i in range(spec.rounds)]
        else:
            files, manifest, sha = published_window.read(attempt, job)
            receipts = {name: sha}
            oracle = oracle_hash()
            stems, cursor = published_window.remaining(manifest, (sha256, oracle), after)
            counts.update(markers=manifest['count'], terminal=manifest['terminal'], oracle=oracle)
        for stem in stems:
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
    if window_job is not None and not counts['failed']:
        require(oracle_hash() == oracle, 'Oracle changed during verification')
        counts['cursor'] = cursor
    return dict(archives=receipts, listener=sha256, **counts)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--window-job', help='Inspect this job through its latest verified backup')
    parser.add_argument('--after', help='Cursor from a passing check on the same job and listener')
    args = parser.parse_args()
    totals = run(args.attempt, args.exe.resolve(strict=True), args.sha256,
                 window_job=args.window_job, after=args.after)
    print(json.dumps(totals))
    sys.exit(int(totals['failed'] > 0))
