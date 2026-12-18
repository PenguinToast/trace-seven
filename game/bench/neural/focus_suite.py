"""Stream one audited round into the independent offline prompt verifier.

No tensors, referee dumps or predicted edits are saved. Each successful
chunk must account for all archived steps and all sparse corrections.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive, sim_command

TRACE = Path(__file__).resolve().parents[1] / 'rust' / 'focus_trace.ts'
SEATS = ('corp', 'runner')
DESTINATION = re.compile(
    r'(both|ts_only|rust_only|neither)/(none/0|(?:server|soleRun)/14|'
    r'(?:target|subject|quotedIce|subIndex|dynamicIce)/(?:[3-9]|1[0-3]|1[5-8]))')


def predictions(args, start=0, games=None):
    games = games or args.games
    command = [*sim_command(args.runtime)[:-1], TRACE, args.trace, '--oracle', '--links',
               '--round', str(args.iteration), '--start', str(start), '--games', str(games)]
    if getattr(args, 'destinations', False):
        command.append('--destinations')
    with subprocess.Popen(command, stdout=subprocess.PIPE) as oracle:
        try:
            checked = subprocess.run([args.exe, 'focus', '-'], stdin=oracle.stdout, stdout=subprocess.PIPE)
            # Release the last reader even if the verifier exited before EOF.
            # Otherwise a writer with a full pipe could block oracle.wait().
            oracle.stdout.close()
            if not checked.stdout:
                raise ValueError(f'Verifier exited at batch {start} with status {checked.returncode}')
            result = json.loads(checked.stdout)
            if not checked.returncode and oracle.wait():
                raise ValueError(f'Incomplete action projection at batch {start}')
        finally:
            if oracle.poll() is None:
                oracle.kill()
    if checked.returncode or result['passed'] is not True or result['games'] != games:
        replay = result.get('replay', {})
        problem = result.get('firstWrong') or replay.get('ruleFailures') or replay.get('tensorFailures')
        raise ValueError(f'Incomplete trajectory at batch {start}: {str(problem)[:300]}')
    return result


def destination_counts(seat, stats):
    """Each differing target belongs to one bucket, even if its source also differs."""
    counts = stats.get('destinations')
    if not isinstance(counts, dict):
        raise ValueError('Missing destination coverage')
    groups = Counter()
    for key, count in counts.items():
        match = DESTINATION.fullmatch(key) if isinstance(key, str) else None
        if (not match or type(count) is not int or count <= 0
                or match[1] in ('both', 'ts_only') and (seat != 'runner' or match[2] != 'soleRun/14')):
            raise ValueError('Invalid destination bucket')
        groups[match[1]] += count
    # A correct Rust edit can still leave another field unresolved. Count
    # patched targets here rather than completely repaired option tuples.
    before, after = stats['before']['target'], stats['after']['target']
    if (any(type(n) is not int for n in (before, after, stats['patched']))
            or sum(groups.values()) != before or before > stats['options']
            or groups['both'] + groups['rust_only'] != stats['patched']
            or groups['ts_only'] + groups['neither'] != after):
        raise ValueError('Inconsistent destination coverage')
    return {f'{seat}_destinations_{key}': count for key, count in counts.items()}


def summarize(result, checked, start, *, destinations=False):
    n = result['games']
    chunk = checked[start:start+n]
    if (not n or len(chunk) != n or result['passed'] is not True
            or result['steps'] != sum(row['steps'] for row in chunk)
            or result['steps'] != sum(result[s]['steps'] for s in SEATS)):
        raise ValueError('Missing archived steps')
    totals = Counter(games=n, steps=result['steps'])
    for seat in SEATS:
        side = result[seat]
        totals[seat + '_steps'] = side['steps']
        totals[seat + '_options'] = side['links']['options']
        for field in ('links', 'targets'):
            stats = side[field]
            if (stats['wrong_patch'] or stats['regressed'] or stats['patched'] != len(stats['edits'])
                    or stats['before']['options'] - stats['after']['options'] != stats['repaired']
                    or stats['options'] != side['links']['options']):
                raise ValueError('Inconsistent edit counts')
            seen = set()
            for deal, step, count, option, old, new in stats['edits']:
                key = deal, step, option
                if (not start <= deal < start + n or not 0 <= step < checked[deal]['steps']
                        or not 0 <= option < count or key in seen or old == new):
                    raise ValueError('Misaligned, duplicate or empty edit')
                seen.add(key)
            for key in ('patched', 'repaired', 'wrong_patch', 'regressed'):
                totals[f'{seat}_{field}_{key}'] = stats[key]
            for when in ('before', 'after'):
                for key in ('options', 'menus', 'source', 'target', 'coordinates'):
                    totals[f'{seat}_{field}_{when}_{key}'] = stats[when][key]
        if destinations:
            totals.update(destination_counts(seat, side['targets']))
    return totals


def run(args):
    prefix = f'{args.iteration:04d}'
    paths = [args.trace / (prefix + suffix) for suffix in ('.json', '.choices.json', '.audit.json')]
    destinations = getattr(args, 'destinations', False)
    extras = ('link_probe', 'tensor') if destinations else ()

    def hashes():
        files = [*paths, args.exe, TRACE, *(TRACE.with_name(k + '.ts') for k in extras)]
        return [hashlib.sha256(p.read_bytes()).hexdigest() for p in files]

    before = hashes()
    work, choices, audit = [json.loads(p.read_bytes()) for p in paths]
    checked = audit['checked']
    if (not work['forced_passes'] or not work['games'] or len(choices) != work['games']
            or len(checked) != work['games'] or any(r['deal'] != i or r['steps'] - r['passes'] != len(choices[i])
                                                    for i, r in enumerate(checked))):
        raise ValueError('Incomplete audit, passes or choices')

    def batch(start):
        count = min(args.chunk, len(checked) - start)
        return summarize(predictions(args, start, count), checked, start, destinations=destinations)

    total = Counter()
    with ThreadPoolExecutor(args.workers) as pool:
        for part in pool.map(batch, range(0, len(checked), args.chunk)):
            total.update(part)
    if total['games'] != len(checked) or hashes() != before:
        raise ValueError('Missing games or changed verification inputs')
    extra_hashes = dict(zip(extras, before[5:], strict=True))
    return dict(seed=work['seed'], inputs=before[:3], simulator=before[3], trace=before[4], **extra_hashes, **total)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trace', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--round', dest='iteration', type=int, required=True)
    p.add_argument('--workers', type=positive, default=2)
    p.add_argument('--chunk', type=positive, default=12)
    p.add_argument('--runtime', default='bun')
    p.add_argument('--destinations', action='store_true',
                   help='audit TS and native restoration of every different target')
    print(json.dumps(run(p.parse_args()), sort_keys=True))
