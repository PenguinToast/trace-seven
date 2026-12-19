"""CPU census of exploration opportunities on an audited compact-9 action tape.

Run from game/ with an authenticated round-zero marker and local Scratch parent.
Only the original moves advance history. The distribution changes are conditional
on these fixed observations, not a prediction of changes to complete games.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import load, STATE
from native_forward import Forward
from native_replay import replay


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


@torch.inference_mode()
def collect(path, exe, checkpoint):
    """Reconstruct the initial CPU policy, preserving separate seat histories."""
    ready = json.loads(path.with_suffix('.ready.json').read_bytes())
    source = json.loads(path.read_bytes())
    if (ready['identity']['initial'] != digest(checkpoint) or ready['log'][2]['iteration'] != 0
            or ready['log'][2]['teacher_free'] is not True or ready['log'][0]['verified'] != source['games']
            or any(ready['files'][suffix] != digest(path.with_suffix(suffix))
                   for suffix in ('.json', '.choices.json', '.audit.json'))):
        raise ValueError('Expected the authenticated initial round and its exact parent')
    spec = torch.load(checkpoint, map_location='cpu', weights_only=True)['schema']
    net, state = load(checkpoint, spec, 'cpu')
    if spec['profile'] != 'manual-compact-9-pass' or state['metadata'].get('teacher_free') is not True:
        raise ValueError('Expected compact-9 Scratch')
    actor = Forward(net.eval(), None, source['games'], optimized=True)
    keys, scores, kinds = [], [], []

    def observe(batch):
        logits = actor.step(batch, bf16=False)[0].numpy()
        for item, row in zip(batch, logits, strict=True):
            x = np.frombuffer(item['row'], dtype='<i2')
            board, n = map(int, x[:2])
            start = 4 + STATE + 32*board
            actions = x[start:start+36*n].reshape(n, 36)[:, 1]
            if (x[4] != ('corp', 'runner').index(item['side']) or not 0 < n <= len(row)
                    or np.any(actions <= 0) or not np.isfinite(row[:n]).all()
                    or not np.isneginf(row[n:]).all()):
                raise ValueError('Unexpected seat, menu or padding')
            keys.append((item['i'], x[4], x[7], x[8], n))
            scores.append(row[:n].copy())
            kinds.append(actions.copy())

    report = replay(path, exe, observe=observe)
    if (report['complete'] != source['games'] or report['rows'] != len(keys)
            or report['recovered'] or sum(k[-1] > 1 for k in keys) != ready['log'][2]['decisions']):
        raise ValueError('Expected an exact, complete original rollout')
    return report, np.asarray(keys, dtype=np.int32), np.concatenate(scores), np.concatenate(kinds)


# These are the state[3] and action[1] discriminators in encode.ts.
# Keep actions with a possible Continue separate even during the action phase.
PHASES = ('unspecified', 'mulligan', 'action', 'choice', 'access', 'start-window', 'response',
          'end-window', 'initiation', 'approach-ice', 'encounter-ice', 'movement', 'inward',
          'approach-server', 'success', 'breach', 'run-end')
CONTINUE = 12


def measure(keys, scores, kinds, *, chunk=2048):
    """Compare distribution mass and minimum resampling probability on fixed rows.

    A row contributes the positive part of p_new - p_old to each recipient
    kind. Summing it gives total variation, regardless of menu order. This
    ignores trajectory divergence and finite precision of the random draws.
    """
    import tail_policy

    if (chunk <= 0 or keys.ndim != 2 or keys.shape[1] != 5 or not len(keys)
            or keys.dtype.kind != 'i' or np.any(keys[:, 4] < 1) or np.any(keys[:, 0] < 0)
            or not np.isin(keys[:, 1], [0, 1]).all() or np.any(keys[:, 2:4] < 0)
            or np.any(keys[:, 2:4] >= len(PHASES)) or kinds.ndim != 1 or np.any(kinds <= 0)
            or scores.shape != kinds.shape or not np.isfinite(scores).all()
            or scores.dtype != np.float32 or keys[:, 4].sum() != len(scores)):
        raise ValueError('Invalid observation or menu metadata')
    starts = np.cumsum(keys[:, 4], dtype=np.int64) - keys[:, 4]
    # Avoid padding every batch to the widest outlier. No reordering until
    # after all recurrent state has been reconstructed in dispatch order.
    order = keys[:, 4].argsort(kind='stable')
    metrics = np.empty((len(keys), 7))
    for j in range(0, len(keys), chunk):
        batch = order[j:j+chunk]
        widths = keys[batch, 4]
        col = np.arange(widths[-1])
        legal = col < widths[:, None]
        index = np.where(legal, starts[batch, None] + col, 0)
        codes = np.where(legal, kinds[index], 0)
        raw = torch.from_numpy(np.where(legal, scores[index], -np.inf))
        changed = tail_policy.logits(raw)
        if (not torch.equal(changed.isfinite(), raw.isfinite())
                or not torch.equal(changed.argmax(1), raw.argmax(1))):
            raise ValueError('Treatment changed the favorite or legality')
        old = raw.double().softmax(1).numpy()
        new = changed.double().softmax(1).numpy()
        extra = np.maximum(0., new-old)
        tail = (changed > raw).numpy()
        metrics[batch] = np.column_stack((
            old.max(1) > .99, tail.any(1), (codes == CONTINUE).any(1),
            (old * tail).sum(1), (new * tail).sum(1), extra.sum(1),
            (extra * (codes == CONTINUE)).sum(1)))
    if not np.isfinite(metrics).all() or np.any(metrics[:, 5] > .0200001):
        raise ValueError('Invalid treatment mass')

    def group(mask):
        quiet, touched, _, before, after, tv, cont = metrics[mask].sum(0)
        return dict(rows=int(mask.sum()), certain=int(quiet), touched=int(touched),
                    old_mass=before, new_mass=after, tv=tv, to_continue=cont)

    result = {}
    for seat, name in enumerate(('corp', 'runner')):
        active = (keys[:, 1] == seat) & (keys[:, 4] > 1)
        phases = {PHASES[i]: group(active & (keys[:, 2] == i)) for i in np.unique(keys[active, 2])}
        result[name] = dict(all=group(active), phases=phases,
                            by_continue={k: group(active & (metrics[:, 2] == i))
                                         for i, k in enumerate(('absent', 'present'))})
    return result


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('round', type=Path)
    p.add_argument('--exe', type=Path, required=True)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--threads', type=int, default=4)
    args = p.parse_args()
    torch.set_num_threads(args.threads)
    torch.use_deterministic_algorithms(True)
    audit, *data = collect(args.round, args.exe, args.checkpoint)
    print(json.dumps(dict(audit=audit, parent=digest(args.checkpoint), simulator=digest(args.exe),
                          evidence=digest(args.round.with_suffix('.ready.json')), results=measure(*data)),
                     allow_nan=False, indent=2))
