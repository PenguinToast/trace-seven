"""Build an inference-only uniform mean of a contiguous scale lane window."""
import argparse
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from model import Policy, schema
from panel import digest
from scale import LANES, assignments, sha, validate_archive, verified_block as verified, window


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
    validate_archive(experiment, spec)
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
