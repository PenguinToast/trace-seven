"""Verify the frozen E255 two-pass timing experiment using only operator receipts."""
import argparse
import json
import math
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
import index_replicates as index
from replay_plan import REPLAY, ARMS, WIDTHS


def coverage(row, plan):
    """Derive the opportunities for graph reuse from the actual padded batches."""
    padding = [epoch['padding'] for epoch in row['metrics']]
    steps = [p['steps']['allocated'] for p in padding]
    updates = sum(math.ceil(n/1024) for n in steps)
    full = sum(n//1024 for n in steps)
    actions, board = (sum(p[k]['allocated'] for p in padding) for k in ('actions', 'board'))
    selected = plan['selected']
    hits, slots = plan['readout_hits'], plan['readout_slots']
    require(plan['widths'] == WIDTHS and selected and selected == [w for w in WIDTHS if w in selected]
            and plan['full'] == 1024 and plan['steps'] == sum(steps) and plan['updates'] == updates
            and plan['tails'] == updates - full and plan['action_slots'] == actions
            and type(hits) is type(slots) is int and len(selected) <= hits <= full
            and hits * min(selected) <= slots/1024 <= hits * max(selected)
            and slots % 1024 == 0 and slots <= actions, 'Changed graph coverage')
    arm, stages = row['arm'], row['stages']
    if arm == 'cast':
        data = stages['cast']
        require(set(stages) == {'cast'} and data['pairs'] == updates and data['frames'] == sum(steps)
                and data['elements'] == (board + actions) * 192
                and 0 < data['max_saved_bytes'] <= data['elements'] * 2,
                'Incomplete shared projection reads')
        return
    expected = {}
    for name, count, entries, captures in (
            ('middle', full, full * 1024 * 8, 1), ('readout', hits, slots, len(selected))):
        if arm in ('both', name):
            expected[name] = dict(calls=updates, hits=count, tails=updates-full, misses=full-count,
                                  hit_slots=entries, captures=captures)
    require(stages == expected, 'Inconsistent graph dispatch')


def benchmark(rows, slot, checkpoint):
    require(len(rows) == 6 + 4*len(ARMS), 'Expected all trials and summaries')
    source = index.capture(rows[:5], slot, checkpoint)
    plan = rows[5]['plan']
    require(source['matches_moves_capture'] and rows[5]['backend'] == 'cuda'
            and rows[5]['fit'] == 'pinned' and index.positive(rows[5]['planning_s']),
            'Changed trajectory, backend or width selection')
    samples = {k: [] for k in ARMS}
    evidence = {}
    vectors = None
    trial_rows = iter(rows[6:])
    for trial in range(3):
        for arm in (ARMS if trial != 1 else reversed(ARMS)):
            row = next(trial_rows)
            require(row['arm'] == arm and row['trial'] == trial and row['exact'] is True
                    and len(row['metrics']) == 2
                    and index.fingerprint([row['state_sha256'], row['metrics']]) == index.MOVES[slot][1],
                    'Order, model, optimizer or two-pass result changed')
            hashes = [row[k+'_sha256'] for k in index.VECTOR]
            if vectors is None:
                vectors = hashes
            require(all(map(index.sha256, hashes)) and hashes == vectors, 'Weight, optimizer or probe drift')
            require(all(index.positive(row[k]) for k in ('setup_s', 'ppo_s', 'total_s', 'peak_mib'))
                    and math.isclose(row['total_s'], row['setup_s'] + row['ppo_s']),
                    'Invalid graph timing or allocation')
            coverage(row, plan)
            require(evidence.setdefault(arm, row['stages']) == row['stages'], 'Changed routing between repeats')
            if trial:
                samples[arm].append(row)
    results = {}
    for arm, runs in samples.items():
        summary = dict(summary=arm, repeats=2, exact=True,
                       estimated_s_per_round_if_reused_four_times=median(r['ppo_s']+r['setup_s']/4 for r in runs))
        for k in ('setup_s', 'ppo_s', 'total_s'):
            summary['median_'+k] = median(r[k] for r in runs)
        require(next(trial_rows) == summary, 'Incorrect warm summary')
        results[arm] = dict(**summary, peak_mib=max(r['peak_mib'] for r in runs), stages=evidence[arm],
                            warm_ppo_s=[r['ppo_s'] for r in runs])
    return dict(slot=slot, source=source, schedule=rows[5], vectors=vectors, arms=results)


def report(attempt):
    require(attempt.parent.name == REPLAY.name, 'Expected E255')
    jobs, files, launch = index.plan(attempt.parent)
    hashes = index.receipts(attempt/'campaign.log', attempt, launch, [job['name'] for job in jobs])
    devices = []
    for slot, job in enumerate(jobs):
        name = job['name']
        checkpoint = files[index.SOURCE + ('/0000.pt' if slot else '.pt')]
        data = benchmark(index.records(attempt, name, hashes[name]), slot, checkpoint)
        devices.append(dict(job=name, archive_sha256=hashes[name], **data))
    return dict(attempt=attempt.name, devices=devices)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
