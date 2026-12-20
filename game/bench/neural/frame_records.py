"""E747. Store writable PPO observations in one CPU allocation per frame.

Only the private training copies share memory. Wire bytes, the independent
audit, actor packing, model code and accelerator staging are unchanged.
"""


# E748. Complementary four-block orders. Both learners and both history
# critics use the same schedule. No extra updates or changes to their seeds.
ORDER = 'BAABABBA'
BLOCK = 3


def enabled(i):
    if not 0 <= i < len(ORDER)*BLOCK:
        raise ValueError('Unexpected storage crossover round')
    return ORDER[i//BLOCK] == 'B'


def retain(batch):
    import numpy as np

    raw = [item['row'] for item in batch]
    if not raw or any(type(b) is not bytes or len(b) < 8 or len(b) % 2 for b in raw):
        raise ValueError('Expected complete binary observations')
    # Each view owns a disjoint slice. Writing the choice, result or belief
    # labels must never mutate a different game or the original wire frame.
    block = np.frombuffer(bytearray().join(raw), dtype='<i2')
    start, rows = 0, []
    for b in raw:
        end = start + len(b)//2
        rows.append(block[start:end])
        start = end
    return rows


def measure(events, logs):
    """Use the second learner's save clock, never summed worker wall times."""
    from stream_fixture import require

    require(len(events) == len(logs) == 2, 'Expected paired learners')
    rounds = BLOCK*len(ORDER)
    lanes = []
    for slot, (trace, log) in enumerate(zip(events, logs)):
        saves = [e for e in trace if e['event'] == 'saved']
        require([e['index'] for e in saves] == [2*i+slot for i in range(rounds)], 'Missing update or save')
        stamps = [e['clock'] for e in saves]
        require(all(a < b for a, b in zip(stamps, stamps[1:])), 'Invalid save clock')
        timers = [r for r in log if 'total_s' in r]
        updates = [r for r in log if 'iteration' in r]
        audits = [r for r in log if 'audit_s' in r]
        lane = []
        for i, (t, u, a) in enumerate(zip(timers, updates, audits, strict=True)):
            require(u['iteration'] == i and u['teacher_free'] and u['games'] == a['verified'] == 432
                    and a['streamed'] and not a['disputed'] and len(t['epochs_s']) == 2, 'Unverified training')
            lane.append(dict(voluntary=u['decisions'], repairs=len(a['replayed']), audit_s=a['audit_s'],
                             stage_s=t['staging_s'], rollout_s=t['rollout_s'], ppo_s=sum(t['epochs_s']),
                             release_s=t['release']['unpack_s'], release_cpu_s=t['release']['unpack_cpu_s']))
        require(len(lane) == rounds, 'Missing learner row')
        lanes.append(lane)
    blocks = []
    for j in range(len(ORDER)):
        first = j*BLOCK
        last = first+BLOCK-1
        # Skip the transition. Unpack at first+1 frees the first update's
        # records, so every measured release belongs to this same mode.
        rows = [r for lane in lanes for r in lane[first+1:last+1]]
        blocks.append(dict(storage='frame' if enabled(first) else 'row',
                           games=432*len(rows), seconds=stamps[last]-stamps[first],
                           **{k: sum(r[k] for r in rows) for k in rows[0]}))
    result = dict(blocks=blocks)
    for kind in ('frame', 'row'):
        group = [b for b in blocks if b['storage'] == kind]
        totals = {k: sum(b[k] for b in group) for k in group[0] if k != 'storage'}
        result[kind] = dict(totals, games_h=totals['games']*3600/totals['seconds'],
                            decisions_s=totals['voluntary']/totals['seconds'])
    return result
