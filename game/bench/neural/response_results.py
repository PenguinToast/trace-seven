"""Check every audited response update before admitting weights to E1187.

Use the operator's signed schedule and recovered per-update receipts.
Leave response training checkpoints out of the matched-control cache.
"""
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
from native_resume import _digest, _receipt, VERSION
from response_plan import digest, parents, require, ROUNDS, SMOKE
from response_trial import assignment, commitment, RECIPE
from specialist_results import passes, positive


def check_audit(row, i, spec, actions, actual):
    proof = row['proof']
    require(all(set(proof[k]) == {'corp','runner'} for k in ('rows','decisions','by_seat'))
            and all(_digest(pin) for pin in proof['by_seat'].values())
            and len(set(proof['by_seat'].values())) == 2, 'Missing separate seat histories')
    audit = dict(iteration=i, seed=spec['seed'], rollout_sha256=proof['rollout_sha256'],
                 behavior_sha256=proof['behavior_sha256'],
                 **{k: actual[k] for k in ('checked','replayed','disputed')})
    _receipt(audit, i, spec)
    require(actual['streamed'] is True and len(actions) == spec['games']
            and all(len(ids) == len(set(ids)) and all(type(j) is int and 0 <= j < len(actions) for j in ids)
                    for ids in (audit['replayed'], audit['disputed']))
            and set(audit['disputed']) <= set(audit['replayed'])
            and all(len(t) == r['steps']-r['passes'] and all(type(j) is int and j >= 0 for j in t)
                    for t,r in zip(actions, audit['checked'], strict=True))
            and sum(proof['rows'].values()) == sum(map(len, actions))
            and sum(r['winner']=='corp' for r in audit['checked']) == row['wins']
            and all(0 < proof['decisions'][s] <= proof['rows'][s] for s in ('corp','runner')),
            'Wrong response transcript or winner')
    return audit


def check_endpoint(raw, row, audit, age):
    require(digest(raw) == row['checkpoint'], 'Unexpected response weights')
    state = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
    b = row['binding']
    meta = state['metadata']
    saved = meta['resume']
    n = row['index']+1
    cfg = saved['config']
    require(meta['response'] == b and meta['specialist'] == 'corp' and meta['proof'] == row['proof']
            and meta['teacher_free'] is saved['teacher_free'] is True and saved['audit'] == audit
            and meta['response_chain'] == row['chain']
            and all(meta[k] is v for k,v in RECIPE.items()) and saved['version'] == VERSION
            and meta['profile'] == 'manual-compact-9-pass' and saved['initial_sha256'] == b['parent']
            and saved['workload_sha256'] == b['workload'] and cfg['seed'] == b['seed']
            and cfg['epochs'] == 2 and cfg['lr'] == 3e-6 and cfg['kl_penalty'] == .2
            and cfg['entropy'] == .003 and cfg['batch'] == 1024 and cfg['length'] == 16
            and saved['device'] == ('cpu' if b['smoke'] else 'cuda') and saved['bf16'] is not b['smoke']
            and saved['next_iteration'] == n and state['step'] == 2*n
            and meta['games'] == n*len(audit['checked'])
            and {s['step'].item() for s in state['optimizer']['state'].values()} == {age},
            'Unexpected response update, optimizer age or parent')


def verify(root, schedule, origin, runner, folder, *, smoke=False):
    """Admission to the playing-strength screen always requires the full horizon."""
    return verify_prefix(root, schedule, origin, runner, folder, SMOKE[0] if smoke else ROUNDS, smoke=smoke)


def verify_prefix(root, schedule, origin, runner, folder, count, *, smoke=False):
    """A recovery prefix holds a contiguous chain and only its latest model."""
    bound = assignment(schedule, origin, runner, smoke, folder=root)
    raw = regular(root/(origin+('-smoke' if smoke else '')+'.json')).read_bytes()
    require(digest(raw) == bound['workload'], 'Wrong response registrations')
    rounds = json.loads(raw)['rounds']
    require(type(count) is int and 1 <= count <= len(rounds) == bound['updates'], 'Unexpected response horizon')
    previous = chain = bound['parent']
    age = parents(root)[origin]['adam_steps']
    witness = sha256()
    counts = Counter()
    for i, item in enumerate(rounds[:count]):
        path = folder/f'{i:04d}.json'
        spec = dict(item, parallel=2 if smoke else 384, forced_passes=True, live_ice=True,
                    subroutines=True, captions=True, access_links=True, current_links=True,
                    run_history=True, mode='policy', warmup=0)
        require(json.loads(regular(path).read_bytes()) == spec, 'Different response rollout settings')
        blobs = [regular(path.with_suffix('.'+k+'.json')).read_bytes() for k in ('response','choices','audit')]
        for data in blobs:
            witness.update(sha256(data).digest())
        row, actions, actual = map(json.loads, blobs)
        require(row['binding'] == bound and type(row['index']) is int and row['index'] == i
                and row['previous'] == previous
                and positive(row['seconds']) and _digest(row['checkpoint'])
                and row['checkpoint'] not in (previous, bound['parent'], bound['runner']),
                'Broken response checkpoint chain')
        proof = row['proof']
        audit = check_audit(row, i, spec, actions, actual)
        chain = commitment(chain, previous, i, bound, proof, audit, actions)
        require(chain == row['chain'], 'Changed response history')
        age += passes(row['training'], proof['rows']['corp'], proof['decisions']['corp'])
        counts.update(games=item['games'], corp_wins=row['wins'], decisions=proof['decisions']['corp'],
                      replayed=len(audit['replayed']), disputed=len(audit['disputed']), seconds=row['seconds'])
        previous = row['checkpoint']
    final = path.with_suffix('.pt')
    check_endpoint(regular(final).read_bytes(), row, audit, age)
    training = {k:bound[k] for k in ('parent','runner','workload','seed','teacher_free')}
    return dict(checkpoint=previous, training=dict(training, updates=count, receipt=witness.hexdigest()), age=age,
                smoke=smoke, counts=dict(counts))
