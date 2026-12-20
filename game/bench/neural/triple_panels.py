"""E676. Match each KL treatment to the same control on E657's CPU grids.

From game/ with CUDA hidden, run triple_panels.py control --evaluate,
then low --evaluate and high --evaluate. Omit --evaluate for readback.
Use --check for source, control cache and endpoint checks without play.
For E682 use corp, runner and both after the same control.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from exchange_panels import Endpoint, suite
import triple_training as training


ROOT = training.REFERENCE
SEAT_ROOT = Path('.neural/seat-critic-e682')


def endpoints(name, runs):
    require(training.ROUNDS == 8 and training.PENALTY == dict(control=.2, low=.1, high=.4)
            and all(runs[a]['arm'] == a and runs[a]['learners'].keys() == training.PENALTY.keys()
                    for a in 'ab'), 'Wrong E676 schedule')
    names = ('control',) if name == 'control' else ('control', name)
    return {k: Endpoint(ROOT/k, training.ROUNDS-1, {a: runs[a]['learners'][k] for a in 'ab'}) for k in names}


def main(name, *, check=False, play=False):
    seat = name in training.SHARES
    root = SEAT_ROOT if seat else ROOT
    runs = {arm: training.report(root, arm, seat=seat) for arm in 'ab'}
    if seat:
        # report(seat=True) already verified each old control against this receipt.
        prior = {a: json.loads((ROOT/(a+'.log')).read_bytes()) for a in 'ab'}
        entries = endpoints('control', prior)
        entries[name] = Endpoint(root/name, training.ROUNDS-1,
                                 {a: runs[a]['learners'][name] for a in 'ab'})
    else:
        entries = endpoints(name, runs)
    if play and name != 'control':
        require(all((entries['control'].panel(a)/'report.json').is_file() for a in 'ab'),
                'Evaluate the shared control first')
    result = suite(name, entries, check=check, play=play)
    if not check:
        result['kl_penalty'] = {k: training.PENALTY.get(k, .2) for k in entries}
        if seat:
            result['seat_critic'] = {'control': [1., 1.], name: training.SHARES[name]}
        # One physical GPU shared across all three settings in each run.
        result['concurrent_games_h'] = {arm: run['games_h'] for arm, run in runs.items()}
    return result


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('name', choices=training.PENALTY.keys() | training.SHARES.keys())
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--evaluate', action='store_true')
    mode.add_argument('--check', action='store_true')
    args = p.parse_args()
    print(json.dumps(main(args.name, check=args.check, play=args.evaluate), allow_nan=False))
