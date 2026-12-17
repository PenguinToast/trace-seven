"""Separate a change in opponents from a change in hidden-card predictions.

Neither pilot trains here. Use the same two predictors on each logged Runner
history, including the choices actually taken by the acting Runner.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from diagnose import diagnose
from inference import RolloutGraphs
from learning import Sequence
from model import load, schema
from train import reference_hash
from workers import WorkerPool


def run(args):
    os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(2)
    torch.manual_seed(17)
    torch.set_float32_matmul_precision('high')
    if args.output.exists():
        raise FileExistsError(args.output)
    spec = schema(2, args.runtime)
    paths = dict(scratch=args.scratch, imitation=args.imitation)
    snapshots = {f'older-{i+1}': path for i, path in enumerate(args.older)}
    paths.update(snapshots)
    nets = {}
    for name, path in paths.items():
        net, checkpoint = load(path, spec, 'cuda')
        if checkpoint['metadata'].get('teacher_free') is not (name != 'imitation'):
            raise ValueError('Expected independent teacher-free and imitation pilots')
        nets[name] = net
    config = dict(pool='varied', seed=args.deals, workers=args.workers, parallel=args.parallel,
                  maxSteps=3000, runtime=args.runtime, binary=True, headless=True,
                  selective=True, supervise=True, version=2, bf16=False, deterministic=True)
    report = dict(config=config, games=args.games, reference=reference_hash(), runner=args.runner,
                  pilots={k: hashlib.sha256(p.read_bytes()).hexdigest() for k, p in paths.items()},
                  against={})
    graphs = {name: RolloutGraphs(net, False) for name, net in nets.items()}
    with WorkerPool() as pool:
        for corp in snapshots or ('scratch', 'imitation', 'medium', 'guarded'):
            pilots = {'net': args.runner}
            if corp in nets and corp != args.runner:
                pilots['past'] = corp
            role = 'net' if corp == args.runner else 'past' if corp in nets else corp
            jobs = [dict(index=i, corp=role, runner='net') for i in range(args.games)]
            results, trajectories = play(config, jobs, {k: nets[v] for k, v in pilots.items()},
                                         sample=True, record=True, pool=pool,
                                         graphs={k: graphs[v] for k, v in pilots.items()})
            runners = [Sequence([t[0] for t in seq], int(seq[-1][0][3]))
                       for seq in trajectories if seq[0][0][4] == 1]
            if len(runners) != len(results) or any(not r.get('winner') for r in results):
                raise RuntimeError('Expected complete matches with a Runner history')
            # Both predictors see the same recorded inputs and actual past
            # choices. Labels stay in the row tail, outside the model input.
            pair = {k: diagnose(nets[k], runners, carry_history=True)['belief'] for k in ('scratch', 'imitation')}
            report['against'][corp] = pair
            for name, measures in pair.items():
                root = measures.get('agenda')
                if root:
                    print(corp, name, json.dumps({k: round(root[k], 4)
                          for k in ('rows', 'mean', 'prevalence', 'brier', 'constant')}), flush=True)
            del trajectories, runners
    with args.output.open('x', encoding='utf8') as out:
        json.dump(report, out, indent=2, allow_nan=False)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--scratch', type=Path, required=True)
    p.add_argument('--imitation', type=Path, required=True)
    p.add_argument('--older', type=Path, action='append', default=[],
                   help='replace the Corp field with these teacher-free opponents, in order')
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--runner', choices=['scratch', 'imitation'], required=True)
    p.add_argument('--games', type=positive, default=271)
    p.add_argument('--deals', required=True)
    p.add_argument('--workers', type=positive, default=6)
    p.add_argument('--parallel', type=positive, default=192)
    p.add_argument('--runtime', default='bun')
    run(p.parse_args())
