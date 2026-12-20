"""E738. Test a second set of live weights, cold seat histories and TS retry slots.

Uses synthetic compact rows only. From game/ run under the local E726
CUDA environment. Acquires the same device lock as the live learners.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_speed
from actor_exchange import device_lock
from local_delivery import ordered
from model import load
import ordered_actor
import play_prior
from runner_trial import plan
import scatter_session
from stream_fixture import require
from test_native_forward import request


def frame(indices, side, board, moves, title):
    batch = []
    for i in indices:
        item = request(i, side, board, moves)
        row = np.frombuffer(item['row'], dtype='<i2').copy()
        row[5] = 1
        row[7] = 2
        row[52+32*board:-board].reshape(-1, 36)[-1, :2] = title, 4
        batch.append(dict(item, row=row.tobytes()))
    return batch


def inputs():
    spec = plan()
    for arm, path in spec.parents.items():
        require(sha256(path.read_bytes()).hexdigest() == spec.fingerprints[arm], 'Different parent')
    return spec.parents


def drive(session, frames, retry):
    jobs = [dict(index=i) for i in range(432)]
    primary = session.actor(jobs)
    require(not primary._history.count_nonzero().item(), 'Primary inherited stale seats')
    trace = [[] for _ in jobs]
    outputs = []

    def step(actor, batch):
        data = actor.step(batch, bf16=True)
        outputs.append(tuple(t.cpu() for t in data[:3]))

    for batch in frames:
        step(primary, batch)
        for item in batch:
            trace[item['i']].append(0)
    outputs.append((primary._history.cpu(),))
    indices = [3, 40]
    replacement = session.actor([jobs[i] for i in indices])
    require(not replacement._history.count_nonzero().item(), 'Retry inherited stale seats')
    step(replacement, retry)
    for i in indices:
        trace[i] = [0]
    return outputs, session.finish(trace, indices)


@torch.inference_mode()
def check():
    parents = inputs()
    schema = torch.load(parents['a'], map_location='cpu', weights_only=True)['schema']
    net, _ = load(parents['a'], schema, 'cuda')
    net.eval()
    _, mask, _, _ = play_prior._training()
    title = int(mask.nonzero()[0][0])
    frames = [frame(range(216), 'runner', 102, 8, title),
              frame(range(216, 432), 'corp', 99, 6, title),
              frame(range(16), 'runner', 111, 4, title),
              frame([2, 3, 40], 'runner', 91, 2, title)]
    retry = frame(range(2), 'corp', 95, 3, title)

    def session(kind):
        return kind(actor_speed._graphs(net), actor_speed._graphs(net))

    control = session(ordered_actor.Session)
    candidate = session(scatter_session.Session)
    first = shapes = None
    receipts = {}
    for arm in 'ab':
        if arm == 'b':
            net.load_state_dict(torch.load(parents[arm], map_location='cpu', weights_only=True)['model'])
        expected, reference = drive(control, frames, retry)
        actual, receipt = drive(candidate, frames, retry)
        for xs, ys in zip(expected, actual, strict=True):
            for x, y in zip(xs, ys, strict=True):
                require(torch.equal(x, y) and torch.isfinite(x).all(), 'Changed actor output')
        for k in ('frames', 'before', 'discarded', *ordered_actor.ROUTES):
            require(receipt[k] == reference[k], 'Different recovery ledger')
        keys = [id(graph.graph) for graph in candidate.primary.tails.values()]
        if first is not None:
            require(not torch.equal(first, actual[0][0]) and keys == shapes, 'Stale model or recapture')
        first, shapes = actual[0][0], keys
        receipts[arm] = receipt['scatter']

    # The E734 hook must be baked into new captures without adjusting
    # value or hidden state. Use previously captured ordinary outputs.
    for mode in ('offer', 'common'):
        prior = play_prior.PlayPrior(schema, mode, 'cpu')
        handle_net, _ = load(parents['b'], schema, 'cuda')
        handle_net.eval()
        digest = play_prior.install(handle_net, mode)
        actor = actor_speed.OrderedForward(handle_net, 432)
        for batch, (base, value, hidden) in zip(frames, expected[:len(frames)], strict=True):
            logits, v, h, _ = actor.step(batch, bf16=True)
            target = base.clone()
            if batch[0]['side'] == 'runner':
                target[:, -1] += prior.offset[title]
            require(torch.equal(logits.cpu(), target) and torch.equal(v.cpu(), value)
                    and torch.equal(h.cpu(), hidden), 'Wrong captured prior')
        receipts[mode] = digest
    return receipts


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    with device_lock(), ordered():
        print(json.dumps(check(), allow_nan=False))
