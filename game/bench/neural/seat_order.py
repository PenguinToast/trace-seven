"""Reorder intact PPO batches to track the pass's voluntary Runner fraction."""

FULL = 64


def _counts(group, length):
    by_seat = [0, 0]
    for seq, start in group:
        # PPO blocks belong to one seat. A short final block has no real
        # observations in its padding, and forced rows carry no actor loss.
        rows = seq.rows[start:start + length]
        seat = int(rows[0][4])
        by_seat[seat] += sum(int(row[1]) > 1 for row in rows)
    return by_seat[1], sum(by_seat)


def reorder(groups, length=16, *, interleave=False):
    """Greedily minimize each prefix's absolute error, breaking ties by input order.

    Consume the ordinary shuffled pass once. Leave any partial tail out of
    the target, and hold batches with no actor decisions in their slots.
    Interleaving retains shuffle order within each sign of the deviation.
    Neither block membership nor order inside a batch changes.
    """
    if length <= 0:
        raise ValueError('Expected positive recurrent length')
    result = list(groups)
    pending = []
    total_runner = total = 0
    for i, group in enumerate(result):
        if len(group) != FULL:
            if i == len(result) - 1 and 0 < len(group) < FULL:
                break
            raise ValueError('Expected 64 blocks per batch except for a final partial batch')
        runner, count = _counts(group, length)
        if count:
            pending.append((i, group, runner, count))
            total_runner += runner
            total += count

    if interleave:
        from collections import deque

        # The greedy rule can leave the most one-sided groups until last.
        # Keep both sides' internal order and only compare their front groups.
        queues = [deque(), deque()]
        for index, group, runner, count in pending:
            difference = runner * total - total_runner * count
            queues[int(difference >= 0)].append((index, group, difference))
        debt = 0
        for slot, *_ in pending:
            selected = min((q for q in queues if q), key=lambda q: (abs(debt + q[0][2]), q[0][0]))
            _, result[slot], delta = selected.popleft()
            debt += delta
        return result

    used_runner = used = 0
    for slot in [item[0] for item in pending]:
        # Compare |prefix_runner / prefix_count - total_runner / total|
        # exactly. Strict improvement retains the earliest shuffled batch.
        best = 0
        for j, (_, _, runner, count) in enumerate(pending):
            size = used + count
            error = abs((used_runner + runner) * total - total_runner * size)
            if j == 0 or error * best_size < best_error * size:
                best, best_error, best_size = j, error, size
        _, result[slot], runner, count = pending.pop(best)
        used_runner += runner
        used += count
    return result
