"""Check the paired E349 trial and account for concurrent work on each GPU."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import index_replicates as index
from native_interleave import timeline, require
from overlap_menu import REFERENCE, verify
import overlap_menu_plan as plan
from training_phases import slot_load, phase_load


def summarize(rows, order, slot, path):
    require(len(rows) == 3, 'Expected two complete treatments and a receipt')
    signature = verify(rows[:2], order)
    require(rows[2] == dict(order=order, cpu_smoke=False, verified=signature)
            and rows[2]['cpu_smoke'] is False, 'Missing GPU verification')
    arms = {}
    for trial in rows[:2]:
        stats = timeline(trial)
        window = dict(slot=slot, blocks=[dict(start=trial['unix_start'], end=trial['unix_end'])])
        samples = slot_load(path, [window], slot)
        require(.85*stats['seconds'] <= samples['sampled_s'] <= stats['seconds']+.1,
                'Incomplete device measurements')
        ppo = sum(sum(pair) for r in trial['runs'] for pair in r['passes'])
        require(0 < ppo < stats['learning_s'], 'Impossible total learning time')
        arms[trial['treatment']] = dict(**stats, ppo_s=ppo, samples=samples,
                                        phases=phase_load(path, trial, slot, 'events'),
                                        games_h=2*REFERENCE['games']*3600/stats['seconds'],
                                        voluntary_s=2*REFERENCE['choices']/stats['seconds'])
    return dict(slot=slot, order=order, arms=arms,
                speedup=arms['control']['seconds']/arms['menu']['seconds'])


def report(attempt):
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Expected E349')
    pinned = plan.build(check=True)
    specs, _ = plan.jobs()
    hashes = index.receipts(attempt/'campaign.log', attempt, pinned['launch'], [j['name'] for j in specs])
    devices = []
    for slot, job in enumerate(specs):
        name = job['name']
        rows = index.records(attempt, name, hashes[name])
        summary = summarize(rows, job['args'][-1], slot, attempt/'load.jsonl')
        devices.append(dict(archive=hashes[name], **summary))
    totals = {}
    for treatment in ('control', 'menu'):
        runs = [d['arms'][treatment] for d in devices]
        sums = {k: sum(r[k] for r in runs) for k in
                ('seconds', 'learning_s', 'ppo_s', 'rollout_s', 'overlap_s', 'outside_s')}
        totals[treatment] = dict(**sums, games_per_gpu_hour=4*REFERENCE['games']*3600/sums['seconds'],
                                 decisions_per_gpu_second=4*REFERENCE['choices']/sums['seconds'])
    return dict(plan=pinned, devices=devices, pooled=totals,
                note='Repeated work, excluded from unique games. The joint clock counts both '
                     'process launches, audit and credit, both PPO passes, checkpoint saves and exit. '
                     'Learning spans include staging and saving. Gate waits are excluded from PPO time.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
