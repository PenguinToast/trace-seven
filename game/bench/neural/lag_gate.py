"""E1165. Delay the Runner's first actor bootstrap by one voluntary decision.

Only the staged actor column can change. Keep the learner's ordinary rollout
and behavior digests, the critic, the Corp and all forced choices intact.
Receipt verification on the operator does not require NumPy or PyTorch.
"""
from contextlib import ExitStack, contextmanager
from hashlib import sha256
from pathlib import Path
import re
from unittest.mock import patch

from stock_gate import require


JOBS = ('lag-a', 'lag-b')


def assignment(device, slot):
    require(type(device) is type(slot) is int and device in (0, 1) and slot in (0, 1),
            'Wrong lag assignment')
    return device != slot


def summary(counts, enabled):
    """One voluntary count per Runner. The last choice already targets the result."""
    require(type(enabled) is bool and type(counts) is list and counts
            and all(type(n) is int and 0 <= n <= 24000 for n in counts)
            and max(counts) > 0, 'Invalid voluntary counts')
    return dict(runner=sum(counts), eligible=sum(max(n-1, 0) for n in counts))


def verify(proof, device, i, smoke, *, slot, log):
    enabled = assignment(device, slot)
    require(type(smoke) is bool and type(i) is int and 0 <= i < (4 if smoke else 40)
            and type(proof) is dict and set(proof) == {
                'device', 'slot', 'iteration', 'enabled', 'counts', 'runner', 'corp', 'eligible',
                'changed', 'flips', 'before', 'after', 'passes', 'rollout_sha256', 'behavior_sha256'}
            and proof['enabled'] is enabled, 'Missing or wrong lag proof')
    require(all(type(proof[k]) is int for k in
                ('iteration', 'device', 'slot', 'runner', 'corp', 'eligible', 'changed', 'flips'))
            and (proof['device'], proof['slot'], proof['iteration']) == (device, slot, i),
            'Misplaced lag proof')
    update = log[-4]
    require(type(proof['counts']) is list and len(proof['counts']) == (2 if smoke else 432) == update['games']
            and update['teacher_free'] is True and update['iteration'] == i
            and log[-1]['shared']['device'] == ('cpu' if smoke else 'cuda')
            and log[-1]['effective_lr'] == 3e-6, 'Changed lag course')
    expected = summary(proof['counts'], enabled)
    require(all(proof[k] == n for k, n in expected.items())
            and proof['corp'] > 0 and proof['corp'] + proof['runner'] == update['decisions']
            and all(p['ppo']['choices'] == update['decisions'] for p in log[-3:-1]),
            'Wrong lag population')
    require(all(type(proof[k]) is str and re.fullmatch('[0-9a-f]{64}', proof[k])
                for k in ('before', 'after', 'behavior_sha256', 'rollout_sha256'))
            and all(proof[k] == update[k] for k in ('behavior_sha256', 'rollout_sha256'))
            and (proof['before'] != proof['after']) is enabled
            and 0 <= proof['flips'] <= proof['changed'] <= proof['eligible']
            and (proof['changed'] > 0) is enabled
            and proof['passes'] == [proof['after']]*2, 'Wrong staged lag targets')


def _digest(targets):
    return sha256(targets.detach().cpu().numpy()).hexdigest()


def _seat(seq, seat, table, apply):
    """Check both ordinary recurrences before accepting the delayed alternative."""
    import numpy as np

    n = len(seq.rows)
    require(n and type(seq.result) is int and seq.result in (-1, 1)
            and seq.behavior is not None and len(seq.behavior) == n
            and all(isinstance(a, np.ndarray) and a.shape == (n,) and a.dtype == np.float32
                    for a in (seq.advantages, seq.returns)), 'Incomplete lag trajectory')
    header = np.asarray([r[:5] for r in seq.rows])
    require(header.shape == (n, 5) and header.dtype.kind in 'iu' and (header[:, 4] == seat).all()
            and (header[:, 2] >= 0).all() and (header[:, 2] < header[:, 1]).all()
            and not header[:-1, 3].any() and header[-1, 3] == seq.result, 'Wrong seat or outcome')
    active = (header[:, 1] > 1).tolist()
    result = seq.result
    actor = critic = following = result
    returns, advantages, delayed = [0.]*n, [0.]*n, [0.]*n
    # Match the ordinary learner's Python float recursion. Reading A[t+1]
    # from the stored FP32 array would round it before calculating A'[t].
    for j in range(n-1, -1, -1):
        old = seq.behavior[j][1]
        if type(old) is not float or not -1 <= old <= 1:
            raise ValueError('Invalid pre-action value')
        returns[j] = critic
        delta = actor-old
        advantages[j] = delayed[j] = delta
        if active[j]:
            delayed[j] = following-old
            following = actor
            actor = old + .8*delta
            critic = old + .95*(critic-old)
    require(np.array_equal(np.asarray(advantages, np.float32), seq.advantages)
            and np.array_equal(np.asarray(returns, np.float32), seq.returns)
            and np.array_equal(table[:, 0], seq.returns) and (table[:, 1] == 1.).all()
            and np.array_equal(table[:, 2], np.asarray([b[0] for b in seq.behavior], np.float32))
            and np.array_equal(table[:, 3], seq.advantages), 'Wrong ordinary credit or cache')
    count = active.count(True)
    if not apply:
        return count, 0, 0
    new = np.asarray(delayed, np.float32)
    base = seq.advantages
    changed = new != base
    flips = ((new > 0) & (base < 0)) | ((new < 0) & (base > 0))
    table[changed, 3] = new[changed]  # Retain the sign of every unchanged zero.
    return count, int(changed.sum()), int(flips.sum())


def stage(cache, sequences, enabled):
    """Validate the full update on a private copy before touching the resident table."""
    import torch

    targets = cache.targets
    require(type(enabled) is bool and cache.sequences is sequences and len(sequences) % 2 == 0
            and targets.is_contiguous() and targets.dtype == torch.float32 and not targets.requires_grad
            and targets.shape == (sum(len(s.rows) for s in sequences), 4), 'Unexpected PPO cache')
    table = targets.detach().cpu().numpy().copy()
    before = sha256(table).hexdigest()
    counts = []
    pos = corp = changed = flips = 0
    for index, seq in enumerate(sequences):
        n = len(seq.rows)
        seat = index % 2
        count, delta, reversed_signs = _seat(seq, seat, table[pos:pos+n], enabled and seat == 1)
        if seat == 0:
            corp += count
        else:
            require(sequences[index-1].result == -seq.result, 'Inconsistent game result')
            counts.append(count)
            changed += delta
            flips += reversed_signs
        pos += n
    totals = summary(counts, enabled)
    if enabled:
        targets[:, 3].copy_(torch.from_numpy(table[:, 3]))
    after = _digest(targets)
    require(after == sha256(table).hexdigest(), 'Failed to stage lag targets')
    return dict(enabled=enabled, counts=counts, corp=corp, changed=changed, flips=flips,
                before=before, after=after, passes=[], **totals)


class _Passes:
    """The frozen plan validates batch and graph coverage. Bind its cache to both passes."""
    def __init__(self, ordered, cache, proof):
        self.ordered, self.cache, self.proof = ordered, cache, proof
        self.targets = cache.targets

    def run(self, *args, resident, **kwargs):
        require(len(self.proof['passes']) < 2 and resident is self.cache is self.ordered.plan.layout.cache
                and self.targets is resident.targets and _digest(self.targets) == self.proof['after'],
                'Lag cache changed before PPO')
        result = self.ordered.run(*args, resident=resident, **kwargs)
        digest = _digest(self.targets)
        require(self.targets is resident.targets and resident is self.ordered.plan.layout.cache
                and digest == self.proof['after'],
                'Lag cache changed during PPO')
        self.proof['passes'].append(digest)
        return result

    def finish(self):
        require(self.proof['passes'] == [self.proof['after']]*2, 'Incomplete lag epochs')
        return self.ordered.finish()


@contextmanager
def install(folder, slot, queue, device):
    """Install inside the ordinary duplex gate so it verifies the tagged receipt on publish."""
    import duplex_worker
    enabled = assignment(device, slot)
    info = queue.read(folder/'run.json')
    smoke = info['smoke']
    lane = Path(info['commands'][slot][1])
    cursor = info['starts'][slot]
    require(lane.name == f'lane{slot}' and lane.parent.name == JOBS[device]
            and type(smoke) is bool and type(cursor) is int and 0 <= cursor <= info['rounds']
            and info['rounds'] == (4 if smoke else 40), 'Wrong lag worker')
    create, publish = duplex_worker._Gate, queue.receipt
    pending = None

    def attach(*args, **kwargs):
        gate = create(*args, **kwargs)
        # Import only after the child selected the sealed E859 learner and
        # installed the post-verification staging barrier on prepare.
        import stream_epoch
        prepare = stream_epoch.prepare

        def checked(args, sequences, spec, teacher_free, shared):
            nonlocal pending
            require(pending is None and gate.index == 2*cursor+slot and teacher_free is shared is True
                    and len(sequences) == (4 if smoke else 864) and args.epochs == 2 and args.lr == 3e-6
                    and args.output == lane and args.device == ('cpu' if smoke else 'cuda'),
                    'Wrong lag staging boundary')
            cache, ordered = prepare(args, sequences, spec, teacher_free, shared)
            require(gate.step == 3 and ordered.plan.layout.cache is cache
                    and cache.targets.device.type == args.device, 'Wrong lag learner cache')
            pending = dict(device=device, slot=slot, iteration=cursor, **stage(cache, sequences, enabled))
            return cache, _Passes(ordered, cache, pending)

        hooks.enter_context(patch.object(stream_epoch, 'prepare', checked))
        return gate

    def receipt(path, row):
        nonlocal pending, cursor
        require(path == lane/f'{cursor:04d}.ready.json' and 'lag' not in row and pending is not None,
                'Missing or repeated lag marker')
        log = row['log']
        proof = dict(pending, **{k: log[-4][k] for k in ('rollout_sha256', 'behavior_sha256')})
        verify(proof, device, cursor, smoke, slot=slot, log=log)
        publish(path, dict(row, lag=proof))
        pending = None
        cursor += 1

    with ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach), patch.object(queue, 'receipt', receipt):
        yield
        require(pending is None and cursor == info['rounds'], 'Unpublished lag targets')
