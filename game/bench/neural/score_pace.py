"""Paired training-deal diagnostic at 131072. Only the frozen Corp changes.

Use full v2 selective timing, CPU FP32 and ordinary policy sampling. The
current Runner plays at its training temperature of 1 on both branches.
The two games have separate simulators, seat memories and RNGs. Identical
prefixes share a forward result so padding cannot cause the first split.
"""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import random
from statistics import mean, stdev
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _draws, _sample
from collect import positive, sim_command
from model import batch_rows, load, schema
from wire import words
from workers import WorkerPool, rollout

SEATS = ('corp', 'runner')
ANCHOR = {'corp': 129024, 'runner': 131072}


def validate(lane, seat, block, metadata, digest):
    end = ANCHOR[seat]
    if (lane not in ('scratch', 'imitation') or block['lane'] != lane or block['sha256'] != digest
            or block['start'] != end - 2048 or block['end'] != end or block['incomplete']
            or metadata.get('games') != end or metadata.get('teacher_free') is not (lane == 'scratch')):
        raise ValueError('Wrong anchor, incomplete block or wrong training ancestry')


def anchors(source, lane, spec):
    networks, hashes = {}, {}
    for side, end in ANCHOR.items():
        path = source / f'{lane}-{end:06d}.pt'
        block = json.loads(path.with_suffix('.json').read_text())
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        net, state = load(path, spec, 'cpu')
        validate(lane, side, block, state['metadata'], digest)
        networks[side], hashes[side] = net.eval(), digest
        del state
    return networks, hashes


class Branches:
    """One synchronized cohort. Slot 2j is baseline and 2j+1 is treatment."""

    def __init__(self, indices, seed, deals, temperature):
        if not 0 < temperature <= 1:
            raise ValueError('Invalid temperature')
        self.indices, self.deals, self.temperature = list(indices), deals, temperature
        self.jobs = [dict(index=n, corp='past', runner='net') for n in self.indices for _ in range(2)]
        self.streams = {(i, side): random.Random(json.dumps([seed, deals, job['index'], side]))
                        for i, job in enumerate(self.jobs) for side in SEATS}
        self.hidden, self.split, self.games = {}, {}, {}
        self.counts = [Counter() for _ in self.jobs]

    @torch.inference_mode()
    def choose(self, batch, networks):
        items = {x['i']: x for x in batch}
        if len(items) != len(batch):
            raise ValueError('Duplicated request')
        moves = {}
        for side, net in networks.items():
            ids = [i for i, x in items.items() if x['side'] == side]
            if not ids:
                continue
            source, rows, hidden, positions = {}, [], [], []
            for i in ids:
                key = i, side
                item = items[i]
                row = words(item['row'])
                if (i in self.games or item['pilot'] != self.jobs[i][side] or row[4] != SEATS.index(side)
                        or row[2] != -1 or row[3] or not (row[-int(row[0]):] == -1).all()):
                    raise ValueError('Expected an unlabelled acting-seat observation')
                paired = i // 2 not in self.split
                if paired:
                    twin = items.get(i ^ 1)
                    if not twin or twin['side'] != side or twin['row'] != item['row']:
                        raise ValueError('Different observations before Corp fork')
                    other = (i ^ 1, side)
                    if ((key in self.hidden) != (other in self.hidden)
                            or key in self.hidden and not torch.equal(self.hidden[key], self.hidden[other])):
                        raise ValueError('Different recurrent memories before Corp fork')
                shared = i & ~1 if paired else i
                if shared not in source:
                    source[shared] = len(rows)
                    rows.append(row)
                    hidden.append(self.hidden[key] if key in self.hidden else torch.zeros(net.width))
                positions.append(source[shared])
            logits, _, _, next_hidden = net(*batch_rows(rows, 'cpu', net.spec), hidden=torch.stack(hidden))
            scores = logits[positions].float()
            if side == 'corp':
                # The scale applies after all policy adjustments and before softmax.
                scores[torch.tensor([bool(i % 2) for i in ids])] /= self.temperature
            seats = [(i, side) for i in ids]
            draws = _draws(seats, self.streams)
            choices = _sample(scores.log_softmax(-1).numpy(), seats, self.streams, draws)
            for i, pos, selected in zip(ids, positions, choices, strict=True):
                self.hidden[i, side] = next_hidden[pos].clone()
                self.counts[i][side] += 1
                moves[i] = selected
        for i in items:
            if i % 2 or i // 2 in self.split or moves[i] == moves[i + 1]:
                continue
            if items[i]['side'] != 'corp' or self.temperature == 1:
                raise ValueError('Unexpected fork')
            row = words(items[i]['row'])
            self.split[i // 2] = dict(step=sum(self.counts[i].values()) - 1, turn=int(row[6]),
                                      phase=int(row[7]), baseline=moves[i], treatment=moves[i + 1])
        return [moves[item['i']] for item in batch]

    def complete(self, result):
        i = result['i']
        if (i in self.games or result.get('winner') not in SEATS
                or result['deal'] != f"{self.deals}/{self.jobs[i]['index']}"
                or result['steps'] != sum(self.counts[i].values())):
            raise ValueError('Incomplete or misrouted game')
        self.games[i] = {k: v for k, v in result.items() if k != 'i'}
        self.games[i]['requests'] = dict(self.counts[i])

    def records(self):
        if len(self.games) != len(self.jobs):
            raise ValueError('Missing games')
        records = []
        for j, n in enumerate(self.indices):
            a, b = self.games[2*j], self.games[2*j+1]
            if any(a[k] != b[k] for k in ('deal', 'corp', 'runner', 'lists')):
                raise ValueError('Mismatched deals')
            if j not in self.split and a != b:
                raise ValueError('Unchanged pair diverged')
            records.append(dict(index=n, fork=self.split.get(j), baseline=a, treatment=b))
        return records


def measures(result):
    """All scheduled games. Ended games keep their final points through turn 8."""
    winner, reason = result['winner'], result['reason']
    stats = dict(corp_win=int(winner == 'corp'), corp_points_win=int((winner, reason) == ('corp', 'points')),
                 corp_flatline=int((winner, reason) == ('corp', 'flatline')),
                 runner_points_win=int((winner, reason) == ('runner', 'points')))
    stats['corp_points_win_by_8'] = stats['corp_points_win'] * (result['turn'] <= 8)
    ledger = result['ledger']
    turns = [event[0] for event in ledger]
    if (turns != sorted(turns) or any(t < 0 or t > result['turn'] for t in turns)
            or (ledger[-1][1:] if ledger else [0, 0]) != result['final']):
        raise ValueError('Inconsistent point ledger')
    for col, seat in enumerate(SEATS, 1):
        first = next((e[0] for e in ledger if e[col] > 0), 9)
        stats[seat + '_first_positive_turn_capped_9'] = min(9, first)
        for horizon in (4, 6, 8):
            stats[f'{seat}_positive_by_{horizon}'] = int(first <= horizon)
            stats[f'{seat}_points_at_{horizon}'] = next(
                (e[col] for e in reversed(ledger) if e[0] <= horizon), 0)
    return stats


def summary(records):
    if not records or len({r['index'] for r in records}) != len(records):
        raise ValueError('Missing or duplicated deals')
    samples = [(measures(r['baseline']), measures(r['treatment'])) for r in records]
    totals = {}
    for k in samples[0][0]:
        diff = [b[k] - a[k] for a, b in samples]
        change = mean(diff)
        # Normal approximation over paired deals, not across optimization seeds.
        radius = 1.96 * stdev(diff) / math.sqrt(len(diff)) if len(diff) > 1 else None
        totals[k] = dict(baseline=mean(a[k] for a, _ in samples), treatment=mean(b[k] for _, b in samples),
                         change=change, more=sum(d > 0 for d in diff), less=sum(d < 0 for d in diff),
                         ci95=[change-radius, change+radius] if radius is not None else None)
    return dict(pairs=len(records), changed=sum(r['fork'] is not None for r in records), means=totals)


def run(args):
    if args.out.exists() or not args.deals.strip() or args.deals.lower().strip().startswith('confirm'):
        raise ValueError('Expected a new output and a training seed')
    torch.set_num_threads(2)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(args.seed)
    spec = schema(2, args.runtime)
    networks, hashes = anchors(args.source, args.lane, spec)
    command = sim_command(args.runtime)
    command[-1] = str(Path(__file__).with_suffix('.ts'))
    config = dict(seed=args.deals, pool='varied', version=2, maxSteps=6000, binary=True,
                  registrationPrefix=True, selective=True, headless=True)
    records = []
    with WorkerPool() as pool:
        for start in range(0, args.pairs, args.parallel):
            ids = range(start, min(start + args.parallel, args.pairs))
            pairs = Branches(ids, args.seed, args.deals, args.temperature)
            workers = max(n for n in range(1, min(args.workers, len(ids))+1) if len(ids) % n == 0)
            with rollout(command, dict(config, workers=workers, parallel=len(pairs.jobs)), pairs.jobs, pool) as driver:
                while any(driver.remaining):
                    for worker, remaining in enumerate(driver.remaining):
                        if not remaining:
                            continue
                        reply = driver.receive(worker)
                        for result in reply['results']:
                            pairs.complete(result)
                        if reply['batch']:
                            driver.send(worker, pairs.choose(reply['batch'], networks))
            records.extend(pairs.records())
            print(f'Completed {len(records)} pairs', file=sys.stderr, flush=True)
    report = summary(records)
    metadata = dict(config=config, pilot_seed=args.seed, runner_temperature=1, corp_temperatures=[1, args.temperature],
                    hashes=hashes, games=ANCHOR, lane=args.lane, parallel=args.parallel, workers=args.workers,
                    encoder=spec['encoder'], runtime=args.runtime, torch=str(torch.__version__))
    with args.out.open('x') as f:
        json.dump(dict(metadata=metadata, summary=report, records=records), f, allow_nan=False)
    print(json.dumps(report, allow_nan=False))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    parser.add_argument('--source', type=Path, default=Path('.neural/long-e'))
    parser.add_argument('--lane', required=True, choices=('scratch', 'imitation'))
    parser.add_argument('--deals', default='score-pace-a')
    parser.add_argument('--seed', type=int, default=17)
    parser.add_argument('--temperature', type=float, default=.6, help='Second Corp temperature. Use 1 as a sham.')
    parser.add_argument('--runtime', default='node')
    parser.add_argument('--pairs', type=positive, default=432)
    parser.add_argument('--parallel', type=positive, default=64, help='Simultaneous pairs')
    parser.add_argument('--workers', type=positive, default=2)
    run(parser.parse_args())
