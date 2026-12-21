"""E1066. Differential replay of the current 613-print menus, outside PPO.

From the research game directory run menu_probe.py --candidate MAIN/game
--exe PATH --bun BUN [--arm a --round 0]. --membership prints the Rust mask.
--tape FILE --sha256 HASH rechecks an existing catalog_preflight.ts --tapes
capture. Generation checks the exact list pairs. Reuse authenticates the whole
tape by digest and rechecks the modern membership and deal sequence.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
GAME = HERE.parents[1]
sys.path.insert(0, str(HERE))
from curve_replay import check_frames
from dual_report import require

FORMATS = ('standard', 'open', 'starter', 'boosted')
VERSION = 8
VOCAB = 'd7ec0519c4cc51215a9e5ba04fbdf186beaeba5b48c6d27e5567986e912c3ae1'
FLAGS = dict(forced_passes=True, live_ice=True, subroutines=True, captions=True,
             run_history=True, access_links=True, current_links=True)


def membership(game, main):
    primary = json.loads((game/'data/cards.json').read_bytes())
    doc = json.loads((main/'engine/cardPool2026.json').read_bytes())
    ids = sorted(c['id'] for c in primary)
    require(len(ids) == 613 and sha256(json.dumps(ids, separators=(',', ':')).encode()).hexdigest() == VOCAB,
            'Wrong training vocabulary')
    revision = (main/'engine/poolVersion.ts').read_text(encoding='utf8')
    require(re.search(rf'^export const currentCardPool = {VERSION}\s*$', revision, re.M), 'Review the new pool revision')
    flags = [0]*len(ids)
    for bit, (fmt, n) in enumerate(zip(FORMATS, (579, 611, 32, 43), strict=True)):
        names = [k for k, i in doc['ordered'].items() if fmt in doc['membership'][i]['formats']]
        require(names == sorted(names) and len(names) == n and set(names) <= set(ids),
                'Changed public membership in '+fmt)
        for name in names:
            flags[ids.index(name)] |= 1 << bit
    return ''.join(format(x, 'x') for x in flags)


def load(args):
    if args.tape:
        raw = args.tape.read_bytes()
        require(sha256(raw).hexdigest() == args.sha256, 'Wrong saved TS tape')
    else:
        require(args.bun and not args.sha256, 'Supply Bun or an authenticated tape')
        raw = subprocess.check_output([args.bun.resolve(strict=True), '--no-env-file', '--no-install',
            HERE/'offline/catalog_preflight.ts', '--candidate', args.candidate.resolve(strict=True), '--tapes',
            '--arm', args.arm, '--round', str(args.round)], cwd=GAME, timeout=600)
    rows = [json.loads(line) for line in raw.splitlines()]
    require(len(rows) == 432, 'Require the whole round')
    for i, row in enumerate(rows):
        a, b = row['pair']
        receipt = row['checked']
        require(row['seed'] == f'placement-{args.arm}-0/{args.round}/0/{i}'
                and a['side'] == 'corp' and b['side'] == 'runner'
                and a['format'] == b['format'] and a['format'] in FORMATS
                and receipt['deal'] == i and receipt['steps'] == len(row['choices'])+receipt['passes'],
                'Unexpected TS tape row')
    return sha256(raw).hexdigest(), rows


def replay(rows, exe, mode):
    env = {key: val for key, val in os.environ.items() if not key.startswith('TRACE7_')}
    spec = dict(**FLAGS, games=len(rows), parallel=min(128, len(rows)), pairs=[r['pair'] for r in rows],
                warmup=0, seed='frozen-replay', mode='policy')
    expected = [dict(r['checked'], deal=i) for i,r in enumerate(rows)]
    with TemporaryDirectory() as folder:
        workload, seeds = (Path(folder)/name for name in ('workload.json', 'seeds.json'))
        workload.write_text(json.dumps(spec), encoding='utf8')
        seeds.write_text(json.dumps([r['seed'] for r in rows]), encoding='utf8')
        with subprocess.Popen([exe, mode, workload, seeds], env=env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as child:
            try:
                stats = check_frames(child.stdout, child.stdin, [r['choices'] for r in rows],
                                     expected, spec['parallel'])
                child.stdin.close()
                require(child.wait(timeout=20) == 0 and not child.stdout.read(1), 'Failed actor')
                return stats
            except BaseException:
                if child.poll() is None:
                    child.kill()
                raise


def survey(rows, exe, mode):
    # A single first disagreement invalidates its whole stream. Subdivide
    # to isolate all disagreements without crediting any shared prefix.
    try:
        return replay(rows, exe, mode), []
    except (ValueError, BrokenPipeError) as error:
        if len(rows) == 1:
            return dict(games=0, steps=0, rows=0, passes=0), [(rows[0]['seed'], str(error))]
        mid = len(rows)//2
        left, first = survey(rows[:mid], exe, mode)
        right, second = survey(rows[mid:], exe, mode)
        return {k: v+right[k] for k,v in left.items()}, first+second


def main(args):
    mask = membership(GAME, args.candidate)
    if args.membership:
        print(mask)
        return
    require(f'b"{mask}"' in (HERE.parent/'rust/src/menu_pool.rs').read_text(encoding='utf8'),
            'Wrong Rust public menu mask')
    require(args.exe and 0 <= args.round < 40, 'Expected an actor and E1056 training round')
    exe = args.exe.resolve(strict=True)
    pin, rows = load(args)
    mode = 'replay-policy' if args.frozen else 'menu-probe'
    if args.survey:
        stats, failures = survey(rows, exe, mode)
    else:
        stats, failures = replay(rows, exe, mode), []
    print(json.dumps(dict(mode=mode, actor=sha256(exe.read_bytes()).hexdigest(), version=VERSION,
                          tape=pin, arm=args.arm, round=args.round, **stats, failures=failures)))
    if failures:
        raise SystemExit(1)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--candidate', type=Path, required=True)
    cli.add_argument('--exe', type=Path)
    cli.add_argument('--bun', type=Path)
    cli.add_argument('--arm', choices=('a', 'b'), default='a')
    cli.add_argument('--round', type=int, default=0)
    cli.add_argument('--tape', type=Path)
    cli.add_argument('--sha256')
    cli.add_argument('--survey', action='store_true')
    cli.add_argument('--membership', action='store_true')
    cli.add_argument('--frozen', action='store_true')
    main(cli.parse_args())
