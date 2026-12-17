"""Matched play-quality diagnostic on the four Gateway registrations.

Keep all players in the TS referee. Separate the effects of timing, optional
expanded breaker plans, the reduced input and skipping forced Continue.
"""
import argparse
import json
from pathlib import Path
import sys
import time

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from model import load, schema
from panel import digest
from train import reference_hash
from workers import WorkerPool

# manual timing, added breaker plans, compact input, bypass forced passes
PROFILES = {
    'usual': (False, True, False, False),
    'windows': (True, True, False, False),
    'manual': (True, False, False, False),
    'compact': (True, False, True, False),
    'passes': (True, False, True, True),
}
OPPONENTS = ('medium', 'guarded', 'hard')
SEATS = ('corp', 'runner')


def timing_probe(compact, forced_passes, live_ice=False, subroutines=False, captions=False, run_history=False, corp_text=False):
    """Only the two compact arms of the timing panel may use live ICE."""
    probe = dict(compact=compact, forcedPasses=forced_passes)
    if compact:
        if corp_text:
            probe['corpText'] = True
            run_history = True
        if live_ice or subroutines or captions or run_history:
            probe['liveIce'] = True
        if subroutines or captions or run_history:
            probe['subroutines'] = True
        if captions or run_history:
            probe['captions'] = True
        if run_history:
            probe['runHistory'] = True
    return probe


def assignments(deals):
    if deals < 4 or deals % 4:
        raise ValueError('Expected complete groups of four Gateway pairs')
    return [dict(index=i, corp='net' if side == 'corp' else rival, runner='net' if side == 'runner' else rival)
            for i in range(deals) for side in SEATS for rival in OPPONENTS]


def summary(jobs, results, reference=None):
    if len(jobs) != len(results) or (reference is not None and len(reference) != len(jobs)):
        raise ValueError('Incomplete timing panel')
    expected = assignments(len(jobs)//6)
    if jobs != expected:
        raise ValueError('Unpaired jobs')
    pairs = {}
    wins = {side: {opp: [] for opp in OPPONENTS} for side in SEATS}
    for i, (job, r) in enumerate(zip(jobs, results)):
        key = job['index'] % 4
        if (r.get('winner') not in SEATS or not r.get('timing') or
                pairs.setdefault(key, r['lists']) != r['lists'] or
                (reference is not None and r['lists'] != reference[i]['lists'])):
            raise ValueError('Stalled game or mismatched registrations')
        seat = int(job['runner'] == 'net')
        rival = job[SEATS[1-seat]]
        win = int(r['winner'] == SEATS[seat])
        old = win if reference is None else int(reference[i]['winner'] == SEATS[seat])
        wins[SEATS[seat]][rival].append((win, old))
    if len({tuple(pair) for pair in pairs.values()}) != 4:
        raise ValueError('Missing Gateway pairs')
    def paired(rows):
        delta = np.array([w-r for w, r in rows])
        return dict(wins=sum(w for w, _ in rows), changes=[int((delta == s).sum()) for s in (1, -1)])
    counts = {s: {o: paired(v) for o, v in by_opp.items()} for s, by_opp in wins.items()}
    return dict(seats=counts, **{k: sum(r['timing'][k] for r in results) for k in ('prompts', 'choices', 'passes')})


def main(args):
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(17)
    spec = schema(2, args.runtime)
    jobs = assignments(args.deals)
    args.output.mkdir(parents=True, exist_ok=False)
    header = dict(arguments=vars(args), model={s: digest(getattr(args, s)) for s in ('scratch','imitation')},
                  source=reference_hash(), profiles=PROFILES, jobs=jobs, torch=torch.__version__)
    (args.output / 'study.json').write_text(json.dumps(header, default=str), encoding='utf8')
    with WorkerPool() as pool:
        for lane in ('scratch', 'imitation'):
            net, checkpoint = load(getattr(args, lane), spec, 'cpu')
            if checkpoint['metadata'].get('teacher_free') is not (lane == 'scratch'):
                raise ValueError('Check checkpoint ancestry')
            previous = None
            for profile, (manual, selective, compact, skip) in PROFILES.items():
                config = dict(seed=args.prefix, pool='starter', parallel=96, maxSteps=6000,
                              runtime=args.runtime, workers=args.workers, binary=True, headless=True,
                              manual=manual, selective=selective, temperature=.6,
                              timingProbe=timing_probe(compact, skip, getattr(args, 'live_ice', False),
                                                       getattr(args, 'subroutines', False), getattr(args, 'captions', False),
                                                       getattr(args, 'run_history', False),
                                                       getattr(args, 'corp_text', False)))
                start = time.perf_counter()
                results, _ = play(config, jobs, {'net': net}, sample=True, pool=pool)
                elapsed = time.perf_counter()-start
                row = summary(jobs, results, previous)
                print(json.dumps(dict(lane=lane, profile=profile, seconds=round(elapsed,2), **row)), flush=True)
                path = args.output / f'{lane}-{profile}.json'
                path.write_text(json.dumps(results), encoding='utf8')
                previous = results


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('output', type=Path)
    p.add_argument('--scratch', type=Path, required=True)
    p.add_argument('--imitation', type=Path, required=True)
    p.add_argument('--deals', type=int, default=32)
    p.add_argument('--prefix', default='timing-a')
    p.add_argument('--runtime', default='node')
    p.add_argument('--workers', type=int, default=2)
    p.add_argument('--corp-text', action='store_true', default=argparse.SUPPRESS, help='Use compact 7 with extra Corp captions')
    p.add_argument('--run-history', action='store_true', default=argparse.SUPPRESS,
                   help='Use compact v6 for compact arms')
    p.add_argument('--captions', action='store_true', default=argparse.SUPPRESS,
                   help='Use compact v5 for both compact and passes, retaining the full controls')
    p.add_argument('--subroutines', action='store_true', default=argparse.SUPPRESS,
                   help='Use compact v4 for both compact and passes, retaining the full controls')
    p.add_argument('--live-ice', action='store_true', default=argparse.SUPPRESS,
                   help='Use compact v3 for both compact and passes, retaining all full input controls')
    main(p.parse_args())
