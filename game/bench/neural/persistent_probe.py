"""E884. Exercise the actual warm CLI on two accepted replacement games.

From game/ run python -IB bench/neural/persistent_probe.py after staging.
--scratch runs on a fresh temporary candidate. All checks are CPU only.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import persistent_inputs as stage
from persistent_inputs import require


BUN = stage.GAME / ('.neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe'
                    if os.name == 'nt' else '.neural/cloud-a/bun')
PINS = {'a': 'c8aaefa2fa356841ec35c450a19fb9057b78f76f2ff54334a7c34f7762220b02',
        'b': '44f621c29966b499570ae5f893f07289bd82ca0ef5f80bc08820437d674d7358'}


def tape(name):
    path = stage.INPUT.parent/(name+'.json')
    raw = path.with_suffix('.ready.json').read_bytes()
    require(sha256(raw).hexdigest() == PINS[name], 'Changed accepted marker')
    files = json.loads(raw)['files']

    def verified(suffix):
        data = path.with_suffix(suffix).read_bytes()
        require(sha256(data).hexdigest() == files[suffix], 'Changed accepted input')
        return json.loads(data)

    verified('.json')
    report = verified('.audit.json')
    deal, = report['replayed']
    choices = verified('.choices.json')[deal]
    reference = report['checked'][deal]
    require(reference['deal'] == deal and reference['steps'] == len(choices)+reference['passes'],
            'Changed repair coverage')
    return path, files['.json'], dict(deal=deal, choices=choices, complete=True), reference


def exercise(folder, runtime):
    manifest = stage.prepare(folder, check=True)
    command = [runtime, '--no-env-file', '--no-install', folder/'source'/stage.SCRIPT, '--persistent']
    require(subprocess.check_output([runtime, '--version']).strip() == b'1.4.4', 'Need the E880 Bun build')

    def run(requests, *, report=True, error=None):
        args = command + (['--report-mismatch'] if report else [])
        wire = b''.join(stage.encoded(r)+b'\n' for r in requests)
        cli = subprocess.run(args, input=wire, capture_output=True, timeout=60)
        if error is not None:
            require(cli.returncode != 0 and error.encode() in cli.stderr, 'Did not reject '+error)
            return
        require(cli.returncode == 0, 'Persistent child failed: '+cli.stderr.decode(errors='replace')[-700:])
        return [json.loads(line) for line in cli.stdout.splitlines()]

    tapes = {key: tape(key) for key in PINS}
    cases = [('a', 'ordinary'), ('a', 'direct'), ('b', 'direct'), ('b', 'ordinary')]
    # After each genuine verdict also request a legal-shaped transcript
    # with an impossible first choice. It must be reported at step zero,
    # without contributing a packed row. Toggle only at the next opening.
    inputs = []
    for i, (key, arm) in enumerate(cases, 1):
        path, _, request, _ = tapes[key]
        inputs.extend([dict(open=i, workload=str(path), arm=arm), request,
                       dict(deal=0, choices=[999999], complete=True), dict(seal=i)])
    # An idle worker is valid and must have no stale per-round evidence.
    inputs.extend([dict(open=5, workload=str(tapes['a'][0]), arm='direct'), dict(seal=5)])
    outputs = run(inputs)
    require(len(outputs) == len(inputs), 'Missing or extra replies')
    evidence = {}
    for i, (key, arm) in enumerate(cases, 1):
        _, schedule, request, reference = tapes[key]
        opened, actual, mismatch, sealed = outputs[4*(i-1):4*i]
        require(opened == dict(opened=i, schedule=schedule, arm=arm)
                and actual == reference and mismatch == dict(deal=0, mismatch=0),
                'Changed opening, accepted verdict or disagreement')
        require(set(sealed) == {'sealed', 'checked', 'arm', 'eligible', 'direct', 'focus', 'access',
                                'labels', 'rendered', 'cpuUs'} and sealed['sealed'] == i
                and sealed['checked'] == 2 and sealed['arm'] == arm
                and all(type(v) is int and v >= 0 for k, v in sealed.items() if k != 'arm'),
                'Unexpected proof shape')
        counts = {k: sealed[k] for k in ('eligible', 'focus', 'access', 'labels')}
        require(counts == evidence.setdefault(key, counts)
                and sum(counts[k] for k in ('eligible', 'focus', 'access')) == len(request['choices'])
                and counts['eligible'] and counts['labels'] and sealed['cpuUs'] > 0
                and sealed['direct'] == (counts['eligible'] if arm == 'direct' else 0)
                and sealed['rendered'] == (counts['labels'] if arm == 'ordinary' else 0),
                'Mismatched coverage across generation switches')
    require(outputs[-2] == dict(opened=5, schedule=tapes['a'][1], arm='direct')
            and outputs[-1]['sealed'] == 5 and outputs[-1]['arm'] == 'direct'
            and all(outputs[-1][k] == 0 for k in ('checked', 'eligible', 'focus', 'access', 'direct', 'rendered')),
            'Idle process retained a prior generation')
    require(sum(s['focus']+s['access'] for s in evidence.values()) > 0, 'No fallback exercised')

    opened, valid, wrong, close = inputs[:4]
    run([opened, wrong], report=False, error='Invalid audit choice')
    run([opened, dict(wrong, choices=[999999, -1])], error='Invalid complete audit request')
    run([opened, wrong, wrong], error='Invalid complete audit request')
    run([opened, dict(valid, arm='direct')], error='Invalid complete audit request')
    run([opened, dict(close, seal=2)], error='Invalid audit closing')
    run([dict(opened, arm='unsupported')], error='Invalid audit opening')
    run([opened], error='Unsealed audit')
    return dict(source=manifest['source'], generations=5, errors=7, evidence=evidence)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--scratch', action='store_true')
    cli.add_argument('--runtime', type=Path, default=BUN)
    args = cli.parse_args()
    require(Path.cwd() == stage.GAME, 'Run from game/')
    if args.scratch:
        with TemporaryDirectory(dir=stage.ROOT.parent) as tmp:
            root = Path(tmp).resolve(strict=True)/stage.ROOT.name
            stage.prepare(root)
            print(json.dumps(exercise(root, args.runtime)))
    else:
        print(json.dumps(exercise(stage.ROOT, args.runtime)))
