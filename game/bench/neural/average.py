"""Build an inference-only uniform mean of a contiguous scale lane window."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from model import Policy, schema
from panel import digest
from scale import LANES, stats
from train import rollout_jobs


def sha(data):
    return hashlib.sha256(data).hexdigest()


def window(experiment, lane, end, count):
    fixed = experiment['fixed']
    steps = [s for s in experiment['steps'] if s['lane'] == lane]
    if lane not in LANES or fixed.get('lane', lane) != lane or not steps or count < 1:
        raise ValueError('Expected a single available lane and a positive checkpoint count')
    anchor = fixed.get('anchor', {})
    origin = anchor.get('games', 0)
    hashes = [fixed['source'], fixed['imitation'], fixed['rival']]
    if anchor:
        hashes.extend([anchor['source'], anchor['parent'], anchor['models'][lane], anchor['past'][lane]])
    if not all(re.fullmatch('[0-9a-f]{64}', h) for h in hashes):
        raise ValueError('Missing source or ancestry fingerprint')
    # fixed.games is the rollout size. Infer the promotion interval from the plan.
    block = steps[0]['end'] - steps[0]['start']
    if (block < 1 or fixed['games'] < 1 or block % fixed['games'] or origin % block
            or end % block or end - count * block < origin):
        raise ValueError('Expected a complete window on scale block boundaries')
    for i, s in enumerate(steps):
        start = origin + i * block
        if s['start'] != start or s['end'] != start + block or s['past'] != max(0, start - block):
            raise ValueError('Noncontiguous scale lane or incorrect lagged opponent')
    stop = (end - origin) // block
    if stop > len(steps):
        raise ValueError('Endpoint outside experiment')
    return steps[stop - count:stop]


def assignments(fixed, step):
    # Recreate only the public scale schedule. This never instantiates a game.
    args = argparse.Namespace(start=step['start'], games=fixed['games'], seed=17, matched=True,
                              deals=fixed['training'], curriculum=step['curriculum'],
                              opponent='league' if step['past'] else 'self')
    return [sha(json.dumps(rollout_jobs(args, i, None), sort_keys=True).encode())
            for i in range((step['end'] - step['start']) // args.games)]


def verified(path, fixed, step, previous):
    metrics_bytes = path.with_suffix('.json').read_bytes()
    metrics = json.loads(metrics_bytes)
    name = metrics['log']
    if not re.fullmatch(re.escape(path.stem) + r'\.[0-9]+\.log', name):
        raise ValueError(f'Unexpected log name for {path}')
    log = path.with_name(name).read_bytes()
    lines = log.decode().splitlines()
    summary = stats(lines, step.get('gae', .8), step.get('pump_gae', False), step.get('main_credit'))
    block = step['end'] - step['start']
    if (any(metrics.get(k) != v for k, v in {**step, **summary}.items())
            or summary['scheduled'] != block or not 0 <= summary['incomplete'] <= .005 * block
            or assignments(fixed, step) != summary['assignments']):
        raise ValueError(f'Unverified training metrics or assignments for {path}')
    info = dict(checkpoint=path.name, games=step['end'], sha256=metrics['sha256'],
                metrics_sha256=sha(metrics_bytes), log_sha256=sha(log))
    if fixed.get('ready_ms') is not None:
        info['dispatch_sha256'] = digest(path.with_suffix('.dispatch.jsonl'))
        if info['dispatch_sha256'] != metrics.get('dispatch_sha256'):
            raise ValueError(f'Dispatch digest mismatch for {path}')
    raw = path.read_bytes()
    if sha(raw) != info['sha256']:
        raise ValueError(f'Checkpoint digest mismatch for {path}')
    state = torch.load(io.BytesIO(raw), map_location='cpu', weights_only=True)
    metadata = state['metadata']
    start = fixed.get('anchor', {}).get('games', 0)
    progress = dict(initial=fixed['progress'], fade=start + fixed['fade'], start=start)
    if (metadata.get('teacher_free') is not (step['lane'] == 'scratch')
            or metadata.get('games') != step['end'] or not state.get('optimizer')
            or 'average' in metadata or metadata.get('inference_only')
            or metadata.get('progress_schedule') != progress or metadata.get('belief_mode') != 'shared'
            or (step.get('past_style') and not metadata.get('used_past_style'))
            or (step.get('past_ice_style') and not metadata.get('used_past_ice_style'))
            or metadata.get('pump_gae', False) is not step.get('pump_gae', False)
            or metadata.get('main_credit') != step.get('main_credit')):
        raise ValueError(f'Unexpected learner ancestry for {path}')
    records = [json.loads(line) for line in lines if line.startswith('{')]
    prior = records[0]['prior_choices']
    choices = sum(r['ppo']['choices'] for r in records if 'ppo' in r)
    if ([r for r in records if 'teacher_free' in r] != [dict(metadata, games=step['start'])]
            or choices <= 0 or state['step'] != prior + choices
            or (previous is not None and prior != previous)):
        raise ValueError(f'Inconsistent learner history for {path}')
    info['step'] = state['step']
    return state, info


def accumulate(sums, weights, layout, parameters):
    if weights.keys() != layout.keys():
        raise ValueError('Checkpoint tensor keys changed')
    for k, expected in layout.items():
        x = weights[k]
        if x.shape != expected.shape or x.dtype != expected.dtype or not torch.isfinite(x).all():
            raise ValueError(f'Invalid tensor shape, dtype or values for {k}')
        if k in parameters:
            if not x.is_floating_point():
                raise ValueError(f'Cannot average non-floating parameter {k}')
            if k not in sums:
                sums[k] = x.to(torch.float64, copy=True)
            else:
                sums[k].add_(x)
        elif k not in sums:
            sums[k] = x.clone()
        elif not torch.equal(x, sums[k]):
            raise ValueError(f'Non-parameter buffer changed: {k}')


def average(run, output, lane, end, count, *, spec=None):
    if output.exists():
        raise FileExistsError(output)
    manifest = (run / 'experiment.json').read_bytes()
    experiment = json.loads(manifest)
    fixed = experiment['fixed']
    steps = window(experiment, lane, end, count)
    spec = schema(2) if spec is None else spec
    cfg = dict(fixed['config'])
    if steps[0].get('route_features'):
        cfg['route_features'] = True
    net = Policy(spec, **cfg)
    layout = net.state_dict()
    parameters = set(dict(net.named_parameters()))
    sums, inputs, common = {}, [], None
    for step in steps:
        path = run / f"{lane}-{step['end']:06d}.pt"
        state, info = verified(path, fixed, step, inputs[-1]['step'] if inputs else None)
        history = {k: v for k, v in state['metadata'].items() if k != 'games'}
        if common is None:
            common = history
        # catalog_hash covers regenerated nonpersistent buffers, including printed features.
        if (state['schema'] != spec or state['config'] != cfg or state['catalog_hash'] != net.catalog_hash
                or history != common or bool(step.get('route_features')) != bool(cfg.get('route_features'))):
            raise ValueError(f'Mixed policy schema, configuration, catalog or ancestry at {path}')
        accumulate(sums, state['model'], layout, parameters)
        inputs.append(info)
        del state
    for k in parameters:
        sums[k] = sums[k].div_(count).to(layout[k].dtype)
        if not torch.isfinite(sums[k]).all():
            raise ValueError(f'Nonfinite mean for {k}')
    net.load_state_dict(sums, strict=True)
    source = dict(method='uniform', lane=lane, start=steps[0]['start'], end=end, count=count,
                  block=end - steps[-1]['start'], inputs=inputs, experiment=experiment,
                  experiment_sha256=sha(manifest), script_sha256=digest(Path(__file__)))
    metadata = dict(common, games=end, inference_only=True, average=source)
    # Evaluation reads the last source choice counter. There is no optimizer to resume.
    result = dict(schema=spec, config=cfg, catalog_hash=net.catalog_hash, model=sums,
                  metadata=metadata, step=inputs[-1]['step'])
    with output.open('xb') as stream:
        torch.save(result, stream)
    return dict(output=str(output), sha256=digest(output), lane=lane, games=[i['games'] for i in inputs],
                step=result['step'], inference_only=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--lane', required=True, choices=LANES)
    parser.add_argument('--end', type=positive, required=True)
    parser.add_argument('--count', type=positive, default=8)
    torch.set_num_threads(1)
    print(json.dumps(average(**vars(parser.parse_args()))))
