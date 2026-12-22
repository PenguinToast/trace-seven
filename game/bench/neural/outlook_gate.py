"""E1351. Apply one fixed two-round label per Runner turn after verification."""
from contextlib import ExitStack, contextmanager
from pathlib import Path
import re
from unittest.mock import patch

from stock_gate import require


JOBS = ('outlook-a', 'outlook-b')
FIELDS = {'device', 'slot', 'iteration', 'enabled', 'games', 'blocks', 'roots', 'terminals', 'changed',
          'live_sha256', 'blend_sha256', 'applied_sha256', 'rollout_sha256', 'behavior_sha256', 'passes'}


def assignment(device, slot):
    require(type(device) is type(slot) is int and device in (0, 1) and slot in (0, 1), 'Unknown Outlook arm')
    return device != slot


def verify(proof, device, i, smoke, *, slot, log):
    enabled = assignment(device, slot)
    require(type(smoke) is bool and type(i) is int and 0 <= i < (4 if smoke else 40)
            and type(proof) is dict and set(proof) == FIELDS and len(log) >= 4
            and all(type(proof[k]) is int for k in ('device', 'slot', 'iteration', 'games', 'blocks',
                                                    'roots', 'terminals', 'changed'))
            and (proof['device'], proof['slot'], proof['iteration']) == (device, slot, i)
            and proof['enabled'] is enabled, 'Wrong Outlook assignment')
    update, timer = log[-4], log[-1]
    require(proof['games'] == update['games'] == (2 if smoke else 432)
            and update['iteration'] == i and update['teacher_free'] is True
            and proof['blocks'] == timer['shared']['blocks'] > 0 and timer['effective_lr'] == 3e-6
            and timer['shared']['device'] == ('cpu' if smoke else 'cuda')
            and all(p['ppo']['choices'] == update['decisions'] > 0
                    and p['ppo']['padding']['steps']['allocated'] == 16*proof['blocks'] for p in log[-3:-1])
            and 0 < proof['terminals'] <= min(2*proof['games'], proof['roots'])
            and 0 <= proof['changed'] <= proof['roots'] <= update['decisions'],
            'Wrong Outlook coverage')
    require(type(proof['passes']) is list and len(proof['passes']) == 2
            and all(type(h) is str and re.fullmatch('[0-9a-f]{64}', h)
                    for h in [*proof['passes'], *(proof[k] for k in FIELDS if k.endswith('_sha256'))])
            and all(proof[k] == update[k] for k in ('rollout_sha256', 'behavior_sha256'))
            and proof['live_sha256'] != proof['blend_sha256']
            and proof['applied_sha256'] == proof['blend_sha256' if enabled else 'live_sha256']
            and (proof['changed'] > 0) == enabled, 'Wrong Outlook labels or passes')


@contextmanager
def install(folder, slot, queue, device):
    import duplex_worker
    import outlook_credit
    enabled = assignment(device, slot)
    info = queue.read(folder/'run.json')
    smoke = info['smoke']
    lane = Path(info['commands'][slot][1])
    cursor = info['starts'][slot]
    require(lane.name == f'lane{slot}' and lane.parent.name == JOBS[device]
            and type(smoke) is bool and type(cursor) is int and 0 <= cursor <= info['rounds']
            and info['rounds'] == (4 if smoke else 40), 'Wrong Outlook worker')
    create, publish = duplex_worker._Gate, queue.receipt
    pending = None

    def attach(*args, **kwargs):
        gate = create(*args, **kwargs)
        import stream_epoch
        prepare = stream_epoch.prepare

        def checked(args, sequences, spec, teacher_free, shared):
            nonlocal pending
            require(pending is None and gate.index == 2*cursor+slot and teacher_free is shared is True
                    and len(sequences) == (4 if smoke else 864) and args.epochs == 2 and args.lr == 3e-6
                    and args.output == lane and args.device == ('cpu' if smoke else 'cuda'),
                    'Wrong Outlook staging boundary')
            cache, ordered = prepare(args, sequences, spec, teacher_free, shared)
            require(gate.step == 3 and 'verified' in gate.windows[gate.index]
                    and ordered.plan.layout.cache is cache and cache.sequences is sequences
                    and cache.length == 16 and cache.targets.device.type == args.device,
                    'Unverified Outlook history')
            pending = dict(device=device, slot=slot, iteration=cursor, enabled=enabled,
                           blocks=len(cache.index), passes=[], **outlook_credit.labels(cache, enabled))
            return cache, outlook_credit.Passes(ordered, cache, pending)

        hooks.enter_context(patch.object(stream_epoch, 'prepare', checked))
        return gate

    def receipt(path, row):
        nonlocal pending, cursor
        require(path == lane/f'{cursor:04d}.ready.json' and not {'outlook', 'stitch', 'unroll'} & row.keys()
                and pending is not None, 'Missing or repeated Outlook marker')
        log = row['log']
        proof = dict(pending, **{k: log[-4][k] for k in ('rollout_sha256', 'behavior_sha256')})
        verify(proof, device, cursor, smoke, slot=slot, log=log)
        publish(path, dict(row, outlook=proof))
        pending = None
        cursor += 1

    with ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach), patch.object(queue, 'receipt', receipt):
        yield
        require(pending is None and cursor == info['rounds'], 'Unpublished Outlook pass')
