"""Verify E839 mixed-start training before exposing either candidate to a panel.

From game/ use CPU Torch. Only persisted, audited updates are read.
Total times are sums of the native timers through saves, excluding startup,
source preparation, verifier shutdown and panels. Do not interpret a
continuation as a full game in throughput comparisons.
"""
from collections import Counter
from io import BytesIO
import json
from math import isfinite
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require, digest
from native_resume import Boundary, _receipt
from selfplay_overlap import credited_overlap
from natural_trial import ROOT, COUNT, GAMES, source, arguments, openings, read, assignment


def activity(events):
    """Only admit whole update groups. A partial, reordered or extra pass fails."""
    keys = ('arena', 'verified', 'graphs', 'iteration', 'ppo', 'ppo', 'total_s')
    require(len(events) % len(keys) == 0, 'Partial training log')
    for i in range(0, len(events), len(keys)):
        batch = events[i:i+len(keys)]
        require(all(k in row for k, row in zip(keys, batch, strict=True)), 'Changed training order')
        yield batch


def verify_credit(item, measurement, passes, actions, archived):
    cuts = dict(item['cuts'])
    proof = item['evidence']
    live = measurement['natural']
    require(len(actions) == len(archived) == GAMES and all(
        len(actions[i]) > n and actions[i][:n] == archived[i][:n] for i, n in cuts.items()),
        'Changed historical policy or missing suffix')
    require(live['subgames'] == len(cuts) and live['roots'] == proof['prefix_sha256']
            and live['excluded'] == sum(cuts.values()) == sum(proof['burn_in'].values())
            and live['observations'] + live['excluded'] == sum(map(len, actions))
            and len(cuts) <= live['continued_choices'] < live['choices'] <= live['observations']
            and live['choices'] == sum(live['by_seat'].values()) == measurement['decisions']
            and all(live['by_seat'][s] > 0 for s in ('corp', 'runner'))
            and len(passes) == 2 and all(p['steps'] == live['observations'] and p['choices'] == live['choices']
                                          and p['batches'] > 0 for p in passes),
            'Historical credit, dropped choice or incomplete pass')
    return sum(p['batches'] for p in passes)


def learner(arm, folder, batches):
    records, items = openings(arm)
    params = arguments(arm, folder)
    config = Boundary(params, params.workload.read_bytes()).config
    steps = source.AGES[arm]
    totals, saved = Counter(), []
    for i, (arena, audit, graphs, update, first, second, wall) in enumerate(batches):
        path = folder/f'{i:04d}.json'
        spec = json.loads(path.read_bytes())
        actions = json.loads(path.with_suffix('.choices.json').read_bytes())
        actual = json.loads(path.with_suffix('.audit.json').read_bytes())
        moves, old = read(records[i])
        require(spec == json.loads(records[i][0].read_bytes())
                and audit['verified'] == arena['arena']['games'] == update['games'] == GAMES
                and audit['streamed'] is actual['streamed'] is update['teacher_free'] is True
                and update['iteration'] == i and not graphs['oom'] and wall['effective_lr'] == params.lr
                and wall['ppo_no_prefill'] is True and isfinite(wall['total_s']) and wall['total_s'] > 0,
                'Different training schedule')
        live = update['natural']
        require(live['arm'] == arm and live['round'] == i and live['draw_seed'] == 100000 + params.seed,
                'Wrong new action stream')
        steps += verify_credit(items[i], update, [first['ppo'], second['ppo']], actions, moves)
        raw = path.with_suffix('.pt').read_bytes()
        saved.append(digest(raw))
        state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
        meta = state['metadata']
        checkpoint = meta['resume']
        evidence = checkpoint['audit']
        _receipt(evidence, i, spec)
        require(meta['teacher_free'] is checkpoint['teacher_free'] is True
                and meta['profile'] == 'manual-compact-9-pass' and meta['games'] == (i+1)*GAMES
                and meta['natural_starts'] == assignment.BALANCED[arm] and checkpoint['config'] == config
                and checkpoint['initial_sha256'] == source.HASHES[arm]
                and checkpoint['workload_sha256'] == source.PINS[arm]
                and checkpoint['next_iteration'] == i+1 and state['step'] == 2*(i+1)
                and {t['step'].item() for t in state['optimizer']['state'].values()} == {steps},
                'Changed starting policy, credit settings or optimizer age')
        require(evidence['rollout_sha256'] == live['rollout'] == update['rollout_sha256']
                and evidence['behavior_sha256'] == live['behavior'] == update['behavior_sha256']
                and evidence['checked'] == actual['checked']
                and all(audit[k] == evidence[k] == actual[k] for k in ('replayed', 'disputed'))
                and all(r['steps']-r['passes'] == len(t) for r, t in zip(evidence['checked'], actions, strict=True)),
                'Checkpoint disagrees with action log, rollout, PPO input or TS audit')
        overlap = credited_overlap(actions, evidence['checked'], moves, old, cuts=dict(items[i]['cuts']))
        require(overlap['common_burn_in'] == live['excluded'], 'Incorrect historical exclusion')
        totals.update(overlap)
        totals.update({k: live[k] for k in ('observations', 'choices', 'excluded', 'continued_choices',
                                            'subgames', 'only_one_active_seat')})
        totals.update(live['by_seat'])
        totals.update(games=GAMES, replayed=len(actual['replayed']),
                      disputed=len(actual['disputed']), seconds=wall['total_s'])
    require(len(set(saved)) == len(saved) > 0, 'No training or duplicate save')
    return dict(totals, checkpoints=saved, adam_steps=steps)


def report():
    learners = {}
    for arm in 'ab':
        folder = ROOT/'fit'/(arm+'-graph')
        require((folder/f'{COUNT-1:04d}.pt').is_file(), 'Incomplete training')
        events = [json.loads(s) for s in (ROOT/f'train-{arm}.log').read_bytes().splitlines()]
        batches = list(activity(events))
        require(len(batches) == COUNT, 'Incomplete training log')
        learners[arm] = learner(arm, folder, batches)
    require(len({k for row in learners.values() for k in row['checkpoints']}) == 2*COUNT, 'Repeated learners')
    return dict(learners=learners,
                totals={k: sum(v[k] for v in learners.values()) for k in learners['a']
                        if k not in ('checkpoints', 'adam_steps')})


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
