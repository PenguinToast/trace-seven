"""E640. Decompose the E638 policy change on fixed, independent self-play histories.

From game/ run projection_effect.py E633_DIR E638_DIR [--device cuda].
No counterfactual actions are taken. All four projections see the same legal menu.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_matched
import model
from native_forward import Forward
import opening_tapes
import paired_capacity
import seat_projection
from stream_fixture import require


def decompose(dd, ds, sd, ss, numerical):
    """Rows are probability distributions. First index is body, second projection."""
    total = ss-dd
    # Average changing just the projection first and changing it last.
    local = ((ds-dd) + (ss-sd))*.5
    rest = ((sd-dd) + (ss-ds))*.5
    require(np.allclose(total, local+rest, rtol=0, atol=1e-12), 'Incomplete attribution')

    def tv(d):
        return np.abs(d).sum(1)/2

    return np.column_stack((tv(total), tv(local), tv(rest), tv(numerical-dd),
                            (local*total).sum(1), (total*total).sum(1),
                            dd.argmax(1) != ss.argmax(1), sd.argmax(1) != ss.argmax(1)))


def summary(rows):
    count, total, local, rest, numerical, component, square, changed, switch = rows.sum(0)
    require(count > 0 and square > 0 and np.isfinite(rows).all(), 'Degenerate contrast')
    rng = np.random.default_rng(640)
    sample = rows[rng.integers(len(rows), size=(4000, len(rows)))].sum(1)
    ratio = sample[:, 5]/sample[:, 6]
    return dict(games=len(rows), menus=int(count), total_tv=total/count, projection_tv=local/count,
                remaining_tv=rest/count, shared_encoder_tv=numerical/count,
                aligned_share=component/square, aligned95=np.quantile(ratio, [.025, .975]).tolist(),
                favorite_changes=int(changed), projection_switches=int(switch))


def scores(actor, other, batch, side):
    """Exchange only the penultimate linear layer. No effect on the GRU or value."""
    net = actor.model
    saved = []
    with net.policy[0].register_forward_hook(lambda _m, _x, y: saved.append(y)):
        actual = actor.step(batch, bf16=False)[0]
    x, = saved
    mask = torch.isfinite(actual)
    index = side[:, None, None].expand(-1, actual.size(1), 1)

    def project(source):
        hidden = source.policy[1](x)
        if source.runner_projection is not None:
            hidden = torch.where(side[:, None, None].bool(), source.runner_projection(x), hidden)
        raw = net.policy[3](net.policy[2](hidden))
        return raw.gather(-1, index).squeeze(-1).masked_fill(~mask, -torch.inf)

    require(torch.equal(actual, project(net)), 'Hook did not reproduce policy')
    return actual, project(other)


@torch.inference_mode()
def measure(base, root, arm, device):
    rival = 'b' if arm == 'a' else 'a'
    path, ids = opening_tapes.load(rival, 1)
    # Disjoint from E624. Exclude the curriculum's scripted lessons.
    previous = sorted(ids, key=lambda i: sha256(f'e624/{i}'.encode()).hexdigest())[:144]
    keep = sorted(set(ids)-set(previous))
    require(len(keep) > 1, 'Missing independent ordinary games')
    selected = set(keep)
    scheduled = json.loads(path.with_suffix('.choices.json').read_bytes())
    pair = seat_projection.compare(base, root, arm)
    graph = base/f'{arm}-graph'
    pair['graph'] = encoder_matched.result(graph)[0]
    encoder_matched.check_prefix(base/f'{arm}-dense', graph, 1, identical_updates=False)
    players = []
    for kind in ('dense', 'split', 'graph'):
        file = (root if kind == 'split' else base)/f'{arm}-{kind}'/'0002.pt'
        raw = file.read_bytes()
        require(sha256(raw).hexdigest() == pair[kind]['checkpoints'][-1], 'Changed endpoint')
        if not players:
            spec = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
        net, state = model.load(BytesIO(raw), spec, device)
        require((net.runner_projection is not None) == (kind == 'split')
                and state['metadata']['teacher_free'] is True, 'Wrong architecture or lineage')
        players.append(Forward(net.eval().requires_grad_(False), None, 432, optimized=True))
    dense, split, graph = players
    seen = np.zeros(432, int)
    totals = np.zeros((2, 2, 432, 9))

    def observe(frame):
        batch = [r for r in frame if r['i'] in selected]
        if not batch:
            return
        games = np.array([r['i'] for r in batch])
        h = np.stack([np.frombuffer(r['row'], '<i2', count=5) for r in batch])
        require(len(set(games)) == len(games) and (h[:, 2:4] == [-1, 0]).all()
                and h[:, 4].tolist() == [int(r['side']=='runner') for r in batch], 'Bad observation')
        seen[games] += 1
        sides = torch.as_tensor(h[:, 4].copy(), device=device, dtype=torch.long)
        dd, ds = scores(dense, split.model, batch, sides)
        ss, sd = scores(split, dense.model, batch, sides)
        numerical = graph.step(batch, bf16=False)[0]
        logits = torch.stack((dd, ds, sd, ss, numerical)).cpu().numpy().astype(float)
        mask = np.arange(dd.size(1)) < h[:, 1, None]
        require((h[:, 1] > 0).all() and (h[:, 1] <= dd.size(1)).all()
                and np.isfinite(logits[:, mask]).all() and np.isneginf(logits[:, ~mask]).all(),
                'Inconsistent legal menu')
        active = h[:, 1] > 1
        for j, temperature in enumerate((1., .6)):
            z = logits/temperature
            p = np.exp(z-np.logaddexp.reduce(z, 2, keepdims=True))
            rows = decompose(*p)
            totals[j, h[active, 4], games[active], 0] += 1
            totals[j, h[active, 4], games[active], 1:] += rows[active]

    proof = paired_capacity.run(rival, 1, observe)
    require(all(seen[i] == len(scheduled[i]) for i in keep), 'Missing recurrent steps')
    return dict(arm=arm, proof=proof, sample=keep, frames=int(seen.sum()),
                checkpoints={k: v['checkpoints'][-1] for k, v in pair.items()},
                rows={name: {seat: summary(totals[t, s, keep]) for s, seat in enumerate(('corp','runner'))}
                      for t, name in enumerate(('training', 'evaluation'))})


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base', type=Path)
    p.add_argument('root', type=Path)
    p.add_argument('--device', choices=('cpu', 'cuda'), default='cpu')
    args = p.parse_args()
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('highest')
    for arm in 'ab':
        print(json.dumps(measure(args.base, args.root, arm, args.device), allow_nan=False), flush=True)
