"""E449. Verify sparse terminal training evidence and both development curves.

From game/: python -B bench/neural/window_results.py ATTEMPT [--controller LOG]
Only five model files per device are present. Omitted optimizer commitments
are bound to their original receipts, never reported as measured file hashes.
"""
import argparse
from dataclasses import replace
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results as base
from dual_report import digest, require
import heads_replicates as heads
import ordered_learner
import window_archive


def canonical(doc):
    return json.dumps(doc, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()


def commitments(job, files, hashes, manifest):
    """Rebuild the terminal manifest from the score reader's independent byte measurements."""
    require(job['args'][2:4] == ['--window-curve', '40'], 'Expected a 40-update window curve')
    retained = set(base.PATHS.values())
    require({k for k in hashes if k.endswith('.pt')} == retained
            and all(hashes[k] != digest(b'') for k in retained), 'Missing or unexpected physical checkpoint')
    markers, omitted = {}, {}
    for i in range(40):
        for lane in base.LANES:
            stem = f'{lane}/{i:04d}'
            marker, weight = stem+'.ready.json', stem+'.pt'
            require(marker in files and digest(files[marker]) == hashes.get(marker), 'Missing or changed marker')
            markers[stem] = hashes[marker]
            row = json.loads(files[marker])
            recorded = row['files']['.pt']
            require(isinstance(recorded, str) and re.fullmatch('[0-9a-f]{64}', recorded)
                    and recorded != digest(b'') and [r['iteration'] for r in row['log'] if 'iteration' in r] == [i],
                    stem+' invalid policy receipt')
            if weight in retained:
                require(hashes[weight] == recorded, stem+' changed scored checkpoint')
            else:
                omitted[weight] = recorded
    expected = dict(version=2, count=80, rounds=40, mid=16, terminal=True, job_sha256=digest(canonical(job)),
                    initial=hashes['scratch.pt'], markers=markers, omitted=omitted)
    raw = canonical(expected)
    require(canonical(manifest) == raw == files.get('window.json') and digest(raw) == hashes.get('window.json'),
            'Changed terminal window, progress, job or commitments')
    return omitted


def terminal(path, job, files, hashes):
    # The outer reader already checked the compressed archive against its
    # controller receipt. Independently run the restore and publication checks.
    return commitments(job, files, hashes, window_archive.validate(path, job, terminal=True))


def protocol():
    import window_plan as plan
    require(plan.ROUNDS == 40 and tuple(plan.SEEDS) == ('window-a', 'window-b')
            and digest(Path(ordered_learner.__file__).read_bytes().replace(b'\r\n', b'\n'))
            == plan.SCRIPTS['ordered_learner.py'], 'Unexpected study or ordered PPO verifier')
    return replace(base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40,
                   seeds=plan.SEEDS, arms={k: {} for k in base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


def report(attempt, controller=None, *, detail=None):
    import window_plan as plan
    from ordered_curve_results import coverage
    spec = protocol()
    jobs, pins = heads.plan(attempt.parent, study=spec)
    receipts = heads.receipts(controller or attempt/'campaign.log', attempt, study=spec)
    result = base.summarize([base.device(attempt, job, receipts[job['name']], i, pins, plan, spec,
                                         scripts=plan.SCRIPTS, coverage=coverage, window_check=terminal, detail=detail)
                             for i, job in enumerate(jobs)])
    result['note'] += (' Per device, five physical checkpoints verified, including the common transfer. '
                       'The other 76 digests are marker commitments only.')
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--controller', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.attempt, args.controller), allow_nan=False))
