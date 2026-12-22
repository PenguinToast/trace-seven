"""E1325/E1328/E1334. Verify income windows in the isolated cargo --features catalog-probe build.

Run income_replay.py EXE [--conditional | --draw] from operator game/ on CPU. Keep fixtures and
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


CONDITIONAL = 'c56a3bff3cae174290d9dd469ea0311b4318cc539b28799e569a4cd299779136'
ORDER_FIXTURE = '40fd50c598783264aa9530043a80b23deae4a039b11613c4af8d4aaead6c6bf8'
ORDER_DECKS = 'e8d59458ec676c1abb5348de2b8f4342ec6435f00a5cd72a63b7508e2e04be5c'


DRAW = 'ed2fae0a62e4b672ac0ceb06f407b5e385de349e49ac7984d107ddec1cd1134a'
DRAW_FIXTURE = 'b6e17706e5b17b4f9c8bd1338eaf83cb61c55b18b55bcd36c54b8bea29716755'
DRAW_DECKS = 'a26e8af93d443cc00549d36f7cc6850b1debc9536e24f22d4ca1f0388a07a555'


def result(rows):
    return dict(games=len(rows), steps=sum(r['steps'] for r in rows),
                passes=sum(r['passes'] for r in rows),
                digest=sha256(json.dumps(rows, sort_keys=True).encode()).hexdigest())


def scripted(exe, path, data, files, count):
    # Matched openings deliberately repeat seeds. The native actor
    # requires unique ordered seeds, so replay one deal per invocation.
    spec = data['workload']
    require(spec['games'] == len(data['checked']) == count and count % 2 == 0, 'Missing trigger order')
    for i, row in enumerate(data['checked']):
        require(row['deal'] == i and data['seeds'][i] == data['seeds'][i ^ 1]
                and spec['pairs'][i] == spec['pairs'][i ^ 1], 'Different paired opening')
        part = dict(workload=dict(spec, games=1, pairs=[spec['pairs'][i]]),
                    seeds=[data['seeds'][i]], choices=[data['choices'][i]], checked=[dict(row, deal=0)])
        (path/'seeds.json').write_text(json.dumps(part['seeds']))
        replay.replay(exe, path, part, 1, 1, files)
    return result(data['checked'])


def ordinary(exe, path, spec, files, base, game, oracle, seed):
    import catalog_rollout as rollout
    import torch
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(1)
    _, _, net, _ = rollout.transfer.load([*base, HERE/'offline/expanded_catalog.ts', game])
    count = spec['games']
    spec = dict(spec, parallel=count)
    seeds = [f'{seed}/{i}' for i in range(count)]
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
    replay.replay(exe, path, data, 4, count, files)
    return dict(result(rows), parent=rollout.transfer.PARENT)


def run(exe, conditional=False, *, draw=False):
    require(not (conditional and draw), 'Choose one fixture')
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    base = [bun, '--no-install', '--no-env-file']
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        game = path/NEW
        require(stage(game, NEW) == EXPECTED[NEW], 'Different game archive')

        files = replay.tables(bun, game, path, False, True)
        families = [('income_scope', INCOME)]
        if conditional or draw:
            families.append(('income_order', CONDITIONAL))
        if draw:
            families.append(('income_draw', DRAW))
            expected, count, seed = (DRAW_FIXTURE, DRAW_DECKS), 10, 'e1334'
            message = b'Unverified income draw registry'
        elif conditional:
            expected, count, seed = (ORDER_FIXTURE, ORDER_DECKS), 8, 'e1328'
            message = b'Unverified conditional income registry'
        else:
            expected, count, seed = (FIXTURE, DECKS), 14, 'e1325'
            message = b'Unverified income registry'
        for script, pin in families:
            raw = subprocess.check_output([*base, HERE/'offline'/f'{script}.ts', game, '--catalog'],
                                          timeout=180).strip()
            require(sha256(raw).hexdigest() == pin, 'Changed income manifest')
            files.append(path/f'{script}.json')
            files[-1].write_bytes(raw)

        def oracle(*options):
            return subprocess.check_output([*base, HERE/'offline'/f'{families[-1][0]}.ts', game, *options],
                                           timeout=180).strip()

        fixture, decks = oracle('--tapes'), oracle('--decks')
        require((sha256(fixture).hexdigest(), sha256(decks).hexdigest()) == expected
                and json.loads(fixture)['workload'] == json.loads(decks), 'Different family or fixtures')
        orders = scripted(exe, path, json.loads(fixture), files, count)
        playing = ordinary(exe, path, json.loads(decks), files, base, game, oracle, seed)
        bad = raw.replace(b'"payout":1' if draw else b'"payout":3', b'"payout":2', 1)
        require(bad != raw, 'Missing payout')
        files[-1].write_bytes(bad)
        refusal = subprocess.run([exe, 'catalog-replay', path/'workload.json', path/'seeds.json', *files],
                                 input=b'', capture_output=True, timeout=10)
        require(refusal.returncode and not refusal.stdout and message in refusal.stderr,
                'Changed payment accepted')
        return dict(revision=NEW, orders=orders, ordinary=playing)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    family = cli.add_mutually_exclusive_group()
    family.add_argument('--conditional', action='store_true')
    family.add_argument('--draw', action='store_true')
    args = cli.parse_args()
    print(json.dumps(run(args.exe.resolve(strict=True), args.conditional, draw=args.draw), sort_keys=True))
