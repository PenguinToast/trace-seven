"""E657. Time independent dense and shared learners on fresh paired self-play.

From game/ run python -IB bench/neural/encoder_stretch.py NEW --stage.
Run with --run graph followed by --run dense on one visible RTX 4090.
Use --evaluate with CUDA hidden. Omit --run to check completed evidence.
"""
import argparse
import json
from pathlib import Path
import statistics
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
from duplex_worker import _timing
import encoder_matched as training
from encoder_overlap import launch, release_timing
from native_trial import check_prefix
import seat_projection as grid

ROUNDS = 12
SEEDS = {'a': 967, 'b': 971}
PINS = {'a': '5402c60c4eae0197cf00b65e95163d2dc95c02aefe21295e61a863549c90921f',
        'b': '3fc51b9a49c5e98eb970fc4cd7481c333734fb9a941552246796491f8727db33'}


def stage(root):
    root.mkdir()
    for arm in 'ab':
        raw = subprocess.check_output(['bun', 'bench/rust/policy_probe.ts', '--seed', 'fresh-657-'+arm,
                                       '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0'])
        require(digest(raw) == PINS[arm], 'Wrong fresh deals')
        (root/(arm+'.json')).write_bytes(raw)
    check_workloads(root)


def check_workloads(root, *, pins=PINS):
    require(training.digest(training.EXE) == '88b381ff711e6a88dfacf3a11562988a3fa7cb8c2ad02ddfa6ec6b8bca6a7191',
            'Different simulator')
    for arm in 'ab':
        require(training.digest(root/(arm+'.json')) == pins[arm]
                and training.digest(training.BASE/(arm+'.pt')) == training.PARENTS['span-'+arm]['checkpoint'],
                'Changed parent or deal schedule')


def fresh_command(base, name, target):
    require(name in ('a-graph', 'b-graph', 'a-dense', 'b-dense', 'a-rotate', 'b-rotate')
            and target == base/name.split('-')[1]/name, 'Unexpected fresh learner')
    return training.command(base, name, target, seeds=SEEDS, iterations=ROUNDS)


def session(root, mode, *, pins=PINS, seeds=SEEDS, zero_entropy=False, rounds=ROUNDS, parents=None):
    """One wall clock across both processes, including startup and exit."""
    base = root/mode
    info = json.loads((base/'clock.json').read_bytes())
    finish = json.loads((base/'finish.json').read_bytes())
    require(info['starts'] == [0, 0] and info['rounds'] == rounds and info['serial'] is False
            and info['early_release'] is True and info['tail_release'] is True
            and info['fresh'] == mode and len(finish['runs']) == 2, 'Wrong schedule')
    windows, results = [], {}
    for i, arm in enumerate('ab'):
        run = finish['runs'][i]
        folder = base/(arm+'-'+mode)
        elapsed = run['finished'] - run['spawn']
        stats, shuffle, opts = training.result(folder, seeds=seeds, workload=pins,
                                                iterations=rounds, concurrent_s=elapsed, zero_entropy=zero_entropy,
                                                parent_sha=training.digest(parents[arm]) if parents else None)
        require(Path(opts['workload']).resolve() == (root/(arm+'.json')).resolve()
                and Path(opts['checkpoint']).resolve() == (parents[arm] if parents else training.BASE/(arm+'.pt')).resolve()
                and not {'seat_projection', 'align_temperature', 'block_sample', 'critic_loss',
                         'runner_critic', 'paired_actor', 'conversion_rounds'} & opts.keys(),
                'Unexpected learner')
        results[arm] = stats, shuffle, opts
        run['events'] = list(map(json.loads, (base/f'{i}.jsonl').read_bytes().splitlines()))
        windows.append(json.loads((base/f'{i}.handoff.json').read_bytes()))
    timeline = _timing(info, **finish)
    timeline['handoff'] = release_timing(timeline, windows, True)
    starts = [r['events'][0]['clock'] for r in timeline['runs']]
    saves = sorted(e['clock'] for r in timeline['runs'] for e in r['events'] if e['event'] == 'saved')
    seconds = timeline['seconds']
    require(len(saves) == 2*rounds and 0 < saves[-1]-min(starts) < seconds
            and timeline['overlap_s'] > 0, 'Incomplete overlap')
    games, choices = (sum(r[0][k] for r in results.values()) for k in ('games', 'decisions'))
    samples = [line.split(',') for line in (base/'gpu.csv').read_text().splitlines() if line]
    # Drop both initial saves and the last two, measuring between complete
    # pairs. This secondary rate excludes cold start and final drain.
    interior = saves[-3]-saves[1]
    report = dict(games=games, decisions=choices, seconds=seconds, games_h=games*3600/seconds,
                  decisions_s=choices/seconds, interior_s=interior, interior_games_h=(games-4*432)*3600/interior,
                  activity=statistics.mean(float(r[1]) for r in samples), peak_MiB=max(int(r[2]) for r in samples),
                  samples=len(samples), timeline=timeline, learners={k: v[0] for k, v in results.items()})
    return report, results


def report(root, *, panels=False):
    dense, original = session(root, 'dense')
    shared, fork = session(root, 'graph')
    require(shared['timeline']['end'] <= dense['timeline']['start'], 'Changed order or shared GPU time')

    def paired(base, output, arm):
        before, after = original[arm], fork[arm]
        require(before[1:] == after[1:], 'Unmatched protocol or opening shuffle')
        check_prefix(base/(arm+'-dense'), output/(arm+'-graph'), 1, identical_updates=False)
        return dict(dense=before[0], graph=after[0])

    paired_results = grid.report(root/'dense', root/'graph', panels, candidate='graph', comparison=paired,
                                 suite='stretch-e657')
    return dict(dense=dense, graph=shared, paired=paired_results)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('root', type=Path)
    modes = p.add_mutually_exclusive_group()
    modes.add_argument('--stage', action='store_true')
    modes.add_argument('--run', choices=('graph', 'dense'))
    modes.add_argument('--evaluate', action='store_true')
    modes.add_argument('--panels', action='store_true')
    args = p.parse_args()
    root = args.root
    if args.stage:
        stage(root)
        print(json.dumps(PINS))
    elif args.run:
        if args.run == 'dense':
            session(root, 'graph')
        launch(root, root/args.run, tail_release=True, fresh=args.run)
        print(json.dumps(session(root, args.run)[0], allow_nan=False))
    else:
        if args.evaluate:
            report(root)
            grid.evaluate(root/'dense', root/'graph', candidate='graph', suite='stretch-e657', rounds=ROUNDS)
        print(json.dumps(report(root, panels=args.panels or args.evaluate), allow_nan=False))
