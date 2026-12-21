"""E1131. Compare fresh vs retained PPO captures on two consecutive Sweep updates.

Standalone diagnostic in the sealed Age runtime. No model files are written.
The CPU rehearsal follows a small pinned prefix of deal IDs with recorded
choices and freshly evaluated FP32 behavior, exercising the same planner
through an eager stand-in. Only CUDA must reproduce both full updates.
"""
import argparse
from contextlib import nullcontext
from functools import partial
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arena
import encoder_graph as encoder
import learning
import native
import native_audit
from native_resume import _names, _optimizer
import ppo_graph
from ppo_reuse import Bank, Calls
from ppo_slots import sizes
from stream_fixture import require
from streaming_resident import stage


PINS = {
    'sweep-a': ('e0a5df6082f4bc339d365bca617c2233c52015b8fb1df21bdd7c4f6158a1b894',
                '2480869f43710fed7a54641e5ebd42d0d2fd590494fbf8273a067da01566b8f9'),
    'sweep-b': ('6e49f0d40e788ec11dda5a3718716e625e3026745318b9c4e2a7d2b9dc4d623a',
                '163b9c54a4d20b92092a6e788abe6e74ecd55e113733782fe928ae7cf8d22f7d'),
}
ACTOR = {'cpu': '1aa65ed990c7126c707e2cdb174a8303e4ec1f2750ba43155943eb7aade80980',
         'cuda': '975dd251439f969875f28c0cd0c9aa8a2d095c8f021de9b83a1b3177de15679a'}
STAGE = {'cpu': 'a8efb3d47952ea4c9c9920dd8ea3ee4f799ee5f7907ad838d59bbf9f74eef880',
         'cuda': '79303c97fd08a392e55d89f55adef83d46843741a54693b4635742502831ae7f'}


def checked(path, pin):
    require(path.is_file() and not path.is_symlink() and 0 < path.stat().st_size < 64 << 20,
            'Expected a regular replay file')
    data = path.read_bytes()
    require(sha256(data).hexdigest() == pin, 'Different replay file '+path.name)
    return data


def state_hash(net, opt):
    """All model and optimizer state, including all step counters and parameter groups."""
    h = sha256()

    def add(x):
        if torch.is_tensor(x):
            h.update(str((x.dtype, tuple(x.size()))).encode())
            h.update(x.detach().cpu().contiguous().numpy().tobytes())
        elif isinstance(x, dict):
            for k, v in sorted(x.items()):
                add(k)
                add(v)
        elif isinstance(x, (tuple, list)):
            for item in x:
                add(item)
        else:
            h.update(repr(x).encode()+bytes(1))
    add(net.state_dict())
    add(opt.state_dict())
    return h.hexdigest()


def inputs(folder, job):
    for i, pin in enumerate(PINS[job]):
        stem = folder/f'{i:04d}.json'
        marker = json.loads(checked(stem.with_suffix('.ready.json'), pin))
        data = marker['files']
        args = json.loads(checked(folder/'args.json', data['args.json']))
        spec, choices, audit = [json.loads(checked(stem.with_suffix(k), data[k]))
                                for k in ('.json', '.choices.json', '.audit.json')]
        log = marker['log']
        require(not audit['replayed'] and not audit['disputed'] and log[-4]['teacher_free'] is True
                and log[-4]['iteration'] == i and log[-1]['shared']['captures'] == 3
                and len(audit['checked']) == len(choices) == spec['games'] == 432
                and spec['parallel'] == 384 and args['device'] == 'cuda' and args['bf16']
                and args['epochs'] == 2 and args['lr'] == 3e-6 and args['bucket']
                and args['compact_graphs'] and args['packed_rollout'] and args['defer_hashes']
                and not args['pinned_readback'] and not args['pipeline'], 'Unexpected taped update')
        yield marker, args, spec, choices, audit['checked']


def learner(parent, origin, cfg):
    # Load two entirely separate parameter and optimizer stores from identical bytes.
    raw = checked(parent, origin['checkpoint'])
    spec = torch.load(io.BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = native.load(io.BytesIO(raw), spec, cfg.device)
    require(state['metadata']['teacher_free'] is True and state['config'] ==
            dict(width=192, depth=3, mechanics=True) and state['catalog_hash'] == net.catalog_hash,
            'Different parent')
    opt = native.native_optimizer(net, cfg.lr)
    names = _names(net, opt)
    saved = state['optimizer']
    require(names == [list(dict(net.named_parameters()))] and len(saved['state']) == 100
            and all(s['step'].item() == origin['adam_steps'] for s in saved['state'].values()),
            'Unexpected optimizer lineage')
    _optimizer(state, net, opt, names, True)
    net.train()
    return net, opt, np.random.default_rng(cfg.seed)


def trajectory(item, net, graph, exe, offsets, count):
    marker, args, spec, choices, oracle = item
    cpu = net.device.type == 'cpu'
    if cpu:
        spec = dict(spec, games=count, pairs=spec['pairs'][:count], parallel=count)
        choices, oracle = choices[:count], oracle[:count]
        cursor = [0]*count

        def forced(logp, seats, generators, draws=None):
            moves = []
            for i, _ in seats:
                moves.append(choices[i][cursor[i]])
                cursor[i] += 1
            return moves
        instrument = patch.object(arena, '_sample', forced)
    else:
        import stock_upload
        instrument = stock_upload.upload(vars(native), offsets)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(spec['games'])]
    settings = dict(runtime=args['runtime'], parallel=spec['parallel'], seed=spec['seed'],
                    maxSteps=native.POLICY_LIMIT, profile=False, bf16=not cpu)
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'deals.json'
        path.write_bytes(json.dumps(spec, separators=(',', ':')).encode())
        sim = native.Manual(path, exe, shadow=True, defer_hashes=not cpu)
        with instrument as active:
            results, histories = native.play(settings, jobs, {'net': net}, sample=True, record=True,
                                             simulator=sim, graphs=graph, packed_rollout=not cpu)
            if not cpu:
                active.finish()
    native_audit._complete(len(jobs), results, sim.trace, sim.digests)
    require(sim.trace == choices, 'Different sampled actions')
    for i, (game, row) in enumerate(zip(results, oracle, strict=True)):
        native_audit._verify(i, row, game, sim.digests[i])
    seqs, _, tape, behavior, n, _ = native._prepare_credit(results, histories, len(jobs), False, None)
    original = marker['log'][-4]
    if not cpu:
        require(n == original['decisions'] and tape.hexdigest() == original['rollout_sha256']
                and behavior.hexdigest() == original['behavior_sha256'], 'Different credited update')
    return seqs, dict(rollout=tape.hexdigest(), behavior=behavior.hexdigest(), decisions=n, games=len(jobs))


class Eager:
    """CPU rehearsal of gather, indexed objective, optimizer and graph lifetime."""
    def __init__(self, model, opt, data, blocks, cfg, indices):
        self.data, self.indices = data, indices
        self.params = list(model.parameters())
        self.model, self.opt, self.cfg = model, opt, cfg
        self.grads, self.metrics = [], None

    def run(self):
        with patch.object(self.model, 'forward', partial(self.data.forward, self.model)):
            return ppo_graph.compute(self.model, self.opt, self.data, range(len(self.data.ids)),
                                     self.cfg, self.indices)


def sync(cuda):
    if cuda:
        torch.cuda.synchronize()
    return perf_counter()


def update(actors, cfg, seqs, library, marker, bank):
    net, opt, rng = actors
    cuda = cfg.device == 'cuda'
    net.configure_indexing('padding')
    net.train()
    start = sync(cuda)
    layout = stage(seqs, net.spec, cfg.device, library)
    plan = encoder.Plan(layout, cfg, capture=cuda)
    if not cuda:
        plan.capture = True
    staged = sync(cuda)
    if bank is None:
        plan.graphs = Calls({})
    metrics, states, epochs, extra = [], [], [], []
    hashing = 0.
    with (patch.object(encoder, 'Replay', Eager) if not cuda else nullcontext(),
          bank.bind(plan, net, opt) if bank else nullcontext(),
          patch.object(learning, 'update', plan.update)):
        for i in range(2):
            tick = sync(cuda)
            row = learning.epoch(net, opt, seqs, cfg, rng, rl=True, resident=layout.cache)
            native.check_queued_state(net, opt)
            epochs.append(sync(cuda)-tick)
            submission = layout.cache._submitted
            del layout.cache._submitted
            metrics.append(row)
            extra.append(submission)
            before_hash = perf_counter()
            states.append(state_hash(net, opt))
            hashing += perf_counter()-before_hash
            if cuda:
                log = marker['log']
                proof = log[-1]['shared']['passes'][i]
                require(row == log[i-3]['ppo'] and submission['gathers'] == proof['gathers']
                        and submission['norm_groups'] == proof['norm_groups'], 'Wrong archived PPO pass')
    opt.zero_grad(set_to_none=True)
    net.configure_indexing('dense')
    elapsed = sync(cuda)-start
    receipt = bank.last if bank else plan.graphs.receipt(plan, False)
    if cuda:
        shared = marker['log'][-1]['shared']
        require(plan.hits == shared['eligible'] and plan.tail == shared['dynamic']
                and plan.packed == shared['projected'] and plan.legal_slots == shared['readout']
                and rng.bit_generator.state == marker['shuffle'], 'Changed coverage or shuffle')
    return dict(**receipt, tables=sizes(layout), metrics=metrics, states=states,
                submissions=extra, shuffle=rng.bit_generator.state, staging_s=staged-start,
                passes_s=epochs, checked_wall_s=elapsed, learner_s=elapsed-hashing,
                fill_host_s=bank.fill_host_s if bank else 0.)


def compare(fresh, kept, index, cuda):
    for k in ('tables', 'used', 'calls', 'dynamic', 'metrics', 'states', 'submissions', 'shuffle'):
        require(fresh[k] == kept[k], 'Fresh and reused graphs disagree on '+k)
    require(not kept['overflow'] and not fresh['reused'] and len(fresh['states']) == 2,
            'Expected two complete passes')
    if cuda:
        keys = sorted(encoder.CAPACITIES)
        require(fresh['new'] == keys and kept['new'] == ([] if index else keys)
                and kept['reused'] == (keys if index else []) and kept['calls'] > 0
                and kept['dynamic'] > 0, 'Expected three captures, then three reused shapes and an eager tail')


def report(job, folder, parent, exe, library, offsets=None, smoke=0):
    cuda = not smoke
    device = 'cuda' if cuda else 'cpu'
    require((cuda and torch.cuda.is_available() and torch.cuda.device_count() == 1
             and torch.cuda.is_bf16_supported() and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8')
            or (not cuda and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and 1 <= smoke <= 16),
            'Expected one pinned CUDA device or a small hidden-CUDA CPU rehearsal')
    checked(exe, ACTOR[device])
    checked(library, STAGE[device])
    records = list(inputs(folder, job))
    require(records[0][1] == records[1][1], 'Changed schedule')
    if cuda:
        require(all(row[0]['identity']['torch'] == torch.__version__ for row in records),
                'Changed CUDA learner runtime')
    cfg = SimpleNamespace(**records[0][1])
    cfg.device, cfg.bf16, cfg.queued_ppo = device, cuda, True
    torch.set_num_threads(2 if cuda else 1)
    torch.manual_seed(cfg.seed)
    torch.use_deterministic_algorithms(True)
    torch.utils.deterministic.fill_uninitialized_memory = False
    torch.set_float32_matmul_precision('high')
    origin = records[0][0]['log'][-1]['warm_rate']['parent']
    require(origin['checkpoint'] == cfg.checkpoint_sha256, 'Unexpected parent identity')
    actors = [learner(parent, origin, cfg) for _ in range(2)]
    baseline, trial = actors
    initial = state_hash(*baseline[:2])
    require(state_hash(*trial[:2]) == initial, 'Different starting states')
    graph = {'net': native.RolloutGraphs(baseline[0], True, compact=True)} if cuda else None
    trial[0].configure_indexing('padding')
    bank = Bank(*trial[:2], cfg)
    data = []
    for i, item in enumerate(records):
        start = sync(cuda)
        seqs, evidence = trajectory(item, baseline[0], graph, exe.resolve(), offsets, smoke)
        generated = sync(cuda)-start
        # Pair the histories exactly. Counterbalance order across devices.
        order = (0, 1) if job == 'sweep-a' else (1, 0)
        rows = [None, None]
        for j in order:
            rows[j] = update(actors[j], cfg, seqs, library, item[0], bank if j else None)
        compare(*rows, i, cuda)
        data.append(dict(**evidence, generation_s=generated, order=order, fresh=rows[0], kept=rows[1]))
        del seqs
    require(data[1]['kept']['reused'] and data[0]['kept']['tables'] != data[1]['kept']['tables'],
            'Did not exercise cross-update replay')
    return dict(job=job, mode=device, torch=torch.__version__, numpy=np.__version__, initial=initial,
                parent=origin['checkpoint'], rows=data, peak_bytes=torch.cuda.max_memory_allocated() if cuda else 0)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('job', choices=PINS)
    for name in ('folder', 'parent', 'exe', 'library'):
        cli.add_argument(name, type=Path)
    cli.add_argument('--offsets', type=Path)
    cli.add_argument('--smoke', type=int, default=0)
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
