"""Accept compact trajectories only after a complete independent TS replay."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess

from collect import sim_command


def replace_games(results, original, sim, recovered, fresh, retry):
    """Merge complete seat pairs in arena.play's sorted game and seat order."""
    games = len(results)
    missing = [i for i, result in enumerate(results) if result['winner'] is None]
    if (not missing or retry.retry != missing or len(recovered) != len(missing)
            or len(original) != 2*(games-len(missing)) or len(fresh) != 2*len(missing)
            or len(retry.trace) != len(missing) or len(retry.digests) != len(missing)):
        raise ValueError('Expected exactly two fresh seats for each retired deal')
    merged = []
    kept = 0
    replacements = {i: j for j, i in enumerate(missing)}
    for i in range(games):
        if i not in replacements:
            merged.extend(original[kept:kept+2])
            kept += 2
            continue
        j = replacements[i]
        if recovered[j]['i'] != j or recovered[j]['winner'] not in ('corp', 'runner'):
            raise ValueError('Incomplete or misrouted recovery')
        results[i] = dict(recovered[j], i=i)
        sim.trace[i], sim.digests[i] = retry.trace[j], retry.digests[j]
        merged.extend(fresh[2*j:2*j+2])
    return merged


def audit_games(file, runtime, workers, results, choices, digests):
    """Verify raw rows before labels, acting seats, chosen indices and outcomes.

    Workers receive the original registration pairs and global deal IDs, never
    the native winners or hashes. Any failure invalidates the entire update.
    """
    n = json.loads(file.read_bytes())['games']
    if (not 0 < n == len(results) == len(choices) == len(digests) or workers < 1
            or any(r['i'] != i or r['winner'] not in ('corp', 'runner') or not choices[i]
                   for i, r in enumerate(results))):
        raise ValueError('Incomplete audit input')
    width = min(n, workers)
    if width > 64:
        raise ValueError('Too many replay processes')
    script = Path(__file__).resolve().parents[1] / 'rust' / 'audit.ts'
    command = [*sim_command(runtime)[:-1], script, file]

    def check(start):
        deals = range(start, n, width)
        requests = ''.join(json.dumps(dict(deal=i, choices=choices[i], complete=True))+'\n' for i in deals)
        out = subprocess.run(command, input=requests.encode(), stdout=subprocess.PIPE, check=True)
        rows = [json.loads(line) for line in out.stdout.splitlines()]
        if len(rows) != len(deals):
            raise ValueError('Missing or extra replay evidence')
        for i, row in zip(deals, rows, strict=True):
            r = results[i]
            expected = dict(deal=i, winner=r['winner'], steps=r['steps'],
                            passes=r.get('forced_passes', 0), digest=digests[i])
            if row != expected:
                fields = sorted(k for k in row.keys() | expected.keys() if row.get(k) != expected.get(k))
                raise ValueError(f'TS disagreement on deal {i} in {fields}')
        return rows

    with ThreadPoolExecutor(max_workers=width) as pool:
        return sorted((r for chunk in pool.map(check, range(width)) for r in chunk), key=lambda r: r['deal'])
