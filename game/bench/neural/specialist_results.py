"""Read the E842 pair commits and both specialist checkpoint chains on CPU.

Run from game/ after both 24-update fits. Each pair consumes one physical
batch. The two policies see disjoint rows and can have different AdamW ages.
"""
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from math import isfinite
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import e769_inputs as source
from native_resume import Boundary, VERSION, _digest, _receipt


SEATS = ('corp', 'runner')
COUNT, GAMES = 24, 432


def positive(x):
    return type(x) in (int, float) and isfinite(x) and x > 0


def passes(training, rows, choices):
    """Count both shuffles once and check encoder coverage before updating AdamW age."""
    epochs, graph = training['ppo'], training['encoder']
    require(type(rows) is type(choices) is int and 0 < choices <= rows and len(epochs) == 2
            and positive(training['seconds']), 'Missing specialist training')
    for p in epochs:
        pad = p['padding']
        allocated = pad['steps']['allocated']
        require(p['steps'] == pad['steps']['live'] == rows and p['choices'] == choices
                and type(allocated) is int and allocated >= rows and allocated % 16 == 0
                and type(p['batches']) is int and p['batches'] == (allocated + 1023)//1024
                and all(rows <= pad[k]['live'] <= pad[k]['allocated'] for k in ('board', 'actions'))
                and all(isfinite(p[k]) for k in ('value_mse', 'entropy', 'behavior_kl', 'clip_fraction'))
                and 0 <= p['clip_fraction'] <= 1, 'Incomplete specialist PPO pass')
    first, second = (p['padding'] for p in epochs)
    count = sum(p['batches'] for p in epochs)
    require(first['steps'] == second['steps']
            and all(first[k]['live'] == second[k]['live'] for k in ('board', 'actions'))
            and graph['eligible'] + graph['dynamic'] == count
            and 0 <= graph['dynamic'] <= count
            and (0 < graph['captures'] <= min(3, graph['eligible']) and positive(graph['capture_host_s'])
                 if graph['eligible'] else graph['captures'] == graph['capture_host_s'] == 0)
            and graph['readout'] >= sum(p['padding']['actions']['allocated'] for p in epochs)
            and 0 < graph['projected'] and graph['dense'] == sum(
                p['padding'][k]['allocated'] for p in epochs for k in ('board', 'actions')),
            'Changed specialist population or encoder coverage')
    return count


def verify_pair(pair, i, parents, spec, actions, actual):
    proof = pair['proof']
    require(pair['iteration'] == i and pair['parents'] == parents and positive(pair['total_s'])
            and all(set(d) == set(SEATS) for d in (pair['checkpoints'], pair['training'], proof['rows'],
                                                    proof['decisions'], proof['by_seat']))
            and all(_digest(k) for k in proof['by_seat'].values())
            and len(set(proof['by_seat'].values())) == 2, 'Wrong specialist pair or ancestry')
    audit = dict(iteration=i, seed=spec['seed'], rollout_sha256=proof['rollout_sha256'],
                 behavior_sha256=proof['behavior_sha256'],
                 **{k: actual[k] for k in ('checked', 'replayed', 'disputed')})
    _receipt(audit, i, spec)
    require(actual['streamed'] is True and len(actions) == spec['games']
            and all(len(ids) == len(set(ids)) and all(type(j) is int and 0 <= j < len(actions) for j in ids)
                    for ids in (audit['replayed'], audit['disputed']))
            and set(audit['disputed']) <= set(audit['replayed'])
            and all(len(t) == r['steps'] - r['passes'] and all(type(j) is int and j >= 0 for j in t)
                    for t, r in zip(actions, audit['checked'], strict=True))
            and sum(proof['rows'].values()) == sum(map(len, actions)), 'Wrong final tape or joint audit')
    return audit


def verify_save(state, seat, i, arm, pair, audit, config, age):
    meta = state['metadata']
    saved = meta['resume']
    require(meta['specialist'] == seat and meta['parents'] == pair['parents']
            and meta['proof'] == pair['proof'] and saved['audit'] == audit
            and meta['teacher_free'] is saved['teacher_free'] is True
            and all(meta[k] is True for k in ('queued_ppo', 'shared_encoder', 'catalogue_padding',
                                            'carry_adam', 'ppo_no_prefill'))
            and meta['profile'] == 'manual-compact-9-pass' and saved['version'] == VERSION
            and saved['initial_sha256'] == source.HASHES[arm] and saved['workload_sha256'] == source.PINS[arm]
            and saved['config'] == config and saved['device'] == 'cuda' and saved['bf16'] is True
            and saved['next_iteration'] == i+1 and meta['games'] == (i+1)*GAMES and state['step'] == 2*(i+1)
            and {v['step'].item() for v in state['optimizer']['state'].values()} == {age},
            'Unpaired checkpoint, wrong seat, recipe or optimizer age')


def learner(root, arm, args):
    from natural_stream import sources, read
    from selfplay_overlap import credited_overlap
    control = sources(arm)
    raw = args.workload.read_bytes()
    rounds = json.loads(raw)['rounds']
    boundary = Boundary(args, raw)
    require(boundary.workload == source.PINS[arm] and boundary.initial == source.HASHES[arm]
            and len(rounds) == COUNT, 'Changed E769 schedule or Scratch parent')
    parents = dict.fromkeys(SEATS, source.HASHES[arm])
    totals, witness = Counter(), sha256()
    by_seat = {s: Counter() for s in SEATS}
    hashes = {s: [] for s in SEATS}
    for i, item in enumerate(rounds):
        path = root/arm/f'{i:04d}.json'
        spec = dict(item, parallel=384, forced_passes=True, live_ice=True, subroutines=True, captions=True,
                    access_links=True, current_links=True, run_history=True, mode='policy', warmup=0)
        require(json.loads(path.read_bytes()) == spec and item['games'] == len(item['pairs']) == GAMES,
                'Different specialist deals or simulator')
        blobs = [path.with_suffix('.'+k+'.json').read_bytes() for k in ('pair', 'choices', 'audit')]
        for data in blobs:
            witness.update(sha256(data).digest())
        pair, actions, actual = map(json.loads, blobs)
        audit = verify_pair(pair, i, parents, spec, actions, actual)
        moves, old = read(control[i])
        overlap = credited_overlap(actions, audit['checked'], moves, old)
        totals.update(overlap)
        if i == 0:
            totals['same_at_opening_update'] = overlap['same_as_control']
        totals.update(games=GAMES, corp_wins=sum(r['winner'] == 'corp' for r in audit['checked']),
                      replayed=len(audit['replayed']), disputed=len(audit['disputed']), seconds=pair['total_s'])
        for s in SEATS:
            training = pair['training'][s]
            rows, choices = (pair['proof'][k][s] for k in ('rows', 'decisions'))
            batches = passes(training, rows, choices)
            totals.update(observations=rows, decisions=choices)
            t = by_seat[s]
            t.update(observations=rows, decisions=choices, batches=batches, seconds=training['seconds'])
            for k in ('entropy', 'behavior_kl', 'clip_fraction', 'value_mse'):
                t[k] += training['ppo'][1][k] * (rows if k == 'value_mse' else choices)
            blob = (root/(arm+'-'+s)/f'{i:04d}.pt').read_bytes()
            require(digest(blob) == pair['checkpoints'][s], 'Changed specialist checkpoint')
            verify_save(torch.load(BytesIO(blob), weights_only=True, map_location='cpu'), s, i, arm, pair,
                        audit, boundary.config, source.AGES[arm]+t['batches'])
            hashes[s].append(pair['checkpoints'][s])
        parents = pair['checkpoints']
    learners = {}
    for s, t in by_seat.items():
        second = {k: t.pop(k)/t['decisions'] for k in ('entropy', 'behavior_kl', 'clip_fraction')}
        second['value_mse'] = t.pop('value_mse')/t['observations']
        learners[s] = dict(t, epoch2=second, checkpoints=hashes[s], adam_steps=source.AGES[arm]+t['batches'])
    return learners, dict(totals, pair_choices_audit_sha256=witness.hexdigest())


def report():
    from specialist_trial import ROOT, arguments
    fit = ROOT/'fit'
    require(all((fit/a/f'{COUNT-1:04d}.pair.json').is_file() for a in 'ab'), 'Incomplete specialist fits')
    learners, physical = {}, {}
    for arm in 'ab':
        learners[arm], physical[arm] = learner(fit, arm, arguments(arm, fit/arm))
    require(len({k for p in learners.values() for t in p.values() for k in t['checkpoints']}) == 4*COUNT,
            'Repeated specialist checkpoint')
    return dict(learners=learners, physical=physical,
                totals={k: sum(p[k] for p in physical.values()) for k in physical['a']
                        if k != 'pair_choices_audit_sha256'})


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
