"""E416. Score board freezing, excluding evaluation and transfer from training clocks.

Run python -B bench/neural/encoder_results.py ATTEMPT from game/. The
operator checks the archives and recorded tensor evidence without
deserializing weights. The pinned worker verifies actual model bytes.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_recent_results as paired
from dual_report import require
import heads_replicates as heads
import queue_encoder as worker


def protocol(plan):
    require(plan.PAIRS == {'encoder-a': (577, ('control', 'frozen')),
                           'encoder-b': (587, ('frozen', 'control'))}
            and plan.ROUNDS == 16 and plan.SEEDS == {k: v[0] for k, v in plan.PAIRS.items()},
            'Changed matched board comparison')
    return heads.Study(plan.TARGET.name, 'encoder', plan.SEEDS, plan.ROUNDS, plan.EXE,
                       {'control': {}, 'frozen': {'freeze_board': True}},
                       plan.PLAN, plan.LAUNCH, plan.REFERENCE)


def check_arm(arm, perf, stats, files, study):
    evidence = perf['encoder']
    frozen = arm == 'frozen'
    n = study.rounds
    require(arm in study.arms and evidence['checked'] == n and evidence['frozen'] is frozen
            and evidence['tensors'] == 12 and evidence['parameters'] == (92 if frozen else 104)
            and len(evidence['unchanged']) == len(evidence['adam_steps']) == n
            and all(type(k) is int and 0 <= k <= 12 and (k == 12) == frozen
                    for k in evidence['unchanged']), arm+' incorrect encoder evidence')
    steps = 0
    for i, saved in enumerate(evidence['adam_steps']):
        row = json.loads(files[f'{arm}/{i:04d}.ready.json'])
        epochs = [r['ppo'] for r in row['log'] if 'ppo' in r]
        require(len(epochs) == 2, 'Missing full passes')
        # A shuffled tail still takes a full optimizer step. Each recurrent
        # block is padded to 16, with up to 64 blocks in each minibatch.
        for e in epochs:
            cells = e['padding']['steps']
            size = cells['allocated']
            require(type(size) is int and size % 16 == 0 and 0 < cells['live'] == e['steps'] <= size
                    and size - cells['live'] <= 864*15, 'Inconsistent recurrent padding')
            steps += (size + 1023)//1024
        require(type(saved) is int and saved == steps, 'Inconsistent AdamW progression')
    stats['encoder'] = evidence


def summary(repeats):
    a, b = repeats
    require(a['checkpoints']['direct'] == b['checkpoints']['direct']
            and a['opening']['rollout'] != b['opening']['rollout'] and a['order'] == b['order'][::-1]
            and all(a['controls'][k] != b['controls'][k] for k in heads.FINAL),
            'Changed parent, repeated training stream, order or development controls')
    for r in repeats:
        if r['resumed']:
            r['speed'] = None
            continue
        base, frozen = (r['training'][arm] for arm in ('control', 'frozen'))
        require(base['games'] == frozen['games'] == 6912, 'Different game budgets')
        r['speed'] = dict(games_ratio=frozen['games_per_hour']/base['games_per_hour'],
                          voluntary_ratio=frozen['decisions_per_second']/base['decisions_per_second'],
                          ppo_seconds_ratio=frozen['seconds']['epochs_s']/base['seconds']['epochs_s'])
    rows = []
    for x, y in zip(a['rows'], b['rows'], strict=True):
        key = {k: x[k] for k in ('rounds', 'seat', 'opponent', 'games')}
        require(all(y[k] == v for k, v in key.items()), 'Mismatched contrasts')
        rows.append(dict(**key, paired_pp=[x['pp'], y['pp']], mean_pp=(x['pp']+y['pp'])/2))
    return dict(repeats=repeats, summary=rows,
                note='Frozen minus control. Paired intervals condition on one training seed. '
                     'Speed ratios use frozen divided by control. Resumed pairs omit speed comparisons. '
                     'Medium+guarded excludes Past. Hard is separate.')


def report(attempt):
    import encoder_plan as plan
    study = protocol(plan)
    jobs, pins = heads.plan(attempt.parent, study=study)
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=study)
    return summary([paired.trial(attempt, job, receipts[job['name']], slot, pins, experiment=plan,
                                 protocol=study, checkpoints=(8, 16), scripts=worker.SCRIPTS, check_arm=check_arm)
                    for slot, job in enumerate(jobs)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False))
