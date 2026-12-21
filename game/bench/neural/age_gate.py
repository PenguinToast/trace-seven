"""E1115. Adjust only the final staged Runner actor advantages.

The ordinary, verified behavior and credit are already hashed before
stream_epoch.prepare. Both eager and captured PPO read the same resident
target table. The operator can check receipts without importing torch.
"""
from contextlib import ExitStack, contextmanager
from hashlib import sha256
from math import fsum, isclose, sqrt
from pathlib import Path
import re
from unittest.mock import patch

from stock_gate import require


SCALE = 1.4269149573503586  # E1111 pooled fit-only calibration, never refit on pilot rows.
JOBS = ('age-a', 'age-b')


def assignment(device, slot):
    require(type(device) is type(slot) is int and device in (0, 1) and slot in (0, 1),
            'Wrong age assignment')
    return device != slot


def _weights(length):
    return [SCALE/sqrt(1+t/128) for t in range(length)]


def summary(counts, enabled):
    """One Runner choice clock per game. Counts allow an independent mass check."""
    require(counts and all(type(n) is int and 0 <= n <= 24000 for n in counts)
            and max(counts) > 0, 'Invalid voluntary counts')
    weights = _weights(max(counts)) if enabled else [1.]*max(counts)
    # Prefix totals keep the operator's repeated resume checks small.
    mass, squared = [0.], [0.]
    for w in weights:
        mass.append(mass[-1]+w)
        squared.append(squared[-1]+w*w)
    return dict(runner=sum(counts), late=sum(max(0, n-256) for n in counts),
                mass=fsum(mass[n] for n in counts), squared=fsum(squared[n] for n in counts))


def verify(proof, device, i, smoke, *, slot, log):
    enabled = assignment(device, slot)
    require(type(smoke) is bool and type(i) is int and 0 <= i < (4 if smoke else 40)
            and type(proof) is dict and set(proof) == {
                'device', 'slot', 'iteration', 'enabled', 'counts', 'runner', 'corp', 'late',
                'mass', 'squared', 'changed', 'before', 'after', 'passes', 'rollout_sha256',
                'behavior_sha256'} and proof['enabled'] is enabled, 'Missing or wrong age proof')
    require(all(type(proof[k]) is int for k in ('iteration', 'device', 'slot', 'runner', 'corp', 'late', 'changed'))
            and (proof['device'], proof['slot'], proof['iteration']) == (device, slot, i),
            'Misplaced age proof')
    games = 2 if smoke else 432
    update = log[-4]
    require(type(proof['counts']) is list and len(proof['counts']) == games == update['games']
            and update['teacher_free'] is True and update['iteration'] == i
            and log[-1]['shared']['device'] == ('cpu' if smoke else 'cuda')
            and log[-1]['effective_lr'] == 3e-6, 'Changed age course')
    expected = summary(proof['counts'], enabled)
    require(proof['runner'] == expected['runner'] and proof['late'] == expected['late']
            and all(type(proof[k]) is float and isclose(proof[k], expected[k], rel_tol=1e-12)
                    for k in ('mass', 'squared'))
            and proof['corp'] > 0 and proof['corp'] + proof['runner'] == update['decisions']
            and all(p['ppo']['choices'] == update['decisions'] for p in log[-3:-1]),
            'Wrong age population')
    require(all(type(proof[k]) is str and re.fullmatch('[0-9a-f]{64}', proof[k])
                for k in ('before', 'after', 'behavior_sha256', 'rollout_sha256'))
            and all(proof[k] == update[k] for k in ('behavior_sha256', 'rollout_sha256'))
            and (proof['before'] != proof['after']) is enabled
            and (0 < proof['changed'] <= proof['runner'] if enabled else proof['changed'] == 0)
            and proof['passes'] == [proof['after']]*2, 'Wrong staged age targets')


def _digest(targets):
    return sha256(targets.detach().cpu().numpy()).hexdigest()


def stage(cache, sequences, enabled):
    """Keep host sequences intact and write one column of the actual PPO cache once."""
    import numpy as np
    import torch

    targets = cache.targets
    require(cache.sequences is sequences and len(sequences) % 2 == 0 and targets.is_contiguous()
            and targets.dtype == torch.float32 and not targets.requires_grad
            and targets.shape == (sum(len(s.rows) for s in sequences), 4), 'Unexpected PPO cache')
    table = targets.detach().cpu().numpy().copy()
    before = sha256(table).hexdigest()
    counts = []
    pos = corp = changed = 0
    weights = np.asarray(_weights(max(len(s.rows) for s in sequences[1::2])))
    for index, seq in enumerate(sequences):
        n = len(seq.rows)
        seat = index % 2
        require(n and all(r[4] == seat and r[1] > 0 for r in seq.rows)
                and np.array_equal(table[pos:pos+n, 3], seq.advantages), 'Wrong seat or credit')
        active = np.fromiter((r[1] > 1 for r in seq.rows), bool, n)
        count = int(active.sum())
        if seat == 0:
            corp += count
        else:
            counts.append(count)
            if enabled:
                # In seat order, the j-th voluntary row has exactly j prior choices,
                # independently of the number and placement of singleton menus.
                actor = table[pos:pos+n, 3]
                actor[active] = actor[active]*weights[:count]
                changed += int(np.count_nonzero(actor != seq.advantages))
        pos += n
    if enabled:
        targets[:, 3].copy_(torch.from_numpy(table[:, 3]))
    after = _digest(targets)
    require(after == sha256(table).hexdigest(), 'Failed to stage age targets')
    return dict(enabled=enabled, counts=counts, corp=corp, changed=changed, before=before,
                after=after, passes=[], **summary(counts, enabled))


class _Passes:
    """The frozen plan validates batch and graph coverage. Bind its cache to both passes."""
    def __init__(self, ordered, cache, proof):
        self.ordered, self.cache, self.proof = ordered, cache, proof
        self.targets = cache.targets

    def run(self, *args, resident, **kwargs):
        require(len(self.proof['passes']) < 2 and resident is self.cache is self.ordered.plan.layout.cache
                and self.targets is resident.targets and _digest(self.targets) == self.proof['after'],
                'Age cache changed before PPO')
        result = self.ordered.run(*args, resident=resident, **kwargs)
        digest = _digest(self.targets)
        require(self.targets is resident.targets and digest == self.proof['after'],
                'Age cache changed during PPO')
        self.proof['passes'].append(digest)
        return result

    def finish(self):
        require(self.proof['passes'] == [self.proof['after']]*2, 'Incomplete age epochs')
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
            and info['rounds'] == (4 if smoke else 40), 'Wrong age worker')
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
                    'Wrong age staging boundary')
            cache, ordered = prepare(args, sequences, spec, teacher_free, shared)
            require(gate.step == 3 and ordered.plan.layout.cache is cache
                    and cache.targets.device.type == args.device, 'Wrong age learner cache')
            pending = dict(device=device, slot=slot, iteration=cursor, **stage(cache, sequences, enabled))
            return cache, _Passes(ordered, cache, pending)

        hooks.enter_context(patch.object(stream_epoch, 'prepare', checked))
        return gate

    def receipt(path, row):
        nonlocal pending, cursor
        require(path == lane/f'{cursor:04d}.ready.json' and 'age' not in row and pending is not None,
                'Missing or repeated age marker')
        log = row['log']
        proof = dict(pending, **{k: log[-4][k] for k in ('rollout_sha256', 'behavior_sha256')})
        verify(proof, device, cursor, smoke, slot=slot, log=log)
        publish(path, dict(row, age=proof))
        pending = None
        cursor += 1

    with ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach), patch.object(queue, 'receipt', receipt):
        yield
        require(pending is None and cursor == info['rounds'], 'Unpublished age targets')
