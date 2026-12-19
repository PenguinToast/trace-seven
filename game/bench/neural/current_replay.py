"""Verify two training profiles on the same archived choices.

Use --structured-runs or --linked-choices on a forced-pass round to compare
9 against 10 or 11 instead of 8 against 9. The original archive must
first replay without recovery. Fresh TypeScript audits check each alternate
projection. Timings exclude inference, learning and recovery.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from native import Manual
from native_audit import audit_games
from native_replay import drive, replay


def sealed(sim, choices, original, ends):
    """Changing the bytes shown to the policy must preserve the entire game."""
    if (len(original) != len(choices) or len(ends) != len(original)
            or sim.trace != choices or len(sim.digests) != len(original)):
        raise ValueError('Truncated or changed transcript')
    results = []
    for i, row in enumerate(original):
        expected = dict(i=i, steps=row['steps'], winner=row['winner'])
        if sim.spec['forced_passes']:
            expected['forced_passes'] = row['passes']
        if (row['deal'] != i or ends.get(i) != expected
                or row['steps'] != len(choices[i]) + expected.get('forced_passes', 0)):
            raise ValueError(f'Terminal, move or pass count changed on deal {i}')
        results.append(expected)
    return results


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def compare(path, exe, runtime, workers, repeat, *, structured_runs=False, linked_choices=False):
    files = [path, path.with_suffix('.choices.json'), path.with_suffix('.audit.json'), exe]
    inputs = list(map(digest, files))
    spec = json.loads(path.read_bytes())
    if (not spec.get('run_history') or spec.get('corp_text') or 'ordinals' in spec
            or repeat < 1 or workers < 1):
        raise ValueError('Expected a complete manual workload with Runner history and no Corp text')
    if structured_runs and linked_choices:
        raise ValueError('Choose one treatment to compare against current links')
    if (structured_runs or linked_choices) and spec.get('forced_passes') is not True:
        raise ValueError('Current-link comparisons require a forced-pass workload')
    versions = (9, 11) if linked_choices else (9, 10) if structured_runs else (8, 9)
    source = replay(path, exe)
    if source['games'] != source['complete']:
        raise ValueError(f'Incomplete source replay {source}')
    choices = json.loads(files[1].read_bytes())
    original = json.loads(files[2].read_bytes())['checked']
    logs, evidence, audit = [], {}, {}
    # Check both referee results before any timed repetitions. The first
    # traversal warms both paths. Alternate the order on subsequent pairs.
    with TemporaryDirectory() as tmp:
        for r in range(repeat + 1):
            for version in (versions[::-1] if r % 2 else versions):
                wire = Path(tmp) / f'v{version}.json'
                if not r:
                    config = dict(spec, access_links=True, current_links=version >= 9)
                    config.pop('structured_runs', None)
                    config.pop('linked_choices', None)
                    if version == 10:
                        config['structured_runs'] = True
                    elif version == 11:
                        config['linked_choices'] = True
                    wire.write_text(json.dumps(config), encoding='utf8')
                sim = Manual(wire, exe, shadow=True)
                ends, elapsed = drive(sim, choices)
                results = sealed(sim, choices, original, ends)
                if not r:
                    start = perf_counter()
                    rows = audit_games(wire, runtime, workers, results, choices, sim.digests)
                    audit[version] = perf_counter() - start
                    evidence[version] = [row['digest'] for row in rows]
                elif sim.digests != evidence[version]:
                    raise ValueError(f'Unstable projection on repeat {r} version {version}')
                else:
                    logs.append(dict(repeat=r, version=version, seconds=elapsed))
    if inputs != list(map(digest, files)):
        raise ValueError('Replay inputs changed during the test')
    differences = sum(a != b for a, b in zip(*(evidence[v] for v in versions), strict=True))
    return dict(seed=spec['seed'], inputs=inputs, source=source, warm=logs, audit_s=audit,
                changed_games=differences, digests={k: hashlib.sha256(''.join(v).encode()).hexdigest()
                                                   for k, v in evidence.items()})


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('rounds', type=Path, nargs='+')
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--runtime', default='bun')
    p.add_argument('--workers', type=positive, default=6)
    p.add_argument('--repeat', type=positive, default=2)
    variant = p.add_mutually_exclusive_group()
    variant.add_argument('--structured-runs', action='store_true', help='Compare 9-pass and 10-pass')
    variant.add_argument('--linked-choices', action='store_true', help='Compare 9-pass and 11-pass')
    args = p.parse_args()
    for path in args.rounds:
        print(json.dumps(compare(path, args.exe, args.runtime, args.workers, args.repeat,
                                 structured_runs=args.structured_runs, linked_choices=args.linked_choices)), flush=True)
