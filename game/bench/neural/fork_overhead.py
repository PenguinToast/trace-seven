"""E1434. Measure supplementary work on matched published prefixes.

Run fork_overhead.py WAVE UPDATES in the operator game directory under
the fork_progress environment. UPDATES counts 432-game batches on each
device, alternating learners. The supplementary clock sits inside staging.
It is not a full training wall clock.
"""
from argparse import ArgumentParser
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_progress as progress


def measure(files, name, wave, count):
    stats = Counter()
    for idx in range(count):
        lane = 'lane'+str(idx%2)
        log = json.loads(files[f'{lane}/{idx//2:04d}.ready.json'])['log']
        progress.fork_receipt.check(log, name, lane, wave)
        require(log[-4]['iteration'] == idx//2, 'Wrong learner step')
        d = log[-1]['planning']
        stats.update({k: d[k] for k in ('roots', 'terminals', 'games', 'alternatives',
                                        'history_s', 'seconds', 'rows')})
        stats['decisions'] += log[-4]['decisions']
        if d['cost']:
            for stage in ('native', 'reference'):
                for k, v in d['cost'].get(stage, {}).items():
                    stats[stage+'_'+k] += v
            for k in ('retired', 'replayed', 'disputed', 'ordinary'):
                stats[k] += len(d['cost'][k])
    return dict(stats)


def report(wave, updates):
    require(wave in (0, 1) and 0 < updates <= 480 and updates%2 == 0, 'Use complete learner pairs')
    reader = progress.fork_plan.readers(wave)
    folder = Path('.neural', reader.protocol().root).resolve(strict=True)
    attempt, = folder.glob('attempt-*')
    jobs, course, scripts = reader.inputs(attempt)
    result = {}
    for job in jobs:
        name = job['name']
        files, manifest, sha, _ = progress.published_window.read_with_hashes(attempt, job)
        require(manifest['count'] >= updates, 'Incomplete publication')
        reader.review(files, manifest, job, course, scripts)
        mode = progress.fork_receipt.ORDER[name][wave]
        require(mode not in result, 'Duplicated assignment')
        result[mode] = dict(device=name, archive=sha, prefix=measure(files, name, wave, updates))
        del files
    require(set(result) == {'paired', 'single'}, 'Incomplete comparison')
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('wave', type=int)
    cli.add_argument('updates', type=int)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
