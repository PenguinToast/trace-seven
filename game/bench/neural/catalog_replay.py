"""E1181. Exercise full TS transcripts on the separate Rust catalog-probe build.

Run from the operator game directory with the CPU training Python.
Use --bun BUN to select the pinned local runtime.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from native import Driver, manual_features, SEATS

CATALOG = '658e371083cf920e450703380e7aca203052a97e2c49fd9e2b1dd6aea0979830'


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def source(bun, game, mode):
    return subprocess.check_output([bun, '--no-env-file', '--no-install', HERE/'offline/catalog_subset.ts',
                                    Path(game).resolve(strict=True), mode], timeout=180).strip()


def replay(exe, path, data, parallel, count):
    spec = dict(data['workload'], parallel=parallel)
    choices, expected = data['choices'], data['checked']
    require(spec['games'] == len(spec['pairs']) == len(expected) == len(choices) == len(data['seeds']) == count
            and spec['forced_passes'] is True and spec['current_links'] is True,
            'Incomplete compact-9 oracle')
    jobs = [dict(index=i, corp='net', runner='net') for i in range(len(choices))]
    workload = path/'workload.json'
    workload.write_text(json.dumps(spec, allow_nan=False))
    args = [exe, 'catalog-replay', workload, path/'seeds.json', path/'cards.json']
    env = dict(os.environ, TRACE7_POLICY_THREADS=str(parallel))
    result = {}
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env) as proc:
        try:
            driver = Driver(proc, jobs, parallel, True, shadow=True, **manual_features(spec))
            while driver.remaining[0]:
                frame = driver.receive(0)
                for item in frame['results']:
                    i = item['i']
                    actual = dict(deal=i, winner=item['winner'], steps=item['steps'],
                                  passes=item['forced_passes'], digest=driver.hashes[i].hexdigest())
                    require(i not in result and item['winner'] in SEATS and actual == expected[i]
                            and driver.trace[i] == choices[i],
                            f"Different transcript {data['seeds'][i]} {actual} vs {expected[i]}")
                    result[i] = actual
                if frame['batch']:
                    driver.send(0, [choices[r['i']][len(driver.trace[r['i']])] for r in frame['batch']])
            proc.stdin.close()
            require(proc.wait(timeout=10) == 0 and not proc.stdout.read(), 'Incomplete native shutdown')
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
    return [result[i] for i in range(len(choices))]


def run(exe, game, bun, scenario=False):
    catalog = source(bun, game, '--catalog')
    require(sha256(catalog).hexdigest() == CATALOG, 'Changed interface table')
    raw = source(bun, game, '--scenarios' if scenario else '--tapes')
    count = 10 if scenario else 12
    data = json.loads(raw)
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        (path/'cards.json').write_bytes(catalog)
        (path/'seeds.json').write_text(json.dumps(data['seeds']))
        rows = replay(exe, path, data, 1, count)
        require(replay(exe, path, data, 4, count) == rows, 'Changed parallel results')
        bad = catalog.replace(b'"fee":2', b'"fee":1', 1)
        require(bad != catalog, 'Expected a two-credit interface')
        (path/'cards.json').write_bytes(bad)
        rejection = subprocess.run([exe, 'catalog-replay', path/'workload.json', path/'seeds.json',
                                    path/'cards.json'], input=b'', capture_output=True, timeout=10)
        require(rejection.returncode and not rejection.stdout and b'Unverified breaker registry' in rejection.stderr,
                'Changed fee was accepted')
    return dict(synthetic=scenario, games=len(rows), steps=sum(r['steps'] for r in rows), passes=sum(r['passes'] for r in rows),
                actor_rows=sum(map(len, data['choices'])), catalog=CATALOG, oracle=sha256(raw).hexdigest(),
                transcripts=sha256(json.dumps(rows, sort_keys=True).encode()).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    parser.add_argument('game', type=Path)
    parser.add_argument('--bun', default='bun')
    parser.add_argument('--scenarios', action='store_true', help='Synthetic Reboot mechanics only')
    args = parser.parse_args()
    print(json.dumps(run(args.exe.resolve(strict=True), args.game, args.bun, args.scenarios), sort_keys=True))
