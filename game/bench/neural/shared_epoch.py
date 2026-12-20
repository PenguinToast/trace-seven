"""E721. Compare E428 ordered PPO to E631 grouped PPO on the same audited inputs.

The worker stages only the final corrected trajectories. It shares addresses
within each 16-step history, never activations between optimizer steps. The
operator can verify either receipt without importing torch or loading a DLL.
"""
from collections import Counter
from copy import copy
from hashlib import sha256
from math import isfinite
import os
from pathlib import Path
from unittest.mock import patch

from ordered_learner import Ordered, _fallback, verify as _dense_verify


NATIVE = '2f7002be826bf0f50cdbf0c5e24f390da1b6693d44df095867b2e297f13fb33f'
LIBRARIES = {
    'cpu': '0b6ad2b5dc77df45320f92ff3e16248dd8004e91ef33d95b5b4c4fe147151ce0',
    'cuda': '7da3a1e44de3eb871e3d0b6355de22e240ca8d672a5db71c2ebfce64bb117a56',
}
CAPACITIES = ((144, 48, 160, 16), (192, 64, 320, 16), (208, 96, 320, 24))


def require(ok, message):
    if not ok:
        raise ValueError('Shared PPO: ' + message)


def inject(raw: bytes) -> bytes:
    """The plan adds just the timer field to E549 before this single-use edit."""
    field = b'shared=shared, '
    require(raw.count(field) == 1 and sha256(raw.replace(field, b'')).hexdigest() == NATIVE,
            'expected sealed E549 with one shared receipt')
    text = raw.decode()
    for old, new in (
        # Pin CPU rehearsal reductions in both lanes. The retained CUDA
        # worker keeps the original two host threads and identical settings.
        ('torch.set_num_threads(2)', "torch.set_num_threads(1 if args.device == 'cpu' else 2)"),
        ('Resident(sequences, model.spec, args.length, model.device,',
         "Resident(sequences, model.spec, args.length, 'cpu' if warm['shared'] else model.device,"),
        ('from ordered_learner import Ordered\n        ordered = Ordered(args, resident, teacher_free)',
         "from shared_epoch import prepare\n        ordered = prepare(args, resident, teacher_free, warm['shared'])"),
        ('if queued:\n                    check_queued_state(model, opt)',
         "if queued or warm['shared']:\n                    check_queued_state(model, opt)"),
        ('coverage = ordered.finish()', 'coverage, shared = ordered.finish()'),
    ):
        require(text.count(old) == 1, 'changed epoch hook')
        text = text.replace(old, new)
    compile(text, 'native.py', 'exec')
    return text.encode()


def _ints(values, lower=1):
    return all(type(n) is int and n >= lower for n in values)


def _coverage(record, shared, epochs):
    """Check actual projection shapes, separately from the dense logical padding."""
    require(record.keys() == {'observations', 'maxima', 'peaks', 'fallback', 'passes'}
            and record['fallback'] == 'shared'
            and shared.keys() == {'enabled', 'device', 'library', 'blocks', 'live', 'passes',
                                  'eligible', 'dynamic', 'captures', 'capture_host_s',
                                  'readout', 'projected', 'dense'}
            and shared['enabled'] is True and shared['device'] in LIBRARIES
            and shared['library'] == LIBRARIES[shared['device']]
            and type(shared['passes']) is type(record['passes']) is list
            and len(shared['passes']) == len(record['passes']) == len(epochs) == 2, 'missing shared pass')
    _fallback(record['peaks'], record['maxima'])  # Original whole-table bounds, no E428 kernel routing.
    obs, blocks = record['observations'], shared['blocks']
    live = shared['live']
    require(_ints((obs, blocks)) and blocks <= obs <= 16*blocks
            and type(live) is list and len(live) == 3 and _ints(live, 0) and min(live[:2]) >= blocks
            and _ints((shared['eligible'], shared['dynamic'], shared['captures']), 0)
            and _ints((shared['projected'], shared['readout'], shared['dense'])), 'bad staging counts')
    batches = (blocks+63)//64
    projected = readout = dense = eligible = 0
    graphs = set()
    population = []
    for counts, submitted, metrics in zip(record['passes'], shared['passes'], epochs, strict=True):
        pad = metrics['padding']
        require(_ints((metrics['steps'], metrics['choices'])) and metrics['choices'] <= obs
                and all(_ints((pad[k]['live'], pad[k]['allocated'])) for k in ('steps', 'board', 'actions'))
                and metrics['steps'] == pad['steps']['live'] == obs and pad['steps']['allocated'] == blocks*16,
                'incomplete logical coverage')
        population.append((metrics['choices'], pad['board']['live'], pad['actions']['live']))
        for i, k in enumerate(('board', 'actions')):
            width = record['maxima'][i]
            n = pad[k]['allocated']
            require(n % 16 == 0 and (blocks+width-1)*16 <= n <= width*blocks*16
                    and obs+width-1 <= pad[k]['live'] <= min(n, obs*width)
                    and live[i] <= pad[k]['live'], 'bad logical padding')
            dense += n
        require(submitted.keys() == {'gathers', 'norm_groups', 'steps', 'shapes'}
                and _ints((submitted['gathers'], submitted['steps'], *submitted['norm_groups']))
                and submitted['gathers'] == submitted['steps'] == batches
                and submitted['norm_groups'] == [min(128, batches-i) for i in range(0, batches, 128)]
                and type(submitted['shapes']) is list, 'incomplete queued PPO')
        rows = calls = pieces = moves = edges = slots = 0
        for shape in submitted['shapes']:
            require(type(shape) is list and len(shape) == 6 and _ints(shape, 0), 'bad projected shape')
            g, p, a, e, m, count = shape
            require(0 < g <= 64 and min(p, a, m, count) > 0 and m <= record['maxima'][1],
                    'invalid projected widths')
            if g == 64 and (p, a, e, m) in CAPACITIES:
                eligible += count
                if shared['device'] == 'cuda':
                    graphs.add((p, a, e, m))
            calls += count
            rows += count*g
            pieces += count*g*p
            moves += count*g*a
            edges += count*g*e
            slots += count*g*16*m
        require(rows == blocks and calls == batches
                and all(x <= y for x, y in zip(live, (pieces, moves, edges), strict=True))
                and slots >= pad['actions']['allocated']
                and _ints(counts.values())
                and counts == dict(forward=calls, backward=calls, board=pieces, actions=moves),
                'missing projected rows or gradients')
        readout += slots
        projected += pieces+moves
    seconds = shared['capture_host_s']
    require(population[0] == population[1] and shared['readout'] == readout and shared['projected'] == projected
            and shared['dense'] == dense and shared['eligible'] == eligible
            and shared['dynamic'] == 2*batches-eligible and shared['captures'] == len(graphs)
            and type(seconds) in (int, float) and isfinite(seconds)
            and (seconds > 0 if graphs else seconds == 0), 'inconsistent shared plan')
    return record


def verify(log):
    """Validate a complete E721 log. Assignment to a lane is checked by the enclosing queue."""
    require(type(log) is list and len(log) in (5, 6) and all(type(x) is dict for x in log)
            and not any('ordered_ppo' in x or 'shared' in x for x in log[:-1])
            and _ints((log[-4]['decisions'],))
            and all(x.keys() == {'ppo'} and x['ppo']['choices'] == log[-4]['decisions'] for x in log[-3:-1]),
            'expected two PPO passes and one timer')
    timer = log[-1]
    shared, warm = timer['shared'], timer['warm_rate']
    require(type(shared) is dict and type(warm['shared']) is bool and shared['enabled'] is warm['shared']
            and timer['effective_entropy'] == warm['entropy'] == .003
            and timer['effective_lr'] == warm['rate'] == 3e-6 and timer['ppo_no_prefill'] is True
            and 'total_s' in timer, 'wrong assignment or PPO settings')
    if not warm['shared']:
        require(shared == {'enabled': False}, 'unexpected dense receipt')
        return _dense_verify(log)
    return _coverage(timer['ordered_ppo'], shared, [x['ppo'] for x in log[-3:-1]])


def _stage(args, host):
    import torch
    from encoder_graph import CAPACITIES as capacities, Plan
    from encoder_pack import Layout

    device = args.device
    if device == 'cpu':
        path = Path(os.environ.get('TRACE7_ENCODER_LIBRARY', ''))
        require(os.name == 'nt' and path.is_absolute(), 'expected absolute Windows smoke DLL')
    else:
        require(os.name == 'posix' and device == 'cuda', 'expected Linux CUDA worker')
        path = Path('.neural/libunion_pack.so').absolute()
    require(path.resolve(strict=True) == path and sha256(path.read_bytes()).hexdigest() == LIBRARIES[device]
            and capacities == CAPACITIES, 'changed encoder library or graph sizes')
    cache = copy(host)
    cache.device = torch.device(device)
    for key, value in vars(host).items():
        if torch.is_tensor(value):
            setattr(cache, key, value.to(cache.device))
    return Plan(Layout(host, cache, path), args, capture=device == 'cuda')


class _Shared:
    def __init__(self, args, base):
        self.host = base.resident
        self.record = base.record
        self.record['fallback'] = 'shared'
        self.args = copy(args)
        self.args.queued_ppo = True
        self.plan = _stage(self.args, self.host)
        self.opt = None
        self.epochs, self.submitted = [], []

    def run(self, epoch, net, opt, sequences, args, rng, *, rl, resident):
        import encoder_graph
        import learning
        import torch
        require(rl is True and epoch is learning.epoch and resident is self.host and sequences is resident.sequences
                and len(self.epochs) < 2 and opt is not None and (self.opt is None or self.opt is opt)
                and args.entropy == self.args.entropy == .003 and args.kl_penalty == self.args.kl_penalty == .2
                and net.device.type == self.args.device and net._index_mode == 'padding'
                and torch.are_deterministic_algorithms_enabled()
                and not torch.is_deterministic_algorithms_warn_only_enabled()
                and not torch.utils.deterministic.fill_uninitialized_memory, 'changed epoch settings')
        self.opt = opt
        cache = self.plan.layout.cache
        eager, replay = encoder_graph.compute, encoder_graph.Replay.run
        shapes = Counter()
        counts = dict(forward=0, backward=0, board=0, actions=0)
        steps = 0

        def observe(batch, result, captured):
            g = len(batch.ids)
            p, a, e, m = batch.shape
            require(captured == (self.plan.capture and g == 64 and batch.shape in CAPACITIES)
                    and batch.layout is self.plan.layout and counts['forward'] == steps,
                    'unexpected graph delivery')
            shapes[g, p, a, e, m] += 1
            counts['board'] += g*p
            counts['actions'] += g*a
            counts['forward'] += 1
            require(all(x.grad is not None for x in (net.piece.weight, net.option.weight,
                        net.history.weight_ih_l0, net.policy[-1].weight, net.value[-2].weight,
                        net.effects[-1].weight)), 'missing PPO gradients')
            counts['backward'] += 1
            return result

        def compute(model, optimizer, batch, *rest):
            return observe(batch, eager(model, optimizer, batch, *rest), False)

        def applied(*_):
            nonlocal steps
            steps += 1
            require(steps == counts['backward'], 'unpaired optimizer step')

        # Replay captures use ppo_graph.compute directly. Count a captured batch
        # only on actual replay, excluding construction and three warmup passes.
        with (patch.object(encoder_graph, 'compute', compute),
              patch.object(encoder_graph.Replay, 'run', lambda graph: observe(graph.data, replay(graph), True)),
              patch.object(learning, 'update', self.plan.update), opt.register_step_post_hook(applied)):
            metrics = epoch(net, opt, sequences, self.args, rng, rl=True, resident=cache)
        self.submitted.append(dict(**cache._submitted, steps=steps,
                                   shapes=[[*shape, n] for shape, n in sorted(shapes.items())]))
        del cache._submitted
        self.record['passes'].append(counts)
        self.epochs.append(metrics)
        return metrics

    def finish(self):
        plan = self.plan
        shared = dict(enabled=True, device=self.args.device, library=LIBRARIES[self.args.device],
                      blocks=len(self.host.rows), live=plan.layout.counts, passes=self.submitted,
                      projected=plan.packed, **plan.report(),
                      dense=sum(p['padding'][k]['allocated'] for p in self.epochs for k in ('board', 'actions')))
        _coverage(self.record, shared, self.epochs)
        self.opt.zero_grad(set_to_none=True)
        plan.graphs.clear()
        return self.record, shared


class _Dense:
    def __init__(self, base):
        self.base = base
        self.run = base.run

    def finish(self):
        return self.base.finish(), dict(enabled=False)


def prepare(args, resident, teacher_free, enabled):
    require(type(enabled) is bool, 'missing arm')
    base = Ordered(args, resident, teacher_free)
    return _Shared(args, base) if enabled else _Dense(base)
