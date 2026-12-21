"""E1056. Bind a learner and its own verifier processes at the start of a rollout.

Only the new placement worker opts in. All four learners follow the same
absolute schedule, including on resume. Save measured intervals so the
reader can reject mixed boundaries when one device runs ahead.
"""
from contextlib import contextmanager, ExitStack
from functools import wraps
from math import isfinite
import os
from pathlib import Path
from time import monotonic
from unittest.mock import patch

from stock_gate import require

# Eight warmup rounds. Then four adjacent pairs, balanced for order,
# device and cache assignment. Values 0 and 1 identify A's cache.
ORDER = (None, 0, 1, None, 1, None, None, 0)


def assigned(device, i):
    require(type(device) is type(i) is int and device in (0, 1) and 0 <= i < 40,
            'Unexpected placement coordinate')
    a = None if i < 8 else ORDER[(i-8)//4]
    return None if a is None else a ^ device


def groups(layout):
    """Two disjoint 8-core L3s, each core represented by both SMT threads."""
    require(type(layout) is list and len(layout) == 2, 'Expected two cache groups')
    flat = []
    for group in layout:
        require(type(group) is list and len(group) == 8, 'Unexpected number of cores')
        for pair in group:
            require(type(pair) is list and len(pair) == 2 and all(type(i) is int for i in pair)
                    and pair[0] < pair[1], 'Incomplete sibling pair')
            flat.extend(pair)
        require(group == sorted(group), 'Unexpected core order')
    require(sorted(flat) == list(range(32)) and layout == sorted(layout), 'Wrong CPU partition')
    return [frozenset(i for pair in group for i in pair) for group in layout]


def topology():
    base = Path('/sys/devices/system/cpu')
    cpus = os.sched_getaffinity(0)
    require(cpus == set(range(32)), 'Expected the original unrestricted learner')
    caches = {}
    for cpu in sorted(cpus):
        root = base/f'cpu{cpu}'
        package = int((root/'topology/physical_package_id').read_text())
        cache = int((root/'cache/index3/id').read_text())
        core = int((root/'topology/core_id').read_text())
        caches.setdefault((package, cache), {}).setdefault(core, []).append(cpu)
    layout = sorted(sorted(cores.values()) for cores in caches.values())
    groups(layout)
    for group in layout:
        for a, b in group:
            for i in (a, b):
                siblings = (base/f'cpu{i}/topology/thread_siblings_list').read_text().strip()
                require(siblings == f'{a},{b}' or (b == a+1 and siblings == f'{a}-{b}'),
                        'Reported core does not match SMT siblings')
    return layout


def target(layout, device, i):
    masks = groups(layout)
    selected = assigned(device, i)
    return masks[0] | masks[1] if selected is None else masks[selected]


def tasks(process, mask, *, apply):
    """Converge across thread creation/exit, checking the actual kernel mask.

    The only processes passed here are self or live Popen handles of this
    learner. Newly launched threads inherit their creator's affinity.
    """
    pid = os.getpid() if process is None else process.pid
    path = Path('/proc')/str(pid)/'task'
    for _ in range(6):
        require(process is None or process.poll() is None, 'Unexpected worker exit')
        before = {int(p.name) for p in path.iterdir()}
        require(pid in before, 'Missing thread group leader')
        try:
            # Even on an unchanged block, verify all existing threads.
            for tid in before:
                if os.sched_getaffinity(tid) != mask:
                    require(apply and (path/str(tid)).is_dir(), 'Unexpected task affinity')
                    os.sched_setaffinity(tid, mask)
                    require(os.sched_getaffinity(tid) == mask, 'Affinity narrowed by kernel')
        except ProcessLookupError:
            continue
        if {int(p.name) for p in path.iterdir()} <= before:
            require(process is None or process.poll() is None, 'Worker exited while checking affinity')
            return len(before)
    raise RuntimeError('Unstable learner thread set')


def sample(children, mask, *, apply=False):
    require(len(children) == 12 and len({p.pid for p in children}) == 12, 'Missing verifier')
    return [tasks(p, mask, apply=apply) for p in (None, *children)]


def verify(proof, device, i, smoke):
    if smoke:
        require(proof is None, 'CPU smoke must not claim affinity')
        return
    require(type(proof) is dict and set(proof) == {
        'layout', 'cpus', 'device', 'iteration', 'start', 'ready', 'end', 'before', 'after', 'actor'},
        'Invalid placement evidence')
    require(type(proof['iteration']) is type(proof['device']) is int
            and (proof['device'], proof['iteration']) == (device, i)
            and type(proof['cpus']) is list and all(type(x) is int for x in proof['cpus'])
            and proof['cpus'] == sorted(target(proof['layout'], device, i)), 'Wrong CPU assignment')
    times = [proof[k] for k in ('start', 'ready', 'end')]
    require(all(type(x) is float and isfinite(x) for x in times)
            and 0 < times[0] <= times[1] < times[2], 'Bad placement times')
    for counts in (proof['before'], proof['after']):
        require(type(counts) is list and len(counts) == 13
                and all(type(t) is int and t > 0 for t in counts), 'Missing task samples')
    require(type(proof['actor']) is int and proof['actor'] > 0, 'Missing simulator')


@contextmanager
def install(folder, slot, queue, device):
    """Install after the existing gate so the same publication binds both proofs."""
    import duplex_worker
    info = queue.read(folder/'run.json')
    lane = Path(info['commands'][slot][1])
    cursor = info['starts'][slot]
    create, publish = duplex_worker._Gate, queue.receipt
    proof = children = mask = None
    layout = None if info['smoke'] else topology()

    def attach(*args, **kwargs):
        gate = create(*args, **kwargs)
        if info['smoke']:
            return gate
        import native_audit
        acquire = native_audit.AuditWorkers.acquire
        play = gate.play

        def acquire_workers(session, command, width):
            nonlocal proof, children, mask
            require(gate.index == 2*cursor+slot and gate.step == 1 and proof is None and width == 12,
                    'Out-of-order affinity switch')
            start = monotonic()
            mask = target(layout, device, cursor)
            tasks(None, mask, apply=True)
            result = acquire(session, command, width)
            children = tuple(result[0])
            before = sample(children, mask, apply=True)
            proof = dict(layout=layout, cpus=sorted(mask), device=device, iteration=cursor,
                         start=start, ready=monotonic(), before=before)
            return result

        def observed(*args, simulator, **kw):
            if not simulator.shadow:
                return play(*args, simulator=simulator, **kw)
            require(proof is not None and 'actor' not in proof, 'Missing verifier at rollout')
            manual = type(simulator)
            original = manual.__call__

            @wraps(original)
            @contextmanager
            def opening(instance, *a, **k):
                with original(instance, *a, **k) as driver:
                    require(instance is simulator and driver.shadow, 'Unexpected simulator')
                    proof['actor'] = tasks(driver.process, mask, apply=False)
                    yield driver

            with patch.object(manual, '__call__', opening):
                return play(*args, simulator=simulator, **kw)

        hooks.enter_context(patch.object(native_audit.AuditWorkers, 'acquire', acquire_workers))
        hooks.enter_context(patch.object(gate, 'play', observed))
        return gate

    def receipt(path, row):
        nonlocal proof, children, cursor
        require('placement' not in row and path == lane/f'{cursor:04d}.ready.json', 'Wrong placement update')
        if proof is not None:
            proof['after'] = sample(children, mask)
            proof['end'] = monotonic()
        verify(proof, device, cursor, info['smoke'])
        publish(path, dict(row, placement=proof))
        proof = children = None
        cursor += 1

    with ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach), patch.object(queue, 'receipt', receipt):
        yield
        require(proof is None and cursor == info['rounds'], 'Unpublished placement evidence')
