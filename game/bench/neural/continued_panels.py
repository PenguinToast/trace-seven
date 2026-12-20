"""Evaluate the late Scratch parents once, then compare the matched continuations.

Run on CPU in order with --evaluate. Use --check before playing or omit
both flags for a verified readback of the saved panels. All use E657 deals.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
from exchange_panels import Endpoint, suite

CONTROL = Path('.neural/continued-e686')
TREATMENT = Path('.neural/credit-e687')
EXTENDED = Path('.neural/extended-e689')
AFTER = Path('.neural/after-e699')
CLONES = {name: Path('.neural/clone-e711')/name for name in ('positive', 'uniform')}


class Start:
    @staticmethod
    def panel(arm):
        return CONTROL/'parents'/(arm+'-graph')

    @staticmethod
    def checkpoint(arm):
        return training.PARENTS[arm]

    @staticmethod
    def fingerprint(arm):
        return training.ENDPOINTS[training.SOURCES[arm]]


def main(name, *, check=False, play=False):
    def endpoint(root, run):
        return Endpoint(root/'graph', training.ROUNDS-1, run['learners'])

    runs = {}
    if name == 'start':
        points = dict(start=Start())
        baseline = 'E475'
    elif name == 'ordinary':
        runs[name], _ = training.report(CONTROL, dict(dispatch=True, two_step=False))
        points = dict(control=Start(), ordinary=endpoint(CONTROL, runs[name]))
        baseline = 'E542'
    elif name == 'extended':
        from continued_source import ROUNDS, PARENTS
        runs['ordinary'], _ = training.report(CONTROL, dict(dispatch=True, two_step=False))
        control = endpoint(CONTROL, runs['ordinary'])
        for arm in 'ab':
            if control.fingerprint(arm) != PARENTS[arm]['checkpoint']:
                raise ValueError('Different ordinary starting policy')
        runs[name], _ = training.report(EXTENDED, dict(extend=True, dispatch=False, two_step=False))
        points = dict(control=control, extended=Endpoint(EXTENDED/'graph', ROUNDS-1, runs[name]['learners']))
        baseline = 'ordinary'
    elif name == 'after':
        import after_training as after
        runs['extended'], _ = training.report(EXTENDED, after.ORDINARY)
        control = Endpoint(EXTENDED/'graph', after.previous.ROUNDS-1, runs['extended']['learners'])
        runs[name], _ = training.report(AFTER, after.CONFIG)
        parents = json.loads((AFTER/'parents.json').read_bytes())['parents']
        for arm in 'ab':
            if control.fingerprint(arm) != parents[arm]['checkpoint']:
                raise ValueError('Different continuation parent')
        points = dict(control=control, after=Endpoint(AFTER/'graph', after.ROUNDS-1, runs[name]['learners']))
        baseline = 'extended'
    elif name in CLONES or name == 'selectivity':
        # Evaluate each candidate once. The direct selective vs uniform
        # contrast reads those same panels, preserving every outcome.
        direct = name == 'selectivity'
        if direct and (play or check):
            raise ValueError('Selectivity is readback only')
        candidate = 'positive' if direct else name
        for mode in (CLONES if direct else [candidate]):
            runs.update(training.compare(CONTROL, CLONES[mode],
                                         dict(dispatch=True, two_step=False, self_clone=mode)))
        baseline = 'uniform' if direct else 'ordinary'
        reference = endpoint(CLONES['uniform'], runs['uniform']) if direct else endpoint(CONTROL, runs['control'])
        points = {'control': reference, candidate: endpoint(CLONES[candidate], runs[candidate])}
        name = candidate
    elif name == 'two_step':
        runs = training.compare(CONTROL, TREATMENT, dict(dispatch=True, two_step=True))
        points = dict(control=endpoint(CONTROL, runs['control']),
                      two_step=endpoint(TREATMENT, runs[name]))
        baseline = 'ordinary'
    else:
        raise ValueError(name)
    result = suite(name, points, check=check, play=play)
    result['baseline'] = baseline
    result['games_h'] = {k: r['games_h'] for k, r in runs.items()}
    return result


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('name', choices=['start', 'ordinary', 'two_step', 'extended', 'after', *CLONES, 'selectivity'])
    mode = p.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--evaluate', action='store_true')
    args = p.parse_args()
    print(json.dumps(main(args.name, check=args.check, play=args.evaluate), allow_nan=False))
