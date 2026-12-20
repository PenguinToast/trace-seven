"""Time the E617 split on the ordinary E542 actor with frozen, audited inputs.

From game/ run python -IB bench/neural/shape_trial.py a (then b).
One disposable CUDA process per tape. Only the archived choices drive play.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import random
from statistics import median
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import _draws, _sample
from dual_report import require
from inference import RolloutGraphs
from merge_queries import errors
from native_forward import Forward
import opening_tapes
from paired_capacity import policy, run
from paired_shape import PairedGraphs, route, HEADER
from seat_graph import SeatForward
from span_plan import SEEDS


class Split(Forward):
    """Both paths use the training actor's ordinary message scatter."""
    def __init__(self, net, games):
        super().__init__(net, self.dispatch, games, optimized=True)
        self.stock = RolloutGraphs(net, True, compact=True)
        self.pair = PairedGraphs(net)

    def _pack(self, batch, slots):
        inputs = super()._pack(batch, slots)
        self.pair.layout = route([HEADER.unpack_from(x['row'])[:2] for x in batch])
        if self.pair.layout is not None:
            key, _ = self.pair.layout
            self.upload_bytes += 8 * (len(batch) + key[0] + key[3])
        return inputs

    def dispatch(self, state, board, actions, hidden):
        fn = self.stock if self.pair.layout is None else self.pair
        return fn(state, board, actions, hidden)


def draws(frames, path, seed):
    schedule = json.loads(path.read_bytes())['seed']
    recorded = [iter(x) for x in json.loads(path.with_suffix('.choices.json').read_bytes())]
    rng = {}
    uniforms, archived, widths = [], [], []
    for batch in frames:
        seats = [(row['i'], row['side']) for row in batch]
        for key in seats:
            if key not in rng:
                rng[key] = random.Random(json.dumps([seed, schedule, *key]))
        uniforms.append(_draws(seats, rng))
        archived.extend(next(recorded[i]) for i, _ in seats)
        widths.append([HEADER.unpack_from(x['row'])[1] for x in batch])
    require(all(next(it, None) is None for it in recorded), 'Missing recorded actions')
    return uniforms, np.asarray(archived), widths


def trial(actor, frames, uniform, archive):
    net = actor.model
    graphs = ((actor.stock, actor.pair) if isinstance(actor, Split)
              else (actor.captures,) if isinstance(actor, SeatForward) else (actor.graphs,))
    actor._history.zero_()
    actor.pack_s = actor.upload_bytes = 0
    net._catalog = None
    for g in graphs:
        g.fallback = g.replays = 0
    output = []
    torch.cuda.synchronize()
    start = perf_counter()
    for batch in frames:
        logits, value, hidden, _ = actor.step(batch, bf16=True)
        scores = torch.cat((logits.float().log_softmax(-1), value[:, None], hidden), 1)
        output.append(scores.cpu().numpy())
    elapsed = perf_counter() - start
    require(not any(g.oom for g in graphs) and sum(g.fallback+g.replays for g in graphs) == len(frames),
            'Graph OOM or missing frames')
    state = actor._history.cpu().numpy()
    require(np.isfinite(state).all(), 'Invalid final memory')
    digest = sha256()
    actions = []
    for arr, u in zip(output, uniform, strict=True):
        digest.update(arr)
        actions.extend(_sample(arr[:, :-1-state.shape[1]], None, None, draws=u))
    digest.update(state)
    actions = np.asarray(actions, dtype='<u4')
    return dict(seconds=elapsed, packing=actor.pack_s, upload=actor.upload_bytes,
                graphs=sum(len(g.entries) for g in graphs), dynamic=sum(g.fallback for g in graphs),
                behavior=digest.hexdigest(), answers=sha256(actions).hexdigest(),
                archive_diff=int(np.count_nonzero(archive != actions))), (output, state, actions)


def compare(base, other, widths):
    deltas = []
    memory = float(np.abs(base[1]-other[1]).max())
    for x, y, counts in zip(base[0], other[0], widths, strict=True):
        n = max(counts)
        require(x.shape == y.shape == (len(counts), n+1+base[1].shape[1]), 'Wrong readback')
        deltas.append(errors((x[:, :n], x[:, n]), (y[:, :n], y[:, n]), counts))
        hx, hy = x[:, n+1:], y[:, n+1:]
        require(np.isfinite(hx).all() and np.isfinite(hy).all(), 'Invalid readback')
        memory = max(memory, float(np.abs(hx-hy).max()))
    counts = np.concatenate(widths)
    require(all((z[2] < counts).all() for z in (base, other)), 'Illegal sampled action')
    rows = np.concatenate(deltas)
    return dict(rows=len(rows), voluntary=int((counts > 1).sum()),
                draws=int(np.count_nonzero(base[2] != other[2])), favorites=int(rows[:, 2].sum()),
                mean_tv=float(rows[:, 1].mean()), max_tv=float(rows[:, 1].max()),
                max_value=float(np.sqrt(rows[:, 3].max())), max_memory=memory)


@torch.inference_mode()
def measure(arm, repeat, variant):
    seed = SEEDS['span-'+arm][1]
    torch.manual_seed(seed)
    net = policy(arm).cuda()
    frames = []
    proof = run(arm, 1, frames.append)
    path, _ = opening_tapes.load(arm, 1)
    uniform, archive, widths = draws(frames, path, seed)
    require(len(archive) == proof['rows'], 'Incomplete frames')
    print(json.dumps(dict(arm=arm, seed=seed, proof=proof, frames=len(frames), torch=torch.__version__,
                          device=torch.cuda.get_device_name())), flush=True)
    actors = dict(base=Forward(net, RolloutGraphs(net, True, compact=True), 432, optimized=True))
    actors[variant] = {'split': Split, 'seats': SeatForward}[variant](net, 432)
    samples = {name: [] for name in actors}
    signatures = {}
    first = {}
    for i in range(repeat+1):
        for name in reversed(actors) if (i % 2 == 1) != (arm == 'b') else actors:
            actor = actors[name]
            result, evidence = trial(actor, frames, uniform, archive)
            signature = result['behavior'], result['answers']
            require(signatures.setdefault(name, signature) == signature, 'Nonrepeatable inference')
            print(json.dumps(dict(index=i, actor=name, **result)), flush=True)
            if i:
                samples[name].append(result['seconds'])
            else:
                first[name] = evidence
            del evidence
        if not i:
            for name in actors:
                if name != 'base':
                    diff = compare(first['base'], first[name], widths)
                    print(json.dumps(dict(actor=name, comparison=diff), allow_nan=False), flush=True)
                    if name == 'seats':
                        require(signatures[name] == signatures['base'], 'Seat graph changed behavior')
            first.clear()
    return dict(median_s={k: median(v) for k, v in samples.items()},
                peak_MiB=torch.cuda.max_memory_allocated()/2**20)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arm', choices=('a', 'b'))
    parser.add_argument('--repeat', type=int, default=4)
    parser.add_argument('--variant', choices=('split', 'seats'), default='split')
    args = parser.parse_args()
    require(args.repeat >= 2 and args.repeat % 2 == 0, 'Use balanced timing pairs')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    print(json.dumps(measure(args.arm, args.repeat, args.variant)))
