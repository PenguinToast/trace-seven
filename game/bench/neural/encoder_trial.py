"""E627. Matched two-pass PPO from frozen E542 actions. No weights published.

Use a fresh process and the local compact simulator and encoder cdylib.
Keep the TS-verified trajectories fixed. Recompute all pre-action memories
and behavior data with the local actor. Do not count these as new games.
"""
import argparse
from contextlib import nullcontext
from copy import deepcopy
from functools import partial
import gc
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import perf_counter
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_pack
from encoder_graph import Plan
from inference import RolloutGraphs
import learning
from merge_queries import errors
from native import _prepare_credit, native_optimizer, check_queued_state
from native_forward import Forward
import opening_tapes
from paired_capacity import policy, run
from ppo_bench import state_digest
from resident import Resident
from span_plan import SEEDS
from stream_fixture import require
import union_reads


@torch.inference_mode()
def collect(net, arm, lane, device):
    path, _ = opening_tapes.load(arm, lane)
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    marker = json.loads(path.with_suffix('.ready.json').read_bytes())
    results = [dict(i=i, winner=row['winner'], steps=row['steps'], forced_passes=row['passes'])
               for i, row in enumerate(audit)]
    amp = device == 'cuda'
    graphs = RolloutGraphs(net, True, compact=True) if amp else None
    actor = Forward(net, graphs, 432, optimized=True)
    pending = {(i, s): [] for i in range(432) for s in ('corp', 'runner')}
    seen = [0]*432

    def observe(batch):
        logits, value, hidden, _ = actor.step(batch, bf16=amp)
        logp = logits.float().log_softmax(1)
        data = torch.cat((logp, value[:, None], hidden), 1).cpu().numpy()
        for x, values in zip(batch, data, strict=True):
            i, side = x['i'], x['side']
            row = np.frombuffer(x['row'], '<i2').copy()
            choice = choices[i][seen[i]]
            require(0 <= choice < row[1] and np.isfinite(values[choice]), 'Invalid recorded move')
            row[2] = choice
            pending[i, side].append((row, float(values[choice]), float(values[logp.size(1)]),
                                     values[logp.size(1)+1:]))
            seen[i] += 1

    proof = run(arm, lane, observe)
    require(seen == list(map(len, choices)) and not (graphs and graphs.oom), 'Incomplete actor replay')
    for (i, side), trajectory in pending.items():
        trajectory[-1][0][3] = 1 if results[i]['winner'] == side else -1
    sequences, _, rollout, behavior, decisions, _ = _prepare_credit(results, list(pending.values()), 432, False, None)
    record = marker['log'][2]
    require(rollout.hexdigest() == record['rollout_sha256'] and decisions == record['decisions'],
            'Training trajectories do not reproduce the archived digest')
    return sequences, marker, dict(**proof, rollout=rollout.hexdigest(), behavior=behavior.hexdigest(),
                                   behavior_matches=behavior.hexdigest() == record['behavior_sha256'],
                                   decisions=decisions)


def synchronize(device):
    if device == 'cuda':
        torch.cuda.synchronize()


def trial(parent, host, cache, seed, mode, library):
    net = deepcopy(parent).requires_grad_(True).train()
    net.configure_indexing('padding')
    opt = native_optimizer(net, 3e-6)
    device = net.device.type
    rng = np.random.default_rng(seed)
    args = SimpleNamespace(length=16, batch=1024, bucket=True, queued_ppo=True, audit_workers=12, profile=True,
                           bf16=device == 'cuda', entropy=.003, kl_penalty=.2)
    original = learning.update
    packed = [0, 0]
    metrics, times = [], []
    synchronize(device)
    if device == 'cuda':
        torch.cuda.reset_peak_memory_stats()
    start = perf_counter()
    graph_plan = None
    if mode in ('encoder', 'preload', 'padded', 'graph'):
        layout = encoder_pack.Layout(host, cache, library)
        if mode in ('padded', 'graph'):
            graph_plan = Plan(layout, args, mode == 'graph')
    elif mode == 'union':
        layout = union_reads.Layout(host, 16, library)
    else:
        require(mode == 'dense', 'Unknown PPO layout')

    def update(model, optimizer, blocks, *pos, **kwargs):
        if mode in ('encoder', 'preload'):
            resident = kwargs['resident']
            width = resident.shapes[resident.next][1]
            ix = resident.ids[resident.next] if mode == 'preload' else None
            data = layout.gather(blocks, width, indices=ix)
            packed[0] += data[0].numel()//32
            packed[1] += data[1].numel()//36
            ctx = patch.object(model, 'forward', partial(encoder_pack.forward, model, data))
        elif mode == 'union':
            selection = layout.gather(blocks, model.device)
            packed[0] += selection[0].numel()
            ctx = union_reads.grouped(model, selection)
        else:
            ctx = nullcontext()
        with ctx:
            return original(model, optimizer, blocks, *pos, **kwargs)

    synchronize(device)
    ready = previous = perf_counter()
    with patch.object(learning, 'update', graph_plan.update if graph_plan else update):
        for _ in range(2):
            metrics.append(learning.epoch(net, opt, cache.sequences, args, rng, rl=True, resident=cache))
            check_queued_state(net, opt)
            synchronize(device)
            now = perf_counter()
            times.append(now-previous)
            previous = now
    count = sum(m['padding'][k]['allocated'] for m in metrics for k in ('board', 'actions'))
    total = graph_plan.packed if graph_plan else sum(packed) if mode != 'dense' else count
    evidence = dict(mode=mode, setup_s=ready-start, epochs_s=times, total_s=previous-start,
                    allocation_MiB=torch.cuda.max_memory_allocated()/2**20 if device == 'cuda' else None,
                    dense=count, projected=total, metrics=metrics, digest=state_digest(net, opt))
    if graph_plan:
        evidence['graph'] = graph_plan.report()
    return evidence, rng.bit_generator.state, net.eval().requires_grad_(False)


def vector(net):
    return torch.nn.utils.parameters_to_vector(net.parameters()).detach().cpu().double()


def emit(**kwargs):
    print(json.dumps(kwargs, allow_nan=False), flush=True)


@torch.inference_mode()
def probe(arm, lane, weights):
    """Check an independent set of histories using each learner's own recurrent state."""
    net = policy(arm)
    actors = {'parent': Forward(net, None, 432, optimized=True)}
    for name, vector in weights.items():
        model = deepcopy(net)
        torch.nn.utils.vector_to_parameters(vector.float(), model.parameters())
        actors[name] = Forward(model, None, 432, optimized=True)
    path, ordinary = opening_tapes.load(arm, 1-lane)
    keep = set(ordinary[::16])
    recorded = json.loads(path.with_suffix('.choices.json').read_bytes())
    seen = dict.fromkeys(keep, 0)
    report = {side: {k: [] for k in actors if k != 'dense'} for side in ('corp', 'runner')}

    def observe(frame):
        batch = [x for x in frame if x['i'] in keep]
        if not batch:
            return
        for x in batch:
            seen[x['i']] += 1
        menus = np.asarray([np.frombuffer(x['row'], '<i2', count=2)[1] for x in batch])
        values = {k: tuple(t.numpy() for t in actor.step(batch, bf16=False)[:2]) for k, actor in actors.items()}
        reference = values.pop('dense')
        for k, prediction in values.items():
            delta = errors(reference, prediction, menus)
            for side, by_model in report.items():
                by_model[k].append(delta[(menus > 1) & np.array([x['side'] == side for x in batch])])

    proof = run(arm, 1-lane, observe)
    require(all(n == len(recorded[k]) for k, n in seen.items()), 'Incomplete diagnostic history')
    for side, by_model in report.items():
        for k, entries in by_model.items():
            d = np.concatenate(entries)
            kl, tv, _, mse = d.mean(0)
            emit(probe=k, seat=side, deals=len(keep), marker=proof['marker'], voluntary=len(d),
                 mean_kl=kl, mean_tv=tv, favorites=int(d[:, 2].sum()), value_rms=mse**.5)


def main(args):
    require(args.repeat > 0 and args.repeat % 2 == 0 and 0 < args.games <= 432,
            'Use positive balanced pairs and a valid game count')
    seed = SEEDS['span-'+args.arm][args.lane]
    torch.manual_seed(seed)
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    torch.utils.deterministic.fill_uninitialized_memory = False
    device = args.device
    parent = policy(args.arm).to(device)
    sequences, marker, proof = collect(parent, args.arm, args.lane, device)
    gc.collect()
    if device == 'cuda':
        torch.cuda.empty_cache()
    sequences = sequences[:2*args.games]
    host = Resident(sequences, parent.spec, 16, 'cpu', beliefs=False)
    cache = Resident(sequences, parent.spec, 16, device, beliefs=False) if device == 'cuda' else host
    emit(arm=args.arm, lane=args.lane, games=args.games, seed=seed, proof=proof, torch=torch.__version__,
         library=sha256(args.library.read_bytes()).hexdigest(),
         device=torch.cuda.get_device_name() if device == 'cuda' else 'cpu')
    reference, hashes = None, {}
    modes = ('dense', 'union', 'encoder') if args.union else ('dense', 'encoder')
    if args.preload:
        modes = (*modes, 'preload')
    if args.graph:
        modes = ('dense', 'padded', 'graph')
    for sweep in range(args.repeat+1):
        for mode in reversed(modes) if (sweep % 2 == 1) != (args.arm == 'b') else modes:
            row, shuffle, net = trial(parent, host, cache, seed, mode, args.library)
            require(hashes.setdefault(mode, row['digest']) == row['digest'], 'Unstable repeated update')
            if args.games == 432:
                require(shuffle == marker['shuffle'] and all(
                    m['padding'] == archived['ppo']['padding'] and m['choices'] == proof['decisions']
                    for m, archived in zip(row['metrics'], marker['log'][-3:-1], strict=True)),
                    'Wrong selection, shuffle or batch shapes')
            if sweep == 0:
                if reference is None:
                    reference = {}
                reference[mode] = vector(net)
            emit(sweep=sweep, **row)
        if args.preload:
            require(hashes['preload'] == hashes['encoder'], 'Preloading changed the learner')
        if args.graph:
            require(hashes['padded'] == hashes['graph'], 'Replay changed the padded learner')
        if sweep == 0:
            base = reference['dense']
            step = base-vector(parent)
            for name, values in reference.items():
                diff = values-base
                emit(mode=name, max_weight_delta=float(diff.abs().max()),
                     relative_step_delta=float(diff.norm()/step.norm()),
                     step_cosine=float(torch.cosine_similarity(values-vector(parent), step, 0)))
    if args.probe:
        probe(args.arm, args.lane, reference)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arm', choices=('a', 'b'))
    parser.add_argument('--library', type=Path, required=True)
    parser.add_argument('--device', choices=('cpu', 'cuda'), default='cuda')
    parser.add_argument('--games', type=int, default=432)
    parser.add_argument('--lane', type=int, default=1, choices=(0, 1))
    parser.add_argument('--repeat', type=int, default=2)
    parser.add_argument('--probe', action='store_true')
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--union', action='store_true')
    modes.add_argument('--preload', action='store_true')
    modes.add_argument('--graph', action='store_true')
    main(parser.parse_args())
