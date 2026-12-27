"""Generate paired seat trajectories using independent workers and no database."""
import argparse
import json
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def require_script(script):
    if not Path(script).is_file():
        raise RuntimeError(f'{Path(script).name} belonged to the retired TypeScript simulator. '
                           'Reproduce that experiment from fc21b43f7 with its original inputs. '
                           'Current native checks live in game/rust/ai and game/rust/sampling.')


def runtime_command(runtime):
    name = Path(runtime).stem.lower()
    if name not in ('node', 'bun'):
        raise ValueError('Provide a node or bun executable')
    flags = ['--experimental-strip-types'] if name == 'node' else ['--no-env-file', '--no-install']
    return [runtime, *flags]


def sim_command(runtime='node'):
    return [*runtime_command(runtime), str(Path(__file__).with_name('sim.ts'))]


def positive(s):
    value = int(s)
    if value <= 0:
        raise argparse.ArgumentTypeError('Expected a positive integer')
    return value


def collect(args):
    require_script(Path(__file__).with_name('sim.ts'))
    folder = args.directory
    folder.mkdir(parents=True, exist_ok=False)
    start = time.monotonic()
    config = dict(pool=args.pool, games=args.games, seed=args.seed, workers=min(args.workers, args.games),
                  maxSteps=args.max_steps, manual=args.manual, version=args.version, selective=args.selective,
                  headless=args.headless)
    if args.decks:
        config['decks'] = json.loads(args.decks.read_text(encoding='utf8'))

    def run(shard):
        path = folder / f'{shard:03}.bin'
        options = dict(config, shard=shard, file=str(path.resolve()))
        output = subprocess.check_output(sim_command(args.runtime), input=json.dumps(options).encode())
        return json.loads(output)

    with ThreadPoolExecutor(config['workers']) as workers:
        results = list(workers.map(run, range(config['workers'])))
    totals = {k: sum(r[k] for r in results) for k in ('complete', 'steps', 'choices')}
    if totals['complete'] != args.games:
        raise RuntimeError('Incomplete collection')
    coverage = {k: sorted(set().union(*(r[k] for r in results))) for k in ('designs', 'offered', 'selected')}
    totals['seconds'] = round(time.monotonic() - start, 2)
    # Write the manifest last. A partial shard is never a valid training set.
    summary = dict(config, runtime=args.runtime, **totals, **coverage)
    (folder / 'collection.json').write_text(json.dumps(summary, indent=2), encoding='utf8')
    print(totals, {k: len(v) for k, v in coverage.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, help='new directory under .neural')
    parser.add_argument('--runtime', default='node', help='node or bun executable')
    parser.add_argument('--headless', action='store_true')
    parser.add_argument('--games', type=positive, default=179)
    parser.add_argument('--workers', type=positive, default=6)
    parser.add_argument('--seed', default='teacher')
    parser.add_argument('--version', type=int, choices=[1, 2], default=2)
    parser.add_argument('--pool', choices=['all', 'varied', 'open', 'standard', 'starter'], default='all')
    parser.add_argument('--manual', action='store_true', help='stop at all windows')
    parser.add_argument('--selective', action='store_true', help='include quoted break subsets')
    parser.add_argument('--decks', type=Path, help='JSON array of [Corp deck, Runner deck] overrides pool')
    parser.add_argument('--max-steps', type=positive, default=6000)
    collect(parser.parse_args())
