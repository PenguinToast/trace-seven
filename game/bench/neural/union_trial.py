"""E606. BF16 PPO comparison on a verified E428 tape, isolated from training."""
from contextlib import contextmanager
from hashlib import sha256
from io import BytesIO
from time import perf_counter, time
from unittest.mock import patch

from stream_fixture import require
from stream_trial import Learner, configure, context, sync


def order(slot):
    require(type(slot) is int and slot in (0, 1), 'Unexpected device')
    forward = (16, 8, 0) if slot else (0, 8, 16)
    return forward + forward[::-1] + forward


@contextmanager
def route(layout, counts):
    """Use exactly the shuffled blocks already selected by the ordered learner."""
    import learning
    from union_reads import grouped
    if layout is None:
        yield
        return
    original = learning.update

    def shared(net, optimizer, blocks, *args, **kwargs):
        selection = layout.gather(blocks, net.device)
        counts['projected'] += selection[0].numel()
        counts['dense'] += len(blocks)*16*selection[2]
        with grouped(net, selection):
            return original(net, optimizer, blocks, *args, **kwargs)

    with patch.object(learning, 'update', shared):
        yield


def run(learner, host, size, library):
    import torch
    from integrated_evidence import _tensors
    import learning, native, ordered_submit
    from union_reads import Layout
    net, opt, ordered, rng = learner.prepare()
    checks, metrics, elapsed = [], [], []
    counts = dict(dense=0, projected=0)
    with context(learner.stream):
        unix = time()
        start = perf_counter()
        layout = Layout(host, size, library) if size else None
        last = perf_counter() if size else start
        layout_s = last-start
        with route(layout, counts):
            for _ in range(2):
                metrics.append(ordered.run(learning.epoch, net, opt, learner.cache.sequences, learner.args,
                                           rng, rl=True, resident=learner.cache))
                checks.append(dict(learner.cache._submitted, **native.check_queued_state(net, opt)))
                del learner.cache._submitted
                sync(learner.stream)
                end = perf_counter()
                elapsed.append(end-last)
                last = end
        stop = time()
        coverage = ordered.finish()
        evidence = dict(ordered_ppo=coverage, ppo_no_prefill=True, total_s=end-start,
                        ordered_submit=dict(queued=True, passes=checks))
        ordered_submit.verify([{}, dict(decisions=metrics[0]['choices']), *[dict(ppo=m) for m in metrics],
                               evidence], True)
        total = sum(r['board']+r['actions'] for r in coverage['passes'])
        if not size:
            counts = dict(dense=total, projected=total)
        require(total == counts['dense'] and 0 < counts['projected'] <= total, 'Missing projection coverage')
        out = BytesIO()
        torch.save(dict(model=net.state_dict(), optimizer=opt.state_dict()), out)
        digest = _tensors(out.getvalue(), gpu=learner.gpu)
        weights = torch.cat([p.detach().flatten() for p in net.parameters()]).cpu()
    if learner.gpu:
        log = learner.marker['log']
        require(coverage == log[-1]['ordered_ppo'] and rng.bit_generator.state == learner.marker['shuffle'],
                'Changed input or update schedule')
        if not size:
            require(learner.ref == digest and metrics == [r['ppo'] for r in log[-3:-1]], 'Changed dense learner')
    result = dict(size=size, unix_start=unix, unix_end=stop, layout_s=layout_s, ppo_s=elapsed,
                  stores_sha256=digest, ppo=metrics, coverage=coverage, checks=checks,
                  shuffle=rng.bit_generator.state, **counts)
    return result, weights


def compare(slot, folder, gpu, exe, library):
    parent = configure(folder, gpu)
    import torch
    from resident import Resident
    tag = 'ab'[slot]+'0'
    if gpu:
        learner = Learner(folder, tag, exe, parent)
    else:
        # The older CPU fixture lists b1/0000 and b0/0013. Bind this
        # rehearsal to the exact opening marker from the GPU fixture.
        import sparse_projection
        from stream_fixture import PINS
        with patch.dict(sparse_projection.PINS, {tag+'-0000': PINS[tag][1]}):
            learner = Learner(folder, tag, exe, parent)
    cache = learner.cache
    # A real Resident starts with these CPU tables. Reconstruct them outside
    # timing once for this immutable fixture only. Charge union construction,
    # indexing, mask/selection transfers and every optimizer step on each trial.
    if gpu:
        host = Resident(cache.sequences, parent[1], 16, 'cpu', beliefs=False)
        require(cache.index == host.index and cache.shapes == host.shapes and all(
            torch.equal(getattr(cache, key).cpu(), getattr(host, key))
            for key in ('board', 'actions', 'info', 'rows')), 'Different host staging')
        source = dict(learner.input, verified=432)
    else:
        host = cache
        source = learner.input
    results, states, hashes = [], {}, {}
    for size in (order(slot) if gpu else (0, 8, 16)):
        row, weights = run(learner, host, size, library)
        identity = tuple(row[k] for k in ('stores_sha256', 'ppo', 'coverage', 'checks',
                                          'shuffle', 'dense', 'projected'))
        require(hashes.setdefault(size, identity) == identity, 'Nondeterministic trial')
        states.setdefault(size, weights)
        results.append(row)
    for row in results:
        row['max_parameter_error'] = float((states[row['size']] - states[0]).abs().max())
    return dict(tag=tag, gpu=gpu, simulator=sha256(exe.read_bytes()).hexdigest(),
                library=sha256(library.read_bytes()).hexdigest(),
                device=torch.cuda.get_device_name() if gpu else 'cpu', torch=torch.__version__,
                cuda=torch.version.cuda, peak_bytes=torch.cuda.max_memory_allocated() if gpu else 0,
                input=source, results=results)
