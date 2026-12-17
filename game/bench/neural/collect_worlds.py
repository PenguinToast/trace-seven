"""Generate separate joint-belief targets from a frozen policy playing itself."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from collect import positive
from inference import RolloutGraphs
from model import load, schema
from panel import digest
from train import reference_hash
from workers import WorkerPool


def run(args):
    if args.output.exists():
        raise FileExistsError(args.output)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    os.environ['CUBLAS_WORKSPACE_CONFIG'] = ':4096:8'
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(2)
    torch.set_float32_matmul_precision('high')
    torch.manual_seed(17)
    spec = schema(2, args.runtime)
    checkpoint = digest(args.checkpoint)
    net, state = load(args.checkpoint, spec, 'cuda')
    pure = state['metadata'].get('teacher_free')
    if type(pure) is not bool:
        raise ValueError('Need a checkpoint with known ancestry')
    source = reference_hash()
    graphs = dict(net=RolloutGraphs(net, False))
    counts = Counter()
    staged = args.output.with_suffix('.partial')
    with TemporaryDirectory(dir=args.output.parent) as tmp, staged.open('xb') as out, WorkerPool() as pool:
        config = dict(pool='varied', seed=args.deals, workers=args.workers, parallel=args.parallel,
                      maxSteps=3000, runtime=args.runtime, binary=True, headless=True, selective=True,
                      version=2, bf16=False, deterministic=True, hiddenFolder=str(Path(tmp).resolve()),
                      proposals=args.proposals, profile=True)
        for start in range(0, args.games, args.batch):
            jobs = [dict(index=i, corp='net', runner='net') for i in range(start, min(args.games, start+args.batch))]
            results, history = play(config, jobs, dict(net=net), sample=True, record=True, pool=pool, graphs=graphs)
            del history
            for job, game in zip(jobs, results, strict=True):
                if not game.get('winner'):
                    raise RuntimeError(f'Incomplete game at {job["index"]}')
                data = (Path(tmp) / (str(job['index']) + '.jsonl')).read_bytes()
                counts.update(game['collection'])
                if data.count(b'\n') != game['collection']['observations']:
                    raise ValueError('Mismatched labels')
                out.write(data)
            print(json.dumps(counts), flush=True)
    if checkpoint != digest(args.checkpoint) or source != reference_hash():
        raise RuntimeError('Inputs changed during collection')
    if not counts['observations']:
        raise ValueError('No suitable training decisions')
    with staged.open('rb') as f:
        checksum = hashlib.file_digest(f, 'sha256').hexdigest()
    manifest = dict(version=2, seed=args.deals, games=args.games, proposals=args.proposals,
                    teacher_free=pure, reference=source, checkpoint=checkpoint, digest=checksum, **counts)
    with Path(str(args.output) + '.manifest.json').open('x', encoding='utf8') as f:
        json.dump(manifest, f, indent=2)
    staged.rename(args.output)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--deals', required=True)
    p.add_argument('--games', type=positive, default=813)
    p.add_argument('--batch', type=positive, default=192)
    p.add_argument('--workers', type=positive, default=5)
    p.add_argument('--parallel', type=positive, default=160)
    p.add_argument('--runtime', default='bun')
    p.add_argument('--proposals', type=positive, default=8)
    run(p.parse_args())
