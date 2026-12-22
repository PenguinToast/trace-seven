"""E1278. Verify the selected Runner gradient horizon after the ordinary referee.

Re-use the E1259 two-pass marker checks, replacing only its internal cut
count. Public round changes remain a diagnostic for both assignments.
"""
from contextlib import ExitStack, contextmanager
from pathlib import Path
import re
from unittest.mock import patch

from circuit_gate import _adapt
import stitch_gate
from stitch_gate import assignment
from stock_gate import require


JOBS = ('unroll-a', 'unroll-b')
COUNTS = ('games', 'main', 'rounds', 'same16', 'same64', 'pairs', 'pair16', 'pair64')
_verify = _adapt(stitch_gate.verify, "p['round' if enabled else 'short']", "(0 if enabled else p['short'])")


def verify(proof, device, i, smoke, *, slot, log):
    require(type(proof) is dict and 'reach' in proof, 'Missing unroll reach evidence')
    base = proof.copy()
    counts = base.pop('reach')
    _verify(base, device, i, smoke, slot=slot, log=log)
    p = base['passes'][0]
    require(type(counts) is dict and set(counts) == {*COUNTS, 'sha256'}
            and all(type(counts[k]) is int and counts[k] >= 0 for k in COUNTS)
            and type(counts['sha256']) is str and re.fullmatch('[a-f0-9]{64}', counts['sha256'])
            and counts['games'] == (2 if smoke else 430)
            and 2 * counts['rounds'] <= counts['main'] <= min(log[-4]['decisions'], 16 * p['runner'])
            and counts['pairs'] <= counts['rounds']
            and counts['same16'] <= counts['same64'] <= counts['rounds']
            and counts['pair16'] <= min(counts['same16'], counts['pair64'])
            and counts['pair64'] <= min(counts['same64'], counts['pairs'], p['round'])
            and counts['same64'] - counts['same16'] <= p['joins']
            and counts['pair64'] - counts['pair16'] <= 2 * p['joins'],
            'Inconsistent Runner reach evidence')


@contextmanager
def install(folder, slot, queue, device):
    import duplex_worker
    import unroll_memory as memory
    enabled = assignment(device, slot)
    info = queue.read(folder/'run.json')
    smoke = info['smoke']
    lane = Path(info['commands'][slot][1])
    cursor = info['starts'][slot]
    require(lane.name == f'lane{slot}' and lane.parent.name == JOBS[device]
            and type(smoke) is bool and type(cursor) is int and 0 <= cursor <= info['rounds']
            and info['rounds'] == (4 if smoke else 40), 'Wrong unroll worker')
    create, publish = duplex_worker._Gate, queue.receipt
    pending = None

    def attach(*args, **kwargs):
        gate = create(*args, **kwargs)
        import stream_epoch
        prepare = stream_epoch.prepare

        def checked(args, sequences, spec, teacher_free, shared):
            nonlocal pending
            require(pending is None and gate.index == 2 * cursor + slot and teacher_free is shared is True
                    and len(sequences) == (4 if smoke else 864) and args.epochs == 2 and args.lr == 3e-6
                    and args.output == lane and args.device == ('cpu' if smoke else 'cuda'),
                    'Wrong unroll staging boundary')
            cache, ordered = prepare(args, sequences, spec, teacher_free, shared)
            require(gate.step == 3 and ordered.plan.layout.cache is cache
                    and cache.targets.device.type == args.device, 'Unexpected unroll cache')
            layout = memory.Layout(cache, sequences, enabled)
            pending = dict(device=device, slot=slot, iteration=cursor, enabled=enabled,
                           blocks=len(layout.blocks), population=layout.population, reach=layout.reach, passes=[])
            return cache, memory.Passes(ordered, layout, pending)

        hooks.enter_context(patch.object(stream_epoch, 'prepare', checked))
        return gate

    def receipt(path, row):
        nonlocal pending, cursor
        require(path == lane/f'{cursor:04d}.ready.json' and not {'unroll', 'stitch'} & row.keys()
                and pending is not None, 'Missing or repeated unroll marker')
        log = row['log']
        proof = dict(pending, **{k: log[-4][k] for k in ('rollout_sha256', 'behavior_sha256')})
        verify(proof, device, cursor, smoke, slot=slot, log=log)
        publish(path, dict(row, unroll=proof))
        pending = None
        cursor += 1

    with ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach), patch.object(queue, 'receipt', receipt):
        yield
        require(pending is None and cursor == info['rounds'], 'Unpublished unroll pass')
