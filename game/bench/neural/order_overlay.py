"""E521. Interleave intact, shuffled E428 PPO batches by voluntary seat counts.

Package this file and seat_order.py alongside inject(original_learning).
Set ENABLED explicitly in the native child. No policy or optimizer changes.
"""
from hashlib import sha256
import json
import re
import struct


ORIGINAL = '59d051d132b32e4b7ab4e4f98623aa9a080b1cb3487d23be28a9f06d92aa962c'
ENABLED = None
LENGTH = 16
FULL = 64


def require(ok, message):
    if not ok:
        raise ValueError(message)


def inject(raw):
    """Use the ordinary generator exactly once. Record each completed update."""
    require(sha256(raw).hexdigest() == ORIGINAL, 'Changed E428 learning source')
    text = raw.decode()
    edits = (
        ('    queued = getattr(args, \'queued_ppo\', False)', """    queued = getattr(args, 'queued_ppo', False)
    import order_overlay
    if (not rl or queued or sampler is not None or mode != 'none' or hazard is not None
            or coefficient or optimizer is None or resident is None or resident.sequences is not sequences
            or args.length != 16 or args.batch != 1024 or args.bucket is not True or args.epochs != 2):
        raise ValueError('Expected ordinary E428 PPO passes')
    ordering = order_overlay.Pass(sequences, chunks, order_overlay.ENABLED,
                                  getattr(resident, '_seat_order_epoch', 0))
    chunks = ordering.groups"""),
        ('        if queued:\n            # Keep clipping', """        ordering.observe(chunk)
        if queued:
            # Keep clipping"""),
        ("        result['block_sample'] = sampler.receipt(int(steps), int(count))", """        result['block_sample'] = sampler.receipt(int(steps), int(count))
    result['seat_order'] = ordering.finish(result)
    resident._seat_order_epoch = ordering.epoch + 1"""),
    )
    for old, new in edits:
        require(text.count(old) == 1, 'Missing learning hook')
        text = text.replace(old, new)
    compile(text, 'learning.py', 'exec')
    return text.encode()


def _expected(counts, blocks):
    """Reconstruct the two FIFO streams from the recorded shuffled counts alone."""
    end = blocks // FULL
    runners = sum(r for r, _ in counts[:end])
    total = sum(n for _, n in counts[:end])
    delta = [r*total - n*runners for r, n in counts[:end]]
    active = [i for i in range(end) if counts[i][1]]
    low = iter(i for i in active if delta[i] < 0)
    high = iter(i for i in active if delta[i] >= 0)
    left, right = next(low, None), next(high, None)
    order = list(range(len(counts)))
    debt = 0
    for i in active:
        if right is None or (left is not None and
                (abs(debt+delta[left]), left) < (abs(debt+delta[right]), right)):
            order[i], left = left, next(low, None)
        else:
            order[i], right = right, next(high, None)
        debt += delta[order[i]]
    return order


def _digest(data):
    return sha256(json.dumps(data, separators=(',', ':')).encode()).hexdigest()


def _proof(epoch, games, steps, blocks, membership, counts, used, enabled):
    """Bind ordered group IDs to their original block membership and counts."""
    base = list(range(len(counts)))
    proposed = _expected(counts, blocks)
    require(used == (proposed if enabled else base), 'Wrong executed batch order')
    moved = sum(i != j for i, j in enumerate(proposed))
    require(games == 2 or moved > 0, 'Missing full-rollout order contrast')
    identity = _digest([epoch, games, steps, blocks, membership, counts])
    return dict(epoch=epoch, enabled=enabled, blocks=blocks, batches=len(counts), steps=steps,
                choices=sum(n for _, n in counts), runner=sum(r for r, _ in counts), moved=moved,
                membership_sha256=membership, counts=counts, baseline_sha256=_digest([identity, base]),
                interleaved_sha256=_digest([identity, proposed]), used_sha256=_digest([identity, used]))


class Pass:
    """One complete pass. Group addresses are transient. Logs use stable sequence ordinals."""
    def __init__(self, sequences, chunks, enabled, epoch):
        from seat_order import reorder

        require(type(enabled) is bool and type(epoch) is int and epoch in (0, 1),
                'Missing arm or wrong epoch')
        self.enabled, self.epoch = enabled, epoch
        self.games = len(sequences)//2
        require(len(sequences) in (4, 864), 'Expected a two-game rehearsal or 432 games')
        index = {id(s): i for i, s in enumerate(sequences)}
        require(len(index) == len(sequences), 'Duplicate seat history')
        remaining = {(i, start) for i, s in enumerate(sequences) for start in range(0, len(s.rows), LENGTH)}
        self.blocks = len(remaining)
        self.steps = sum(len(s.rows) for s in sequences)
        for i in range(0, len(sequences), 2):
            pair = sequences[i:i+2]
            require(all(len(s.rows) for s in pair) and {int(s.rows[0][4]) for s in pair} == {0, 1},
                    'Missing seat history')
        original = list(chunks)
        self.counts, self.used = [], []
        self.slots = {id(g): i for i, g in enumerate(original)}
        self.snapshot = [tuple(g) for g in original]
        membership = sha256()
        for i, group in enumerate(original):
            require(0 < len(group) <= FULL and (len(group) == FULL or i == len(original)-1),
                    'Unexpected batch boundary')
            seats = [0, 0]
            for seq, start in group:
                key = index.get(id(seq)), start
                require(type(start) is int and key in remaining, 'Repeated or foreign block')
                remaining.remove(key)
                membership.update(struct.pack('<II', *key))
                seat = int(seq.rows[0][4])
                for row in seq.rows[start:start+LENGTH]:
                    count = int(row[1])
                    require(int(row[4]) == seat and count > 0, 'Mixed seats or empty menu')
                    seats[seat] += count > 1
            self.counts.append([seats[1], sum(seats)])
        require(not remaining, 'Missing recurrent blocks')
        self.membership = membership.hexdigest()
        proposed = reorder(original.copy(), length=LENGTH, interleave=True)
        require([self._slot(g) for g in proposed] == _expected(self.counts, self.blocks),
                'Unexpected interleaved groups')
        self.groups = proposed if enabled else original

    def _slot(self, group):
        i = self.slots.get(id(group))
        require(i is not None and len(group) == len(self.snapshot[i])
                and all(a is b for a, b in zip(group, self.snapshot[i])), 'Changed batch or block order')
        return i

    def observe(self, group):
        self.used.append(self._slot(group))

    def finish(self, metrics):
        proof = _proof(self.epoch, self.games, self.steps, self.blocks, self.membership,
                       self.counts, self.used, self.enabled)
        require(metrics['choices'] == proof['choices'] and metrics['steps'] == self.steps,
                'Changed PPO decision coverage')
        return proof


def _hash(value):
    return type(value) is str and re.fullmatch('[0-9a-f]{64}', value)


def check(log, enabled, *, games=None):
    """Validate a new or resumed marker. Compare the return value across opening arms."""
    from ordered_learner import verify

    record = verify(log)
    update = log[-4]
    if games is None:
        games = update.get('games')
    require(type(enabled) is bool and type(games) is int and games in (2, 432)
            and update.get('games') == games and update.get('teacher_free') is True
            and _hash(update.get('rollout_sha256')) and _hash(update.get('behavior_sha256'))
            and not {'baseline_behavior_sha256', 'actor_mix', 'runner_trace', 'paired_actor',
                     'robust_actor', 'runner_critic', 'decision_critic', 'uncertainty_gae'} & update.keys()
            and not any('seat_order' in r for r in log), 'Wrong order study rollout')
    proofs = []
    runners = []
    for epoch, row in enumerate(log[-3:-1]):
        metrics = row['ppo']
        info = metrics.get('seat_order')
        require(type(info) is dict and type(info.get('counts')) is list
                and _hash(info.get('membership_sha256')), 'Missing batch order evidence')
        counts = info['counts']
        blocks = metrics['padding']['steps']['allocated']//LENGTH
        require(len(counts) == record['passes'][epoch]['forward'] and blocks >= 2*games
                and all(type(p) is list and len(p) == 2 and all(type(v) is int for v in p)
                        and 0 <= p[0] <= p[1] <= LENGTH*min(FULL, blocks-i*FULL)
                        for i, p in enumerate(counts)), 'Invalid batch counts')
        used = _expected(counts, blocks) if enabled else list(range(len(counts)))
        expected = _proof(epoch, games, metrics['steps'], blocks, info['membership_sha256'], counts, used, enabled)
        require(expected == info and all(type(info[k]) is type(v) for k, v in expected.items())
                and info['choices'] == metrics['choices'], 'Wrong or incomplete batch order evidence')
        proofs.append((info['baseline_sha256'], info['interleaved_sha256']))
        runners.append(info['runner'])
    require(runners[0] == runners[1], 'Changed Runner choice coverage')
    return update['rollout_sha256'], update['behavior_sha256'], tuple(proofs)
