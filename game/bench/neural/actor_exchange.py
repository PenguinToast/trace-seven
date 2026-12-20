"""E667. Cross over actor implementations on new matched self-play schedules.

Stage with actor_exchange.py NEW --stage. Use --run on one local 4090.
Omit both flags to audit the completed job from CPU.
"""
import argparse
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from delivery_training import Actor
from dual_report import require
import encoder_stretch as study
import matchup_rotation as rotation
import ordered_actor

PINS = dict(a='c0b039e9630d8caef1caf8910b4609fea325cd0826d92d380ab1b90383ba37e8',
            b='9f24dce96a721552346fe800418e76f793d8b05c46484219549d627fa48eb2a1')
SEEDS = dict(a=983, b=991)


def schedule(*, triple=False):
    """New opponents for every ordinary registration, even across the two runs."""
    seen = set()
    work = {}
    for arm in 'ab':
        old = rotation.earlier(arm)
        require(len(old) == 40, 'Wrong parent window')
        previous = [('stretch-e657', study.PINS), ('rotation-e659', rotation.PINS)]
        if triple:
            previous.append(('exchange-e667', PINS))
        for folder, pins in previous:
            data = (Path('.neural')/folder/(arm+'.json')).read_bytes()
            require(sha256(data).hexdigest() == pins[arm], 'Changed prior schedule')
            prior = json.loads(data)
            old.extend(prior['rounds'])
            if folder == 'stretch-e657':
                work[arm] = prior
        seen.update((rotation.deck(c), rotation.deck(r)) for row in old for c, r in row['pairs'])
    start = len(seen)
    rounds = 8 if triple else 12
    for arm, workload in work.items():
        if triple:
            workload['rounds'] = workload['rounds'][:rounds]
        for i, row in enumerate(workload['rounds']):
            require(row['seed'] == f'fresh-657-{arm}/{i}/0', 'Unexpected deal')
            row['seed'] = f'fresh-{676 if triple else 667}-{arm}/{i}/0'
            for _, lo, hi in rotation.POOLS:
                pairs = row['pairs']
                if triple and lo == 0:
                    require(hi == 161 and len({rotation.deck(r) for c, r in pairs[:hi]}) == 133,
                            'Changed Standard field')
                    pairs[:hi] = rotation.rebalance(pairs[:hi], seen)
                pairs[lo:hi] = rotation.match(pairs[lo:hi], seen, int(arm == 'b'))
    require(len(seen)-start == 2*rounds*430, 'Repeated matchup')
    return {k: json.dumps(v, ensure_ascii=False, separators=(',', ':')).encode() for k, v in work.items()}



HALF = study.ROUNDS // 2


def ordered(slot, iteration):
    """Six updates on each actor, with opposite order across learners."""
    require(slot in (0, 1) and 0 <= iteration < study.ROUNDS, 'Unexpected actor slot')
    return (iteration < HALF) == (slot == 0)


class Exchange(Actor):
    """The ordinary path gets its normal graph, without paying for the guard."""

    def __init__(self, args, play, slot):
        super().__init__(args, play)
        self.slot = slot

    def enabled(self):
        return ordered(self.slot, len(self.proofs))

    def __call__(self, settings, jobs, networks, *, graphs, simulator, **kwargs):
        if self.enabled():
            return super().__call__(settings, jobs, networks, graphs=graphs, simulator=simulator, **kwargs)
        if self.session is None:
            self.session = ordered_actor.attach(graphs, self.args, self.teacher_free)
        require(graphs['net'] is self.session and kwargs['packed_rollout']
                and kwargs['sample'] and kwargs['record'], 'Changed ordinary actor')
        return self.play(settings, jobs, networks, graphs={'net': self.session.stock},
                         simulator=simulator, **kwargs)

    def finish(self, resume):
        if self.enabled():
            super().finish(resume)
        else:
            self.finish_stock()
        if len(self.proofs) == HALF:
            self.retire()

    def retire(self):
        # One set of captures plus the resident learner already approaches
        # the actor limit. Release both the active and fallback captures.
        # Keep cumulative counters intact. The saved gate empties the cache.
        import torch
        actor = self.session
        require(not actor.ledger.games and not actor.oom, 'Unfinished actor at exchange')
        torch.cuda.synchronize()
        self.proofs[-1]['retired'] = len(actor.entries)
        actor.fast.entries.clear()
        actor.stock.entries.clear()

    def finish_stock(self):
        actor = self.session
        totals = [actor.fast.replays, actor.stock.replays, actor.fallback]
        delta = [a-b for a, b in zip(totals, actor.previous, strict=True)]
        require(not actor.oom and not actor.ledger.games and delta[0] == 0 and delta[1] > 0
                and delta[2] >= 0, 'Wrong ordinary graph')
        self.proofs.append(dict(stock=True, before=actor.previous, frames=delta))
        actor.previous = totals


def verify(arm, folder):
    proofs = json.loads((folder/'delivery.json').read_bytes())
    log = study.training.records(folder)
    graphs = [r for r in log if 'replays' in r]
    batches = [r for r in log if 'iteration' in r]
    audits = [r for r in log if 'verified' in r]
    timers = [r for r in log if 'epochs_s' in r]
    arenas = [r['arena'] for r in log if 'arena' in r]
    require(len(proofs) == len(graphs) == len(batches) == len(timers) == len(audits) == study.ROUNDS,
            'Incomplete schedule')
    rows, before, index = [], [0]*3, 0
    for i, (p, graph, batch, audit, timer) in enumerate(zip(proofs, graphs, batches, audits, timers, strict=True)):
        enabled = ordered('ab'.index(arm), i)
        require(enabled != p.get('stock', False) and not graph['oom'] and p['before'] == before,
                'Actor or graph history changed')
        if i+1 == HALF:
            require(p['retired'] == graph['graphs'] > 0, 'Incomplete graph retirement')
        else:
            require('retired' not in p, 'Unexpected graph retirement')
        before = [a+b for a, b in zip(before, p['frames'], strict=True)]
        require(sum(before[:2]) == graph['replays'] and before[2] == graph['dynamic'],
                'Incorrect replay count')
        if enabled:
            checked = json.loads((folder/f'{i:04d}.audit.json').read_bytes())['checked']
            require(p['guard_s'] > 0 and p['ordered'][1] > 0
                    and sum(p[k][0] for k in ordered_actor.ROUTES) == sum(r['steps']-r['passes'] for r in checked)
                    and sum(p[k][1] for k in ordered_actor.ROUTES) == batch['decisions'], 'Wrong guarded coverage')
        else:
            require(p['frames'][0] == 0 and p['frames'][1] > 0, 'Unexpected ordered frame')
        # Count the whole rollout including recoveries when present.
        start = index
        while index < len(arenas) and sum(a['batches'] for a in arenas[start:index]) < sum(p['frames']):
            index += 1
        parts = arenas[start:index]
        require(parts and sum(r['batches'] for r in parts) == sum(p['frames']), 'Missing actor frames')
        rows.append(dict(arm=arm, iteration=i, ordered=enabled, choices=batch['decisions'],
                         retries=len(audit['replayed']), audit_s=audit['audit_s'], rollout_s=timer['rollout_s'],
                         **{k: sum(r[k] for r in parts) for k in ('inference_s', 'neural_steps', 'read_s', 'pack_s')}))
    require(index == len(arenas), 'Unassigned actor frames')
    return rows


def aggregate(rows):
    """Exclude the first update on each path only in the warm comparison."""
    require(len(rows) == study.ROUNDS*2 and all(r['ordered'] == ordered('ab'.index(r['arm']), r['iteration'])
            for r in rows) and all({r['arm'] for r in rows if r['iteration'] == i} == {'a', 'b'}
            and sum(r['ordered'] for r in rows if r['iteration'] == i) == 1 for i in range(study.ROUNDS)),
            'Unbalanced actor exposure')
    results = {}
    for key, enabled in [('stock', False), ('ordered', True)]:
        group = [r for r in rows if r['ordered'] == enabled and r['iteration'] not in (0, HALF)]
        sums = {k: sum(row[k] for row in group) for k in group[0] if k not in ('arm', 'iteration', 'ordered')}
        results[key] = dict(sums, updates=len(group), per_million_rows=sums['inference_s']*1e6/sums['neural_steps'],
                            decisions_s=sums['choices']/sums['rollout_s'])
    return results


def device_lock():
    """Own the local device for the entire clock, including child shutdown."""
    return exclusive(Path('.neural/actor-exchange.lock'))


@contextmanager
def exclusive(path):
    """Serialize producers of the same resource. Process exit releases the lock."""
    with path.open('a+b') as lock:
        if os.name == 'nt':
            import msvcrt
            lock.seek(0)
            while True:
                try:
                    msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
                    break
                except PermissionError:
                    time.sleep(3)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX)
        yield


def train(root, *, pair_gradients=False, zero_entropy=False, carry_adam=False):
    with device_lock():
        study.launch(root, root/'graph', tail_release=True, fresh='graph', delivery=True,
                     exchange=True, pair_gradients=pair_gradients, zero_entropy=zero_entropy, carry_adam=carry_adam)


def report(root, *, pair_gradients=False, zero_entropy=False, carry_adam=False):
    study.check_workloads(root, pins=PINS)
    info = json.loads((root/'graph/clock.json').read_bytes())
    require(info['delivery'] is True and info['exchange'] is True
            and sum((carry_adam, zero_entropy, pair_gradients)) <= 1
            and info.get('carry_adam', False) is carry_adam and info.get('zero_entropy', False) is zero_entropy
            and info.get('pair_gradients', False) is pair_gradients, 'Wrong exchange treatment')
    total, details = study.session(root, 'graph', pins=PINS, seeds=SEEDS, zero_entropy=zero_entropy)
    require(all(item[2].get('pair_gradients', False) is pair_gradients
                and item[2].get('carry_adam', False) is carry_adam for item in details.values()),
            'Wrong learner steps')
    rows = [row for arm in 'ab' for row in verify(arm, root/'graph'/(arm+'-graph'))]
    require(sum(r['choices'] for r in rows) == total['decisions'], 'Changed decision coverage')
    return dict(total=total, warm=aggregate(rows), updates=rows)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--stage', action='store_true')
    mode.add_argument('--run', action='store_true')
    args = parser.parse_args()
    root = args.root
    if args.stage:
        data = schedule()
        require({k: sha256(v).hexdigest() for k, v in data.items()} == PINS, 'Changed new schedule')
        root.mkdir()
        for arm, raw in data.items():
            (root/(arm+'.json')).write_bytes(raw)
        study.check_workloads(root, pins=PINS)
    else:
        if args.run:
            train(root)
        print(json.dumps(report(root), allow_nan=False))
