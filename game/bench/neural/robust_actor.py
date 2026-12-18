"""Bound voluntary actor credit before restoring each seat's total absolute weight."""
import numpy as np


LIMIT = .25


def bound_actor(sequences):
    """Transform standard advantages once per rollout, before shuffling PPO blocks.

    One scale per seat across games. Keep the critic, forced rows and the
    sign of every decision unchanged. The cap applies *before* rescaling.
    """
    groups = ([], [])
    for seq in sequences:
        a = seq.advantages
        if (not seq.rows or a is None or a.shape != (len(seq.rows),)
                or a.dtype != np.float32 or not np.isfinite(a).all()):
            raise ValueError('Expected finite FP32 advantages for a complete seat')
        # Packed observation header [board, menu, chosen, result], then acting seat.
        seat = seq.rows[0][4]
        if seat not in (0, 1) or any(r[4] != seat or r[1] < 1 for r in seq.rows):
            raise ValueError('Invalid seat trajectory or empty menu')
        active = np.fromiter((r[1] > 1 for r in seq.rows), dtype=bool, count=len(seq.rows))
        groups[seat].append((a, active))
    if not groups[0] or len(groups[0]) != len(groups[1]):
        raise ValueError('Expected both seats of every game')

    report = {}
    for name, group in zip(('corp', 'runner'), groups, strict=True):
        old = np.concatenate([a[active] for a, active in group]).astype(np.float64)
        clipped = np.clip(old, -LIMIT, LIMIT)
        l1 = float(np.abs(old).sum())
        scale = l1 / float(np.abs(clipped).sum()) if l1 else 1.
        new = (clipped * scale).astype(np.float32)
        start = 0
        for a, active in group:
            end = start + int(active.sum())
            a[active] = new[start:end]
            start = end
        # Measure the actual rounded advantages supplied to PPO.
        new = new.astype(np.float64)
        count = int(np.count_nonzero(np.abs(old) > LIMIT))
        report[name] = dict(decisions=len(old), clipped=count, limit=LIMIT, scale=scale,
                            fraction=count / len(old) if len(old) else None,
                            sign_changes=int(np.count_nonzero(np.sign(old) != np.sign(new))),
                            standard_l1=l1, actor_l1=float(np.abs(new).sum()),
                            standard_rms=float(np.sqrt(np.mean(old**2))) if len(old) else None,
                            actor_rms=float(np.sqrt(np.mean(new**2))) if len(new) else None)
    return report
