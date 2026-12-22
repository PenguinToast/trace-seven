"""E1250. Compare later Reach preferences on the E1249 early and close prefixes.

Use the frozen policy to replay each prefix once. The new policy only reads
its own observations. No action, reply or win from a fork enters the GRU.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_panels
from checkpoint_window import regular, require
from controls import reference_hash, runtime_identity
from turn_field import policy
from turn_precision import summarize
from turn_scale import replay, verify
from turn_scale_score import contrast, support
import turn_stakes as study
import turn_stakes_score as scores

SELECTED = '453dfa7fbb1a4d44219a352def80c6f66b89170f22917f191ca176c95d2f759e'
START = '00dfd0747c45947251411851b217812f3df75641d7d3e9b6b2fc0a505ee415be'


def endpoints(attempt, pin):
    field = circuit_panels.study(reach=True)
    zero = regular(field.root/'through-0.json').read_bytes()
    final = regular(field.root/'through-240.json').read_bytes()
    require(sha256(regular(attempt/'selection.json').read_bytes()).hexdigest() == SELECTED
            and sha256(zero).hexdigest() == START and sha256(final).hexdigest() == pin,
            'Unexpected Reach cohort')
    before, after = json.loads(zero), json.loads(final)
    require(all(before[k] == after[k] for k in ('controls','reference','linux_reference'))
            and after['reference'] == field.reference() and after['linux_reference'] == field.plan.REFERENCE,
            'Wrong Reach evaluation')
    points, _ = circuit_panels.weights(attempt, 240, field)
    for (job,lane,age),(_,digest) in points.items():
        require(after['panels'][job][f'{lane}-{age}']['sha'] == digest, 'Observer not verified')
    result = {}
    for i,grid in enumerate('ab'):
        name, lane = 'reach-'+grid, f'lane{i}'
        require(points[name,lane,0][1] == study.RUNNERS[grid] ==
                before['panels'][name][lane+'-0']['sha'], 'Different initial model')
        result[grid] = points[name,lane,240][1]
    return field.root/'weights', result


def initial(row):
    """The original policy's distribution was recorded before any fork."""
    root = row['root']
    if not root:
        return row
    p,q = root['probs']
    require(0 <= min(p,q) and 0 < p+q <= 1.000001, 'Missing old policy mass')
    return dict(row, observer=dict(probs=[p,q], mass=p+q, conditional=q/(p+q), greedy=root['greedy']))


def batch(worker, actor, observer, grid, arm, offset, record, baseline=False):
    # No real outcomes enter the prefix worker or either policy.
    rows = replay(worker, actor, observer, study.config(grid, arm, offset), baseline=baseline)
    verify(rows, record['rows'])
    values = []
    for i, r in enumerate(rows):
        outcomes = [record['rows'][i]['actual'], *(s[i]['actual'] for s in record['repeats'])]
        values.append(contrast(initial(r), r, outcomes))
    return rows, values


def run(attempt, output, reach, pins):
    require(not os.path.lexists(output) and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and not torch.cuda.is_available(), 'New CPU output required')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(1249)
    folder, models = endpoints(attempt, reach)
    directory = folder.parent.parent
    bun = shutil.which('bun')
    require(bun and reference_hash() == study.REFEREE, 'Wrong reference')
    cells = [(g,a) for g in 'ab' for a in study.ARMS_BY_TIME]
    proofs = dict(zip(cells, pins, strict=True))
    source = None
    for (g,a), digest in proofs.items():
        _, stamp = scores.read(directory,g,a,digest)
        require((source is None or stamp == source) and runtime_identity(bun) == stamp['runtime']
                and str(torch.__version__) == stamp['torch'] and all(
                    sha256(regular(study.HERE/f).read_bytes()).hexdigest() == h
                    for f,h in stamp['code'].items()), 'Changed E1249 inputs')
        source = stamp
    values, observed = {}, {a:[] for a in study.ARMS_BY_TIME}
    receipts = {}
    with study.engine(bun, 'turn_prefix.ts') as worker:
        for grid in 'ab':
            base, _, _ = study.load(grid)
            pin = models[grid]
            observer = policy(folder/(pin+'.pt'), pin, 'manual-compact-9-pass')
            require(base.spec == observer.spec, 'Changed schema')
            for arm in study.ARMS_BY_TIME:
                root = directory/f'turn-stakes-e1249-{grid}-{arm}'
                raw = regular(root/'result.json').read_bytes()
                require(sha256(raw).hexdigest() == proofs[grid,arm], 'Changed evidence')
                inventory = json.loads(raw)['files']
                for offset in range(0,144,study.BATCH):
                    name = f'{offset}.json'
                    raw = regular(root/name).read_bytes()
                    require(sha256(raw).hexdigest() == inventory[name], 'Changed outcomes')
                    rows, stats = batch(worker,base,observer,grid,arm,offset,json.loads(raw))
                    observed[arm].extend(rows)
                    receipts[f'{grid}-{arm}-{offset}'] = sha256(study.encode(rows)).hexdigest()
                    for row,stat in zip(rows,stats,strict=True):
                        key = grid,row['index'],row['corp'],arm
                        require(key not in values, 'Duplicate prefix')
                        values[key] = stat
                    print(grid, arm, offset+study.BATCH, flush=True)
    result = dict(reach=reach, stakes=pins, observers=models, receipts=receipts, support={}, panels={})
    for arm,rows in observed.items():
        require(len(rows) == 864, 'Incomplete grid')
        result['support'][arm] = dict(start=support(list(map(initial,rows))), final=support(rows))
    for k, rivals in [('all',study.FIELD),('transfer',study.FIELD[:2]),*((f,(f,)) for f in study.FIELD)]:
        items = []
        for g in 'ab':
            for i in range(144):
                for f in rivals:
                    x,y = (values[g,i,f,a]['gain_pp'] for a in study.ARMS_BY_TIME)
                    items.append((i,dict(early=x, close=y, difference=y-x)))
        result['panels'][k] = summarize(items)
    require(reference_hash() == study.REFEREE and models == endpoints(attempt,reach)[1], 'Changed inputs')
    print('Verified', study.save(output,result))


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('output', type=Path)
    cli.add_argument('reach')
    cli.add_argument('pins', nargs=4)
    run(**vars(cli.parse_args()))
