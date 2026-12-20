"""E891. Complete the own-lineage cells for the two E883 endpoint age pairs.

Use the E851 operator's game/ directory and CPU interpreter with pinned Bun.
--check reads existing cells. --play dispatches only missing diagonal cells.
E883 can still be in progress. Its files are never modified by this driver.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import file_digest
from itertools import product
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cross_field as field
import cross_games as actor
from dual_report import require

ROOT = Path('.neural/lineage-field-e891')
ROSTER = '237f9eeac57cb89b66db195efe0da4eec77702cd93c15092f72326d1dd7de94a'
RATES = {'slow': ('a0', 'b1'), 'fast': ('a1', 'b0')}
AGES = (0, 240)


def suite(diagonal):
    for pair in RATES.values():
        for a, b in product(pair, repeat=2):
            if (a == b) == diagonal:
                for i, j in product(AGES, repeat=2):
                    yield f'{a}-{i}', f'{b}-{j}'


def cell(corp, runner):
    base = ROOT if corp.split('-')[0] == runner.split('-')[0] else field.ROOT
    return base/f'{corp}-vs-{runner}.json'


def roster():
    spec = field.load(240)
    prior = json.loads((field.panels.FIELD/'through-240.json').read_bytes())
    require(field.fingerprint(spec) == ROSTER and prior['reference'] == spec['reference'],
            'Expected the E883 endpoint roster and evaluator')
    for key, pin in spec['pins'].items():
        who, age = key.split('-')
        require(prior['panels']['circuit-'+who[0]]['lane'+who[1]+'-'+age]['sha'] == pin,
                'Unexpected E851 endpoint')
    return spec


def read(*, complete=True):
    """Validate the original E883 anchor even before new games are scheduled."""
    spec = roster()
    cfg = dict(pool='dev', seed=field.DEALS, parallel=field.SIZE, maxSteps=24000, workers=4,
               runtime='bun', version=2, headless=True, manual=True, binary=True,
               temperature=1., deterministic=True, groups=1)
    runtime = openings = None
    results = {}
    for diagonal in (False, True):
        for c, r in suite(diagonal):
            path = cell(c, r)
            if not complete and runtime is not None and not path.exists():
                continue
            require(path.is_file() and path.resolve(strict=True) == path.absolute(),
                    'Missing or indirect cell '+str(path))
            record = json.loads(path.read_bytes())
            link = record['cell']['link']
            if runtime is None:
                runtime = link['runtime']
                bun = runtime['bun']
                with Path(bun['executable']).open('rb') as f:
                    require(bun['version'] == '1.4.4' and file_digest(f, 'sha256').hexdigest() == bun['sha256']
                            and runtime['torch'] == str(actor.torch.__version__)
                            and type(runtime['threads']) is int and runtime['threads'] == 1,
                            'Changed E883 runtime')
            expected = actor.bind(spec, runtime, c, r, cfg)
            rows = actor.validate(record, expected)
            require(actor.identity(link) == actor.identity(expected), 'Changed cell link types')
            for row in rows:
                require(type(row['i']) is int and type(row['steps']) is int
                        and isinstance(row['schedule'], list) and isinstance(row['lists'], list)
                        and all(isinstance(k, str) and k for k in
                                [*row['schedule'], *row['lists'], row['corp'], row['runner']]),
                        'Invalid opening or terminal row')
            observed = [(tuple(row['schedule']), tuple(row['lists']), row['corp'], row['runner']) for row in rows]
            if openings is None:
                openings = observed
                require(len({row[0] for row in openings}) == field.SIZE, 'Repeated opening')
            require(openings == observed, 'Changed opening registration or ordering')
            results[c, r] = [int(row['winner'] == 'corp') for row in rows]
    return spec, results


def play(shards):
    spec, saved = read(complete=False)
    require(field.panels.reference() == spec['reference'], 'Changed frozen E851 reference')
    ROOT.mkdir(exist_ok=True)
    require(ROOT.resolve(strict=True) == ROOT.absolute(), 'Indirect output folder')
    target = ROOT/'inputs-240.json'
    raw = (field.ROOT/target.name).read_bytes()
    require(json.loads(raw) == dict(spec=spec, digest=ROSTER), 'Changed E883 roster')
    if not target.exists():
        with target.open('xb') as f:
            f.write(raw)
    require(target.resolve(strict=True) == target.absolute() and target.read_bytes() == raw,
            'Unexpected staged roster')
    pending = [pair for pair in suite(True) if pair not in saved]
    print('E891 missing diagonal cells', len(pending), flush=True)

    def launch(subset):
        cmd = [sys.executable, '-IB', '-u', str(field.PLAYER.resolve()), str(ROOT.resolve()),
               str((field.panels.FIELD/'weights').resolve()), '240', json.dumps(subset)]
        subprocess.run(cmd, cwd=field.panels.FROZEN, check=True)

    with ThreadPoolExecutor(shards) as pool:
        list(pool.map(launch, [pending[i::shards] for i in range(min(len(pending), shards))]))
    _, done = read(complete=False)
    require(all(pair in done for pair in suite(True)), 'Incomplete E891 diagonal cells')
    print('E891 verified all 16 diagonal cells', flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--play', action='store_true')
    mode.add_argument('--check', action='store_true')
    cli.add_argument('--shards', type=int, choices=(1, 2), default=2)
    args = cli.parse_args()
    if args.play:
        play(args.shards)
    else:
        _, saved = read(complete=False)
        for same in (False, True):
            print('own' if same else 'cross', sum(k in saved for k in suite(same)), 'of 16 valid cells')
