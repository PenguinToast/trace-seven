"""Project two or three independent policies through two actors and one learner.

From game/ run the following command on completed, verified runs.
python -IB bench/neural/stream_capacity.py .neural/delivery-e663 .neural/pair-e670 .neural/entropy-e672

Reconstruct the launch, waits and exit from the original child clocks.
The +5% scenario stretches every update phase. The separate handoff
scenario charges 250 ms per release. Both leave startup and exit alone.
The six streams can share starting weights and deals. Count the same
work across orders, never as additional games or independent outcomes.
"""
import argparse
from dataclasses import dataclass
from hashlib import sha256
from itertools import chain, permutations
import json
import math
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from duplex_worker import _timing
from encoder_overlap import release_timing
from stream_fixture import require


NOTICE = ('Projections only. Reorder complete policy streams, holding observed durations fixed '
          'except for the stated sensitivity. No additional training evidence. Host contention, '
          'memory feasibility and actual throughput with three policies remain unmeasured.')
GAMES = 432
ROUNDS = 12


@dataclass(frozen=True)
class Lane:
    name: str
    startup: float
    updates: tuple
    shutdown: float


def schedule(lanes, *, stretch=1., handoff=0.):
    """One full-width rollout, at most two collectors through credit, one ordered learner."""
    n = len(lanes)
    require(n in (2, 3) and len({x.name for x in lanes}) == n and all(x.updates for x in lanes)
            and stretch >= 1 and handoff >= 0, 'Invalid stream schedule')
    free = [x.startup for x in lanes]
    actor = [0., 0.]
    release = saved = idle = learner_idle = 0.
    # Policy i%n can only use its own previous saved weights. Actor i%2
    # may be needed by its last rollout for repair until verification.
    turns = zip(*(x.updates for x in lanes), strict=True)
    for i, (full, tail, credit, learn) in enumerate(chain.from_iterable(turns)):
        start = max(release, free[i % n], actor[i % 2])
        idle += start-release
        release = start + full*stretch + handoff
        verified = release + (tail+credit)*stretch
        actor[i % 2] = verified
        begin = max(verified, saved)
        learner_idle += begin-saved
        saved = begin + learn*stretch
        free[i % n] = saved
    seconds = max(t+x.shutdown for t, x in zip(free, lanes, strict=True))
    # Both idle totals include startup and drain and overlap one another.
    return dict(seconds=seconds, collector_idle_s=idle + seconds-release,
                learner_idle_s=learner_idle + seconds-saved)


def read(root, study):
    path = root/'graph'
    info = json.loads((path/'clock.json').read_bytes())
    finish = json.loads((path/'finish.json').read_bytes())
    require(info['rounds'] == ROUNDS and info['starts'] == [0, 0] and not info['serial']
            and all(info[k] is True for k in ('early_release', 'tail_release', 'delivery'))
            and info['fresh'] == 'graph' and info.get('exchange', False) is (study != 663)
            and info.get('pair_gradients', False) is (study == 670)
            and info.get('zero_entropy', False) is (study == 672) and len(finish['runs']) == 2,
            'Unexpected timing study')
    windows = []
    counts = []
    for slot, run in enumerate(finish['runs']):
        run['events'] = list(map(json.loads, (path/f'{slot}.jsonl').read_bytes().splitlines()))
        windows.append(json.loads((path/f'{slot}.handoff.json').read_bytes()))
        arm = 'ab'[slot]
        folder = path/(arm+'-graph')
        args = json.loads((folder/'args.json').read_bytes())
        require(args['workload_sha256'] == sha256((root/(arm+'.json')).read_bytes()).hexdigest()
                and args['iterations'] == ROUNDS and args['epochs'] == 2 and args['shared_encoder']
                and args['entropy'] == (0. if study == 672 else .003)
                and args.get('pair_gradients', False) is (study == 670), 'Wrong learner')
        rows = list(map(json.loads, folder.with_suffix('.log').read_bytes().splitlines()))
        audits = [r for r in rows if 'verified' in r]
        updates = [r for r in rows if 'iteration' in r]
        epochs = [r['ppo'] for r in rows if 'ppo' in r]
        require(len(audits) == len(updates) == ROUNDS and len(epochs) == 2*ROUNDS, 'Missing receipts')
        for i, (a, u) in enumerate(zip(audits, updates, strict=True)):
            require(a['streamed'] and a['verified'] == u['games'] == GAMES and u['teacher_free']
                    and u['iteration'] == i and all(p['choices'] == u['decisions'] > 0
                                                   for p in epochs[2*i:2*i+2]), 'Incomplete update')
        counts.append(sum(u['decisions'] for u in updates))
    t = _timing(info, **finish)
    times = release_timing(t, windows, True)['windows']
    lanes = []
    for slot, run in enumerate(t['runs']):
        events = run['events']
        splits = []
        for i, w in enumerate(times[slot::2]):
            learn, saved = events[4*i+2:4*i+4]
            require(w['release'] <= w['primary_end'] <= w['verified'] <= learn['clock'], 'Bad release')
            splits.append((w['release']-w['rollout'], w['primary_end']-w['release'],
                           w['verified']-w['primary_end'], saved['clock']-learn['clock']))
        # Retain the launch offset and process exit. Remove only gate waits.
        startup = events[0]['clock']-events[0]['wait_s']-t['start']
        lanes.append(Lane(f'{study}-{"ab"[slot]}', startup, tuple(splits), run['finish_s']))
    estimate = schedule(lanes)['seconds']
    require(0 < estimate <= t['seconds']+.001, 'Clock shorter than dependencies')
    columns = zip(*(update for lane in lanes for update in lane.updates), strict=True)
    totals = dict(zip(('before_release', 'tail', 'verification_and_credit', 'learning_through_save'),
                      map(math.fsum, columns), strict=True))
    return lanes, dict(measured_s=t['seconds'], modeled_s=estimate, decisions=sum(counts),
                       measured_games_h=2*ROUNDS*GAMES*3600/t['seconds'], overlapping_phase_s=totals)


def sweep(lanes, group, **settings):
    """Process the same six intact chains in groups of two or three, including each drain."""
    require(len(lanes) == len({x.name for x in lanes}) == 6 and group in (2, 3)
            and len({len(x.updates) for x in lanes}) == 1, 'Require six distinct equal-length streams')
    games = len(lanes)*len(lanes[0].updates)*GAMES
    clocks = {order: schedule(order, **settings) for order in permutations(lanes, group)}
    totals = []
    for order in permutations(lanes):
        runs = [clocks[order[i:i+group]] for i in range(0, 6, group)]
        totals.append({k: sum(run[k] for run in runs) for k in runs[0]})
    rates = [games*3600/x['seconds'] for x in totals]
    return dict(streams=group, orders=len(totals), games=games,
                games_h=dict(min=min(rates), median=median(rates), max=max(rates)),
                median_clocks={k: median(row[k] for row in totals) for k in totals[0]})


def report(delivery, paired, zero):
    inputs = {}
    lanes = []
    for number, root in [(663, delivery), (670, paired), (672, zero)]:
        pair, inputs[number] = read(root, number)
        lanes.extend(pair)
    return dict(notice=NOTICE, inputs=inputs, two=sweep(lanes, 2), three=sweep(lanes, 3),
                three_plus_five_percent=sweep(lanes, 3, stretch=1.05),
                three_extra_250ms_per_release=sweep(lanes, 3, handoff=.25))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ('delivery', 'paired', 'zero'):
        parser.add_argument(option, type=Path)
    print(json.dumps(report(**vars(parser.parse_args())), allow_nan=False))
