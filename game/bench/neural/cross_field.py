"""E883. Compare moving Corp and Runner policies at separate ages on new development deals.

From game/, use the CPU training Python with CUDA hidden and pinned Bun on PATH.
Use --through 120 or 240 to stage only newly available weights, then --play.
Results are private and keyed separately by both seats and evaluator identity.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels as panels
from dual_report import require
from index_replicates import fingerprint

ROOT = Path('.neural/cross-field-e883')
PLAYER = Path(__file__).with_name('cross_games.py')
SEED = 883
DEALS = 'cross-field-e883-dev'
SIZE = 144
TEMP = .6
PAIRS = (('a0', 'b1'), ('b1', 'a0'), ('a1', 'b0'), ('b0', 'a1'))


def player_id():
    return sha256(PLAYER.read_bytes().replace(b'\r\n', b'\n')).hexdigest()


def seal(attempt, through):
    field = panels.study()
    ref = panels.reference()
    weights, _ = panels.weights(attempt.resolve(strict=True), through, field)
    pins = {name[-1]+lane[-1]+'-'+str(age): pin for (name, lane, age), (_, pin) in weights.items()}
    return dict(study=field.plan.PLAN, reference=ref, actor=player_id(), pins=pins,
                through=through, deals=DEALS, games=SIZE, seed=SEED, temperature=TEMP)


def suite(through):
    ages = [n for n in panels.AGES if n <= through]
    return [(f'{a}-{c}', f'{b}-{r}') for a, b in PAIRS for c, r in product(ages, repeat=2)]


def verify(spec):
    expected = {k for pair in suite(spec['through']) for k in pair}
    pins = spec['pins']
    require(set(pins) == expected and len(set(pins.values())) == len(expected)
            and spec['actor'] == player_id() and spec['study'] == panels.plan.PLAN
            and spec['deals'] == DEALS and spec['games'] == SIZE and spec['seed'] == SEED
            and spec['temperature'] == TEMP, 'Wrong cross-play study')
    for pin in pins.values():
        require(len(pin) == 64 and panels.digest(panels.FIELD/'weights'/(pin+'.pt')) == pin,
                'Changed checkpoint')


def load(through):
    record = json.loads((ROOT/f'inputs-{through}.json').read_bytes())
    spec = record['spec']
    require(spec['through'] == through and fingerprint(spec) == record['digest'], 'Changed roster')
    verify(spec)
    return spec


def stage(attempt, through):
    raw = seal(attempt, through)
    verify(raw)
    if through == 240:
        old = load(120)
        require(old['pins'].items() <= raw['pins'].items() and old['reference'] == raw['reference'],
                'Cannot replace the earlier roster')
    ROOT.mkdir(exist_ok=True)
    path = ROOT/f'inputs-{through}.json'
    if not path.exists():
        with path.open('x') as f:
            json.dump(dict(spec=raw, digest=fingerprint(raw)), f)
    require(load(through) == raw, 'Changed verified inputs')
    print(through, fingerprint(raw), len(raw['pins']), 'authenticated policies', flush=True)


def play(through, smoke):
    spec = load(through)
    require(panels.reference() == spec['reference'], 'Changed development referee')
    pairs = suite(through)
    if smoke:
        pairs = pairs[:1]
    def launch(shard):
        cmd = [sys.executable, '-IB', '-u', str(PLAYER.resolve()), str(ROOT.resolve()),
               str((panels.FIELD/'weights').resolve()), str(through), json.dumps(shard)]
        if smoke:
            cmd.append('--smoke')
        subprocess.run(cmd, cwd=panels.FROZEN, check=True)
    with ThreadPoolExecutor(2) as pool:
        list(pool.map(launch, [s for s in (pairs[::2], pairs[1::2]) if s]))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--through', type=int, choices=(120, 240), required=True)
    which = p.add_mutually_exclusive_group(required=True)
    which.add_argument('--stage', type=Path)
    which.add_argument('--play', action='store_true')
    which.add_argument('--smoke', action='store_true')
    args = p.parse_args()
    if args.stage:
        stage(args.stage, args.through)
    else:
        play(args.through, args.smoke)
