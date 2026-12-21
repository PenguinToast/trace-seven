"""E1174. Cross verified routed primaries inside the ordinary paired learner.

Only the CUDA child imports the pinned actor. No changes to the independent
verifier, recovered games, credit, PPO, sampler, or committed upload receipt.
"""
from contextlib import contextmanager, nullcontext
import os
from pathlib import Path
import re
import sys
from unittest.mock import patch

import stock_gate
from stock_gate import enabled as blocks, require


JOBS = ('route-a', 'route-b')
LIBRARY = Path('.neural/libactor_route.so')
PIN = '4a693f4581cfe3b5902aeb84fd3510b3a797d9add22910a38bdc661decde4845'
COUNTERS = {'calls', 'rows', 'bytes', 'captures', 'checked', 'dense_rows', 'dense_calls', 'route_ns'}
# E1178. Keep the two largest buckets. Smaller live frames retain their
# original graph and need neither CPU routing nor a second private graph pool.
SHAPES = {(384, 160, 32), (384, 192, 64)}
MIN_ROWS = 257
MEMORY = {'total', 'start', 'end', 'peak_reserved', 'peak_allocated', 'captures'}


@contextmanager
def large_frames(router):
    original = router.route

    def select(owner, body, rows):
        return original(owner, body, rows) if len(rows) >= MIN_ROWS else None

    with patch.object(router, 'route', select):
        yield


def _memory(record, captures):
    require(type(record) is dict and set(record) == MEMORY and _counts(record, MEMORY-{'captures'})
            and type(record['captures']) is list and len(record['captures']) == captures,
            'Missing route memory counters')
    values = [record['start'], record['end'], record['peak_allocated'], *record['captures']]
    require(all(type(n) is int and 0 < n <= record['peak_reserved'] for n in values)
            and record['peak_reserved'] <= .26*record['total'] <= .26*(24 << 30),
            'Lost route actor memory headroom')


def enabled(device, i):
    later = blocks(device, i)  # Retain the original binding while stock_gate.enabled is patched.
    return i < 2 or (bool(device ^ (i % 2)) if i < 8 else later)


def checked(device, i, start):
    """First two routed updates in this process, even on a dense-block restart."""
    require(type(start) is int and 0 <= start <= i, 'Invalid routing start')
    return enabled(device, i) and sum(enabled(device, k) for k in range(start, i)) < 2


def _timed(i, start, dense_captures, stats):
    return i >= 8 and start == 0 and not dense_captures and (stats is None or not stats['checked'])


def _counts(row, fields):
    return type(row) is dict and all(type(row[k]) is int and row[k] >= 0 for k in fields)


def _stats(stats, full, raw):
    require(type(stats) is dict and set(stats) == COUNTERS | {'shapes'} and _counts(stats, COUNTERS)
            and type(stats['shapes']) is dict and stats['shapes'] and stats['route_ns'] > 0,
            'Missing route counters')
    calls = rows = captures = size = 0
    for key, part in stats['shapes'].items():
        require(type(key) is str and re.fullmatch(r'[1-9]\d{1,2}x(160x32|192x64)', key)
                and type(part) is dict and set(part) == {'calls', 'rows', 'cold'}
                and _counts(part, part) and part['calls'] > 0, 'Invalid routed shape')
        n, b, a = map(int, key.split('x'))
        require((n, b, a) in SHAPES, 'Unknown routed bucket')
        cold = part['cold']  # Number of live rows at first capture, zero for all-warm.
        warm = part['calls'] - int(cold > 0)
        lower = MIN_ROWS
        require((cold == 0 or lower <= cold <= n) and
                warm*lower <= part['rows']-cold <= warm*n, 'Wrong cold or warm row coverage')
        calls += part['calls']
        rows += part['rows']
        captures += int(cold > 0)
        # One int32 per dense slot plus three per quarter-size representative.
        size += part['calls'] * n * b * 7
    require((calls, rows, captures, size) == tuple(stats[k] for k in ('calls', 'rows', 'captures', 'bytes'))
            and stats['checked'] == (calls if full else captures)
            and calls + stats['dense_calls'] == raw['frames'] and stats['dense_calls'] > 0
            and rows + stats['dense_rows'] == raw['rows'] and rows <= raw['indexed']
            and stats['dense_calls'] <= stats['dense_rows'] <= 384*stats['dense_calls'],
            'Wrong routed call, check or byte count')


def verify(proof, device, i, smoke, *, slot, log, upload):
    """The enclosing gate separately validates the stock upload, referee and both passes."""
    require(type(device) is int and device in (0, 1) and type(slot) is int and slot in (0, 1)
            and type(smoke) is bool and type(i) is int and 0 <= i < (4 if smoke else 40)
            and type(proof) is dict and set(proof) == {
                'job', 'lane', 'device', 'slot', 'iteration', 'start', 'seed', 'enabled', 'checked', 'timed',
                'router', 'dense_captures', 'unindexed_bytes', 'stats', 'memory', 'rollout_sha256', 'behavior_sha256'}
            and _counts(proof, ('device', 'slot', 'iteration', 'start', 'seed', 'dense_captures', 'unindexed_bytes'))
            and proof['start'] <= i, 'Malformed route receipt')
    job, lane, start = JOBS[device], f'lane{slot}', proof['start']
    active = not smoke and enabled(device, i)
    full = active and checked(device, i, start)
    update, timer = log[-4], log[-1]
    require((proof['device'], proof['slot'], proof['iteration']) == (device, slot, i)
            and (proof['job'], proof['lane']) == (job, lane)
            and (upload['job'], upload['lane'], upload['iteration']) == (job, lane, i)
            and upload['indexed'] is (not smoke) and proof['enabled'] is active and proof['checked'] is full
            and proof['router'] == (PIN if active else None)
            and timer['warm_rate']['seed'] == proof['seed']
            and timer['shared']['device'] == ('cpu' if smoke else 'cuda')
            and update['iteration'] == i and update['teacher_free'] is True
            and update['games'] == (2 if smoke else 432)
            and all(row['ppo']['choices'] == update['decisions'] for row in log[-3:-1])
            and all(type(proof[k]) is str and re.fullmatch('[0-9a-f]{64}', proof[k])
                    and proof[k] == update[k] for k in ('rollout_sha256', 'behavior_sha256')),
            'Misassigned or unverified routing receipt')
    raw, stats = upload['primary'], proof['stats']
    if active:
        _stats(stats, full, raw)
    else:
        require(stats is None, 'Routed a dense control')
    if smoke:
        require(raw is None and proof['memory'] is None and not proof['dense_captures'] and not proof['unindexed_bytes'],
                'Routed a CPU rehearsal')
    else:
        _memory(proof['memory'], stats['captures'] if active else 0)
        total = raw['indexed_bytes'] + proof['unindexed_bytes'] + (stats['bytes'] if active else 0)
        require(total == raw['upload_bytes'] == upload['arena']['upload_bytes']
                and 0 <= proof['dense_captures'] <= raw['cold']
                and bool(proof['dense_captures']) == bool(raw['cold'])
                and bool(proof['unindexed_bytes']) == bool(raw['cold'] + raw['dynamic']),
                'Unaccounted actor transfers or captures')
    require(proof['timed'] is _timed(i, start, proof['dense_captures'], stats), 'Unqualified warm timing')


def verify_series(proofs, device, slot, *, smoke=False):
    """After verify(), check a complete lane or its contiguous committed prefix."""
    require(len(proofs) <= (4 if smoke else 40), 'Too many route updates')
    start, known = None, set()
    for i, p in enumerate(proofs):
        require((p['device'], p['slot'], p['iteration']) == (device, slot, i), 'Reordered route history')
        if p['start'] != start:
            require(p['start'] == i, 'Invalid restart boundary')
            start, known = i, set()
        if p['stats'] is not None:
            for key, part in p['stats']['shapes'].items():
                require(bool(part['cold']) == (key not in known), 'Unverified first capture or recapture')
                known.add(key)


def _tensors(values):
    return tuple((id(t), t.data_ptr(), t.device, t.dtype, t.shape, t.stride()) for t in values)


class _Binding:
    """Graphs can survive in-place PPO, never replacement parameters or storage."""
    def __init__(self):
        self.binding = None
        self.captures = {}

    def check(self, net, graphs):
        require(graphs.net is net and graphs.compact and graphs.bf16 and not graphs.lean and not graphs.oom,
                'Unexpected rollout graph or OOM')
        binding = (id(net), id(graphs), _tensors(net.parameters()), _tensors(net.buffers()))
        current = {k: (id(static), id(program), _tensors(static), _tensors(output))
                   for k, (static, program, output) in graphs.entries.items()}
        for k, actor in getattr(graphs, '_routes', {}).items():
            require(actor.net is net and actor.static is graphs.entries[k][0] and actor.capture is not None,
                    'Replaced routed buffers')
            current['route', k] = (id(actor), id(actor.capture[1]), _tensors(actor.maps), _tensors(actor.capture[2]))
        if self.binding is None:
            require(not current, 'Expected a fresh actor after process start')
        else:
            require(binding == self.binding and self.captures.items() <= current.items(), 'Rebound captured policy')
        self.binding, self.captures = binding, current


@contextmanager
def _observe(route, graphs, active, full):
    """Check a newly captured graph before the actor can publish its first recurrent state."""
    stock = route.stock
    replay, consume = route._Capture.replay, stock.Primary.consume
    owner, checked_cold = None, 0
    shape = {}
    # The sealed worker resets peaks at the start of each iteration. Read
    # them before credit and PPO without disturbing its existing counters.
    cuda = route.torch.cuda
    memory = dict(total=cuda.get_device_properties(0).total_memory, start=cuda.memory_reserved(), captures=[])
    counts = dict(dense_captures=0, unindexed_bytes=0, stats=None, memory=memory)

    def frame(primary, batch):
        nonlocal owner
        n, b, a = consume(primary, batch)
        owner = primary
        key = stock.bucket(n, b, a, compact=True)
        if key not in graphs.entries:
            # Native Forward._pack uses four int16 words per history address.
            counts['unindexed_bytes'] += 2*n*(4+48+32*b+36*a)
            counts['dense_captures'] += int(key is not None)
        return n, b, a

    def run(actor):
        nonlocal checked_cold
        key = owner.index.route[0]
        static, dense, reference = graphs.entries[key]
        n = owner.actor.shape[0]
        require(graphs._routes[key] is actor and actor.static is static
                and key in SHAPES and MIN_ROWS <= n <= key[0], 'Wrong routed replay')
        cold = actor.capture is None
        part = shape.setdefault('x'.join(map(str, key)), dict(calls=0, rows=0, cold=0))
        if cold:
            require(not part['calls'], 'Repeated capture')
            part['cold'] = n
        result = replay(actor)
        if cold:
            memory['captures'].append(cuda.memory_reserved())
        if cold and not full:
            dense.replay()
            route._check(reference, result, static[2], n)
            checked_cold += 1
        part['calls'] += 1
        part['rows'] += n
        return result

    before = len(graphs.entries)
    mode = route.install(LIBRARY, verify=full) if active else nullcontext()
    limit = large_frames(route.Router) if active else nullcontext()
    with limit, mode as stats, patch.object(stock.Primary, 'consume', frame), patch.object(route._Capture, 'replay', run):
        yield counts
    memory.update(end=cuda.memory_reserved(), peak_reserved=cuda.max_memory_reserved(),
                  peak_allocated=cuda.max_memory_allocated())
    require(owner is not None and len(graphs.entries)-before == counts['dense_captures'],
            'Lost dense graph or allocation failure')
    if active:
        counts['stats'] = dict(stats, checked=stats['checked']+checked_cold, shapes=shape)


def _runtime(script):
    # Worker-only imports, after queue_warm._adapter selected its pinned source.
    with patch.object(sys, 'path', sys.path.copy()):
        import routed_upload as route
        import torch
    root = script.resolve(strict=True).parent
    require(route.ROUTER == PIN and all(Path(sys.modules[name].__file__).resolve() == root/(name+'.py')
            for name in ('routed_upload', 'actor_route', 'actor_graph', 'actor_receive', 'actor_drift',
                         'stock_upload', 'model', 'inference', 'native_forward'))
            and os.environ.get('TRACE7_WIRE_LISTS') != '1', 'Unexpected actor import or packet format')
    return route, torch


@contextmanager
def install(folder, slot, queue, device):
    """One process owns one lane. Wrap only its blocking shadow, never TS recovery."""
    info = queue.read(folder/'run.json')
    smoke = info['smoke']
    command = info['commands'][slot]
    lane = Path(command[1])
    seed = int(command[command.index('--seed')+1])
    start = cursor = info['starts'][slot]
    require(type(smoke) is bool and type(start) is int and 0 <= start <= info['rounds'] == (4 if smoke else 40)
            and type(slot) is int and slot in (0, 1) and type(device) is int and device in (0, 1)
            and lane.name == f'lane{slot}' and lane.parent.name == JOBS[device], 'Wrong routing worker')
    previous, publish = stock_gate.primary, queue.receipt
    binding, pending = _Binding(), None
    history = [queue.read(lane/f'{i:04d}.ready.json')['route'] for i in range(start)]
    verify_series(history, device, slot, smoke=smoke)

    def primary(simulator, play, args, kwargs):
        nonlocal pending
        require(not smoke and pending is None and cursor < info['rounds'] and simulator.shadow
                and not kwargs.get('pinned_readback') and not kwargs.get('pipeline')
                and args[1]['seed'] == f'{JOBS[device]}-0/{cursor}/0'
                and args[1].get('bf16') is True and kwargs['sample'] is kwargs['record'] is True,
                'Wrong routing primary or draw stream')
        net, graphs = args[3]['net'], kwargs['graphs']['net']
        route, torch = _runtime(Path(info['script']))
        require(torch.initial_seed() == seed and net.device.type == 'cuda', 'Changed policy seed or device')
        binding.check(net, graphs)
        active = enabled(device, cursor)
        full = checked(device, cursor, start)
        with _observe(route, graphs, active, full) as counts:
            result = previous(simulator, play, args, kwargs)
        binding.check(net, graphs)
        require(torch.initial_seed() == seed, 'Changed RNG identity')
        pending = counts
        return result

    def receipt(path, row):
        nonlocal pending, cursor
        require(path == lane/f'{cursor:04d}.ready.json' and 'route' not in row and (pending is None) == smoke,
                'Missing or repeated routing primary')
        active = not smoke and enabled(device, cursor)
        counts = dict(dense_captures=0, unindexed_bytes=0, stats=None, memory=None) if smoke else pending
        proof = dict(job=JOBS[device], lane=lane.name, device=device, slot=slot, iteration=cursor, start=start,
                     seed=seed, enabled=active, checked=active and checked(device, cursor, start),
                     router=PIN if active else None, timed=_timed(cursor, start, counts['dense_captures'], counts['stats']),
                     **counts, **{k: row['log'][-4][k] for k in ('rollout_sha256', 'behavior_sha256')})
        history.append(proof)
        verify_series(history, device, slot, smoke=smoke)
        # The enclosing stock gate fills in upload, then calls the combined
        # verify_marker before publishing the complete receipt.
        publish(path, dict(row, route=proof))
        pending = None
        cursor += 1

    with patch.object(stock_gate, 'primary', primary), patch.object(queue, 'receipt', receipt):
        yield
    require(cursor == info['rounds'] and pending is None, 'Missing routing publication')
