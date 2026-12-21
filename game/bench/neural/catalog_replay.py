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


VANILLA = '6544f977147d398466f80b6939486c44ed75caab9f027876742f9132a3a59974'


REBOOT = '4542d6da66c2e7cd5a0cc41a8e147bb732fa1a855c4276a254a750d2151ff54a'


def script(vanilla, reboot=False):
    require(not (vanilla and reboot), 'Choose a single fixture')
    if reboot:
        return HERE/'offline/catalog_reboot.ts'
    return HERE/'offline'/('catalog_vanilla.ts' if vanilla else 'catalog_subset.ts')


def source(bun, game, mode, vanilla=False, reboot=False):
    return subprocess.check_output([bun, '--no-env-file', '--no-install', script(vanilla, reboot),
                                    Path(game).resolve(strict=True), mode], timeout=180).strip()


def tables(bun, game, path, vanilla, reboot=False):
    files = []
    definitions = [(False, False, CATALOG, 'cards.json')]
    if vanilla or reboot:
        definitions.append((True, False, VANILLA, 'vanilla.json'))
    if reboot:
        definitions.append((False, True, REBOOT, 'reboot.json'))
    for blank, legal, pin, filename in definitions:
        raw = source(bun, game, '--catalog', blank, legal)
        require(sha256(raw).hexdigest() == pin, 'Changed supplemental registry')
        (path/filename).write_bytes(raw)
        files.append(path/filename)
    return files


def replay(exe, path, data, parallel, count, files):
    spec = dict(data['workload'], parallel=parallel)
    choices, expected = data['choices'], data['checked']
    require(spec['games'] == len(spec['pairs']) == len(expected) == len(choices) == len(data['seeds']) == count
            and spec['forced_passes'] is True and spec['current_links'] is True,
            'Incomplete compact-9 oracle')
    jobs = [dict(index=i, corp='net', runner='net') for i in range(len(choices))]
    workload = path/'workload.json'
    workload.write_text(json.dumps(spec, allow_nan=False))
    args = [exe, 'catalog-replay', workload, path/'seeds.json', *files]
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


def run(exe, game, bun, scenario=False, *, vanilla=False, reboot=False):
    require(not (scenario and reboot), 'Reboot registrations are legal, no synthetic substitutions')
    raw = source(bun, game, '--scenarios' if scenario else '--tapes', vanilla, reboot)
    count = 16 if reboot else (5 if scenario else 15) if vanilla else (10 if scenario else 12)
    data = json.loads(raw)
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        files = tables(bun, game, path, vanilla, reboot)
        (path/'seeds.json').write_text(json.dumps(data['seeds']))
        rows = replay(exe, path, data, 1, count, files)
        require(replay(exe, path, data, 4, count, files) == rows, 'Changed parallel results')
        catalog = files[-1].read_bytes()
        before, after, message = ((b'"end_run"', b'"lose_click"', b'Unverified subroutine registry')
                                  if vanilla else (b'"fee":2', b'"fee":1', b'Unverified breaker registry'))
        if reboot:
            before, after, message = b'"draw_3"', b'"draw_5"', b'Unverified Reboot registry'
        bad = catalog.replace(before, after, 1)
        require(bad != catalog, 'Missing test ability')
        files[-1].write_bytes(bad)
        rejection = subprocess.run([exe, 'catalog-replay', path/'workload.json', path/'seeds.json',
                                    *files], input=b'', capture_output=True, timeout=10)
        require(rejection.returncode and not rejection.stdout and message in rejection.stderr,
                'Modified registry failed rejection check')
    return dict(synthetic=scenario, games=len(rows), steps=sum(r['steps'] for r in rows), passes=sum(r['passes'] for r in rows),
                actor_rows=sum(map(len, data['choices'])), catalog=sha256(catalog).hexdigest(), oracle=sha256(raw).hexdigest(),
                transcripts=sha256(json.dumps(rows, sort_keys=True).encode()).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    parser.add_argument('game', type=Path)
    parser.add_argument('--bun', default='bun')
    parser.add_argument('--scenarios', action='store_true', help='Synthetic Reboot mechanics only')
    parser.add_argument('--vanilla', action='store_true', help='Probe the E1185 subroutines and blank definitions')
    parser.add_argument('--reboot', action='store_true', help='Probe the legal E1190 Reboot pair')
    args = parser.parse_args()
    print(json.dumps(run(args.exe.resolve(strict=True), args.game, args.bun, args.scenarios, vanilla=args.vanilla, reboot=args.reboot),
                     sort_keys=True))
