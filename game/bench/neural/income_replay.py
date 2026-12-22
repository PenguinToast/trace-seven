"""E1325. Verify income windows in the isolated cargo --features catalog-probe build.

Run income_replay.py EXE from operator game/ on CPU. Keep fixtures and
ordinary neural self-play separate. No generated tapes persist.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

import catalog_replay as replay
from checkpoint_window import require
from income_scope import EXPECTED, HERE, NEW, stage

INCOME = '94686c7036afb6e5ba7cb27a3b672c7aa84d4a36792c69d014b417b9edc730cd'
FIXTURE = 'c1de8c3cadf2ec611fbd0b6270da5992ed392e09800913754762ab7a6649d1c2'
DECKS = '4634bc57031268f0b17fc70a6b9fe0ba8dac2080e23470857ecfb487b95fc58f'


def result(rows):
    return dict(games=len(rows), steps=sum(r['steps'] for r in rows),
                passes=sum(r['passes'] for r in rows),
                digest=sha256(json.dumps(rows, sort_keys=True).encode()).hexdigest())


def scripted(exe, path, data, files):
    # Matched openings deliberately repeat seeds. The native actor
    # requires unique ordered seeds, so replay one deal per invocation.
    spec = data['workload']
    require(spec['games'] == len(data['checked']) == 14, 'Missing trigger order')
    for i, row in enumerate(data['checked']):
        require(row['deal'] == i and data['seeds'][i] == data['seeds'][i ^ 1]
                and spec['pairs'][i] == spec['pairs'][i ^ 1], 'Different paired opening')
        part = dict(workload=dict(spec, games=1, pairs=[spec['pairs'][i]]),
                    seeds=[data['seeds'][i]], choices=[data['choices'][i]], checked=[dict(row, deal=0)])
        (path/'seeds.json').write_text(json.dumps(part['seeds']))
        replay.replay(exe, path, part, 1, 1, files)
    return result(data['checked'])


def ordinary(exe, path, spec, files, base, game, oracle):
    import catalog_rollout as rollout
    import torch
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    _, _, net, _ = rollout.transfer.load([*base, HERE/'offline/expanded_catalog.ts', game])
    spec = dict(spec, parallel=14)
    seeds = [f'e1325/{i}' for i in range(14)]
    (path/'seeds.json').write_text(json.dumps(seeds))
    (path/'workload.json').write_text(json.dumps(spec))
    cmd = [exe, 'catalog-replay', path/'workload.json', path/'seeds.json', *files]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          env=dict(os.environ, TRACE7_POLICY_THREADS='2')) as proc:
        try:
            rows, choices, _ = rollout.sample(proc, spec, seeds, net)
            proc.stdin.close()
            require(proc.wait(timeout=10) == 0 and not proc.stdout.read(), 'Incomplete Rust shutdown')
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
    tape = path/'tape.json'
    tape.write_text(json.dumps(dict(seeds=seeds, choices=choices)))
    require(json.loads(oracle('--audit', tape)) == {'checked': rows}, 'Independent TS replay mismatch')
    data = dict(workload=spec, checked=rows, seeds=seeds, choices=choices)
    replay.replay(exe, path, data, 4, 14, files)
    return dict(result(rows), parent=rollout.transfer.PARENT)


def run(exe):
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    base = [bun, '--no-install', '--no-env-file']
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        game = path/NEW
        require(stage(game, NEW) == EXPECTED[NEW], 'Different game archive')

        def oracle(*options):
            return subprocess.check_output([*base, HERE/'offline/income_scope.ts', game, *options],
                                           timeout=180).strip()

        files = replay.tables(bun, game, path, False, True)
        raw, fixture, decks = (oracle(opt) for opt in ('--catalog', '--tapes', '--decks'))
        require([sha256(b).hexdigest() for b in (raw, fixture, decks)] == [INCOME, FIXTURE, DECKS]
                and json.loads(fixture)['workload'] == json.loads(decks), 'Different family or fixtures')
        files.append(path/'income.json')
        files[-1].write_bytes(raw)
        orders = scripted(exe, path, json.loads(fixture), files)
        playing = ordinary(exe, path, json.loads(decks), files, base, game, oracle)
        bad = raw.replace(b'"payout":3', b'"payout":1', 1)
        require(bad != raw, 'Missing payout')
        files[-1].write_bytes(bad)
        refusal = subprocess.run([exe, 'catalog-replay', path/'workload.json', path/'seeds.json', *files],
                                 input=b'', capture_output=True, timeout=10)
        require(refusal.returncode and not refusal.stdout and b'Unverified income registry' in refusal.stderr,
                'Changed payment accepted')
        return dict(revision=NEW, orders=orders, ordinary=playing)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    print(json.dumps(run(cli.parse_args().exe.resolve(strict=True)), sort_keys=True))
