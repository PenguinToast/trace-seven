"""E778. Bundle a forced observation with its successor on archived E769 tails.

From game/ run tail_pairs.py for CPU-only replay and schedule checks. Never
use the archived move to decide whether a successor is available.
"""
from collections import deque
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
from struct import unpack_from
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
from e769_inputs import EXE, PINS, SIM
from native_dispatch import dispatch

ROOT = Path('.neural/scatter-e769r')
REPORT = 'c1c74907b4844ecc80b81a1fc6e1f14dbd0d919e8982f21cd4f2f247e2636114'
UPDATES = range(20, 24)


def inputs(arm, update):
    """Return the verified tape, pre-update policy and two seeds for actor_speed.trial."""
    require(arm in ('a', 'b') and type(update) is int and update in UPDATES, 'Unknown E778 tape')
    folder = ROOT/'graph'/(arm+'-graph')
    path, weights = folder/f'{update:04d}.json', folder/f'{update-1:04d}.pt'
    report = (ROOT/'trained.json').read_bytes()
    deals = (ROOT/(arm+'.json')).read_bytes()
    require(digest(report) == REPORT and digest(deals) == PINS[arm] and digest(EXE.read_bytes()) == SIM,
            'Changed E769 run, deals or simulator')
    source = json.loads(deals)['rounds'][update]
    spec = dict(source, parallel=384, forced_passes=True, live_ice=True, subroutines=True, captions=True,
                access_links=True, current_links=True, run_history=True, mode='policy', warmup=0)
    learner = json.loads(report)['learners'][arm]
    witness = sha256()
    for i in range(8, 24):
        for suffix in ('audit', 'choices'):
            witness.update(sha256((folder/f'{i:04d}.{suffix}.json').read_bytes()).digest())
    require(spec == json.loads(path.read_bytes()) and spec['games'] == 432
            and witness.hexdigest() == learner['suffix']['audit_and_choices_sha256']
            and digest(weights.read_bytes()) == learner['checkpoints'][update-1],
            'Changed E769 transcript or checkpoint')
    return path, weights, 1201 if arm == 'a' else 1213, spec['seed']


def extract(arm, update):
    from native_replay import replay

    path = inputs(arm, update)[0]
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    cursors = [0]*432
    batches = []

    def observe(batch):
        for item in batch:
            i = item['i']
            item.update(turn=cursors[i], move=choices[i][cursors[i]])
            cursors[i] += 1
        batches.append(batch)

    proof = replay(path, EXE, observe=observe)
    require(proof['complete'] == 432 and not proof['recovered'] and cursors == list(map(len, choices))
            and list(map(len, batches)) == dispatch(cursors, 384), 'Incomplete audit or changed dispatch')
    return batches


def singleton(item):
    return unpack_from('<h', item['row'], 2)[0] == 1


def predecessors(batch):
    """Row producing each same-seat successor's incoming memory, or -1 for the history bank."""
    require(0 < len(batch) <= 384, 'Invalid packet size')
    seen, pred = {}, [-1]*len(batch)
    for j, row in enumerate(batch):
        deal = row['i']
        if deal in seen:
            k = seen[deal]
            first = batch[k]
            require(j == k+1 and row['turn'] == first['turn']+1 and singleton(first)
                    and first['move'] == 0, 'Only a forced row may have one adjacent successor')
            if row['side'] == first['side']:
                pred[j] = k
        else:
            seen[deal] = j
    return pred


def schedule(batches, limit=32):
    """Keep refill order. In the shrinking tail, take at most two rows per live game."""
    require(type(limit) is int and 0 <= limit <= 192 and batches, 'Invalid tail limit or empty replay')
    cut = next((i for i, batch in enumerate(batches) if len(batch) <= limit), len(batches))
    if cut == len(batches):
        return batches
    result = batches[:cut]
    queues = {r['i']: deque() for r in batches[cut]}
    for batch in batches[cut:]:
        for row in batch:
            require(row['i'] in queues, 'Unexpected tail refill')
            queues[row['i']].append(row)
    while queues:
        batch = []
        for q in queues.values():
            first = q.popleft()
            batch.append(first)
            if singleton(first) and q:
                batch.append(q.popleft())
        result.append(batch)
        queues = {i: q for i, q in queues.items() if q}
    return result


def check(batches, candidate):
    """Compare the complete ordered observation and answer stream for every deal."""
    queues = {}
    for batch in batches:
        for item in batch:
            queues.setdefault(item['i'], deque()).append(item)
    for batch in candidate:
        predecessors(batch)
        for item in batch:
            q = queues.get(item['i'])
            require(q and q.popleft() == item, 'Changed, repeated or reordered observation or answer')
    require(queues and not any(queues.values()), 'Missing game or action')


def census(arm, update):
    batches = extract(arm, update)
    candidate = schedule(batches)
    check(batches, candidate)
    return (list(map(len, batches)), list(map(len, candidate)),
            sum(len(b)-len({r['i'] for r in b}) for b in candidate),
            sum(k >= 0 for b in candidate for k in predecessors(b)))


if __name__ == '__main__':
    original, paired, pairs, same = [], [], 0, 0
    for arm in 'ab':
        for update in UPDATES:
            old, new, n, s = census(arm, update)
            original.extend(old)
            paired.extend(new)
            pairs += n
            same += s
    def counts(widths):
        return dict(rows=sum(widths), calls=len(widths), median=median(widths),
                    below64=sum(n < 64 for n in widths), below8=sum(n < 8 for n in widths))
    print(json.dumps(dict(original=counts(original), paired=counts(paired), pairs=pairs, same_seat=same)))
