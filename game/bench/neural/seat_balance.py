"""E519. Exchange whole recurrent blocks without changing a single padded minibatch shape."""
import numpy as np


def balance(groups, length=16):
    """Match opposing seat imbalances in complete 64-block batches. Do not consume any RNG.

    Exchange each block at most once. Hold one original maximum in each dimension
    in place so a successful exchange leaves both capacity and actual shape unchanged.
    Use only seat, board and menu sizes. No rewards, labels or decisions enter the fit.
    """
    n = len(groups) - int(bool(groups) and len(groups[-1]) < 64)
    if length <= 0 or any(len(g) != 64 for g in groups[:n]) or (n < len(groups) and not groups[-1]):
        raise ValueError('Expected full batches followed by an optional short batch')
    if n < 2:
        return list(groups)

    def block(pair):
        seq, start = pair
        rows = seq.rows[start:start+length]
        side = int(rows[0][4])
        if side not in (0, 1):
            raise ValueError('Missing seat')
        return max(int(r[0]) for r in rows), max(int(r[1]) for r in rows), side, sum(int(r[1]) > 1 for r in rows)

    data = np.array([[block(pair) for pair in group] for group in groups[:n]], dtype=np.int64)
    board, menu, side, active = data.transpose(2, 0, 1)
    if not active.any():
        return list(groups)
    # Integer residual of voluntary Runner choices relative to the full-batch pool.
    total = active.sum()
    runners = (side * active).sum()
    delta = active * (side * total - runners)
    diff = delta.sum(axis=1)
    free = (diff[:, None] * np.sign(delta)) > 0
    for size in (board, menu):
        free[np.arange(n), size.argmax(axis=1)] = False

    # compatible[i,j,k] means block k from batch i fits batch j.
    compatible = ((board[:, None, :] <= board.max(axis=1)[None, :, None])
                  & (menu[:, None, :] <= menu.max(axis=1)[None, :, None])
                  & free[:, None, :])
    can = compatible.any(axis=2)
    out = [list(group) for group in groups]
    for i in np.argsort(-np.abs(diff), kind='stable'):
        while diff[i]:
            choices = np.flatnonzero(can[i] & can[:, i] & (np.sign(diff) == -np.sign(diff[i])))
            if not len(choices):
                break
            j = choices[np.argmax(np.abs(diff[choices]))]
            left = np.flatnonzero(compatible[i, j])
            right = np.flatnonzero(compatible[j, i])
            # Lock an exhausted pair. Neither batch can gain new donors.
            can[i, j] = can[j, i] = False
            if not len(left) or not len(right):
                continue
            # Spend no more than the smaller residual. Both errors shrink
            # monotonically, and no batch can change its donating seat.
            count = min(len(left), len(right))
            change = delta[i, left[:count]] - delta[j, right[:count]]
            bound = min(abs(diff[i]), abs(diff[j]))
            take = np.searchsorted(np.abs(np.cumsum(change)), bound, side='right')
            if not take:
                continue
            for a, b in zip(left[:take], right[:take]):
                out[i][a], out[j][b] = out[j][b], out[i][a]
            compatible[i, :, left[:take]] = False
            compatible[j, :, right[:take]] = False
            moved = change[:take].sum()
            diff[i] -= moved
            diff[j] += moved
    return out
