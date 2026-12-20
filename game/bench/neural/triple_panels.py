"""E676. Match each KL treatment to the same control on E657's CPU grids.

From game/ with CUDA hidden, run triple_panels.py control --evaluate,
then low --evaluate and high --evaluate. Omit --evaluate for readback.
Use --check for source, control cache and endpoint checks without play.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from exchange_panels import Endpoint, suite
import triple_training as training


ROOT = Path('.neural/triple-e676')


def endpoints(name, runs):
    require(training.ROUNDS == 8 and training.PENALTY == dict(control=.2, low=.1, high=.4)
            and all(runs[a]['arm'] == a and runs[a]['learners'].keys() == training.PENALTY.keys()
                    for a in 'ab'), 'Wrong E676 schedule')
    names = ('control',) if name == 'control' else ('control', name)
    return {k: Endpoint(ROOT/k, training.ROUNDS-1, {a: runs[a]['learners'][k] for a in 'ab'}) for k in names}


def main(name, *, check=False, play=False):
    runs = {arm: training.report(ROOT, arm) for arm in 'ab'}
    entries = endpoints(name, runs)
    if play and name != 'control':
        require(all((entries['control'].panel(a)/'report.json').is_file() for a in 'ab'),
                'Evaluate the shared control first')
    result = suite(name, entries, check=check, play=play)
    if not check:
        result['kl_penalty'] = {k: training.PENALTY[k] for k in entries}
        # One physical GPU shared across all three settings in each run.
        result['concurrent_games_h'] = {arm: run['games_h'] for arm, run in runs.items()}
    return result


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('name', choices=training.PENALTY)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--evaluate', action='store_true')
    mode.add_argument('--check', action='store_true')
    args = p.parse_args()
    print(json.dumps(main(args.name, check=args.check, play=args.evaluate), allow_nan=False))
