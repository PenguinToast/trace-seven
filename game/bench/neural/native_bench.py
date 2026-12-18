"""Compare graph padding on the same audited inputs, actions and deals."""
import argparse
import gc
import hashlib
import json
import os
from pathlib import Path
import sys
from time import perf_counter
import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import positive
from inference import RolloutGraphs, estimate_shapes
from model import batch_rows
from native import POLICY_LIMIT, Manual, initialize, manual_schema


@torch.inference_mode()
def trial(file, exe, model, graphs, choices, audit):
    sim = Manual(file, exe, shadow=True)
    n = sim.spec['games']
    jobs = [dict(index=i, corp='net', runner='net') for i in range(n)]
    config = dict(version=2, parallel=sim.spec['parallel'], maxSteps=POLICY_LIMIT, seed=sim.spec['seed'])
    zero = torch.zeros(model.width, device=model.device)
    memory, ends = {}, {}
    shapes, policies, values = [], [], []
    if graphs:
        torch.cuda.synchronize()
        torch.cuda.reset_peak_memory_stats()
    start = perf_counter()
    with sim([], config, jobs, None) as driver:
        while driver.remaining[0]:
            reply = driver.receive(0)
            for result in reply['results']:
                i = result['i']
                if result['winner'] is None or i in ends:
                    raise ValueError('Need transcripts completely supported by the native simulator')
                ends[i] = result
                for seat in ('corp', 'runner'):
                    memory.pop((i, seat), None)
            if not reply['batch']:
                break
            seats = [(x['i'], x['side']) for x in reply['batch']]
            inputs = batch_rows([np.frombuffer(x['row'], dtype='<i2') for x in reply['batch']],
                                model.device, model.spec)
            hidden = torch.stack([memory.get(s, zero) for s in seats])
            shapes.append((len(seats), inputs[1].size(1), inputs[2].size(1)))
            with torch.autocast(model.device.type, dtype=torch.bfloat16, enabled=graphs is not None):
                logits, value, _, after = (graphs or model)(*inputs, hidden=hidden)
            memory.update(zip(seats, after.unbind(), strict=True))
            # Synchronize once per frame, like the trainer. Never train on
            # these outputs. The archived action drives every continuation.
            scores = torch.cat((logits.float(), value[:, None]), dim=1).cpu().numpy()
            policies.append(scores[:, :-1])
            values.append(scores[:, -1])
            driver.send(0, [choices[i][len(driver.trace[i])] for i, _ in seats])
    elapsed = perf_counter() - start
    if sim.trace != choices or memory or len(ends) != len(audit) or len(audit) != n:
        raise ValueError('Incomplete replay')
    for i, expected in enumerate(audit):
        end = ends[i]
        if expected != dict(deal=i, winner=end['winner'], steps=end['steps'],
                            passes=end.get('forced_passes', 0), digest=sim.digests[i]):
            raise ValueError(f'Inputs, seat, actions or outcome changed at deal {i}')
    samples = sum(sum(np.isfinite(p).sum(1) > 1) for p in policies)
    if not samples or not all(np.isfinite(v).all() for v in values):
        raise ValueError('Missing choices or invalid values')
    digest = hashlib.sha256()
    for p, v in zip(policies, values, strict=True):
        digest.update(p.tobytes())
        digest.update(v.tobytes())
    report = dict(wall_s=elapsed, games=n, games_s=n/elapsed, batches=len(shapes),
                  decisions=int(samples), decisions_s=float(samples/elapsed), digest=digest.hexdigest())
    if graphs:
        report.update(shape=estimate_shapes(shapes, compact=graphs.compact),
                      captured=len(graphs.entries), oom=sorted(graphs.oom),
                      peak_MiB=torch.cuda.max_memory_allocated()//2**20)
    return report, policies, np.concatenate(values)


def compare(reference, candidate):
    """Compare two numerical paths without letting either change the future."""
    _, left, values = reference
    _, right, other = candidate
    changed = count = 0
    tv = 0.
    for p, q in zip(left, right, strict=True):
        if (p.shape != q.shape or np.isnan(p).any() or np.isnan(q).any()
                or np.isposinf(p).any() or np.isposinf(q).any()
                or not np.array_equal(np.isfinite(p), np.isfinite(q))
                or not np.isfinite(p).any(1).all()):
            raise ValueError('Invalid or misaligned policy rows')
        active = np.isfinite(p).sum(1) > 1
        def policy(x):
            rows = x[active].astype(np.float64)
            probs = np.exp(rows - rows.max(1, keepdims=True))
            return probs / probs.sum(1, keepdims=True)
        tv += float(np.abs(policy(p)-policy(q)).sum()) / 2
        count += int(active.sum())
        changed += int((p.argmax(1) != q.argmax(1)).sum())
    if not count or values.shape != other.shape:
        raise ValueError('No voluntary choices or mismatched value rows')
    return dict(choices=count, changed=changed, mean_tv=tv/count,
                max_value_difference=float(np.abs(values-other).max()))


def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    spec = json.loads(args.file.read_bytes())
    profile = manual_schema(args.runtime, spec['forced_passes'], spec.get('live_ice', False),
                            spec.get('subroutines', False), spec.get('captions', False), spec.get('run_history', False),
                            spec.get('corp_text', False), spec.get('access_links', False),
                            spec.get('current_links', False))
    model, teacher_free = initialize(args, profile, args.device)
    model.eval()
    choices = json.loads(args.file.with_suffix('.choices.json').read_bytes())
    audit = json.loads(args.file.with_suffix('.audit.json').read_bytes())['checked']
    print(json.dumps(dict(checkpoint=hashlib.sha256(args.checkpoint.read_bytes()).hexdigest(),
                          teacher_free=teacher_free, device=args.device, profile=profile['profile'],
                          threads=os.getenv('TRACE7_POLICY_THREADS', '1'))), flush=True)
    first = None
    for compact in ([args.reverse, not args.reverse] if args.device == 'cuda' else [False]):
        graphs = RolloutGraphs(model, True, compact=compact) if args.device == 'cuda' else None
        cold = None
        for i in range(args.repeat+1):
            result = trial(args.file, args.exe, model, graphs, choices, audit)
            row = result[0]
            if cold is not None and cold != row['digest']:
                raise ValueError('Frozen replay changed within one graph setting')
            cold = row['digest']
            if first is None:
                first = result
            print(json.dumps(dict(compact=compact, trial=i, **row, **compare(first, result))), flush=True)
        del graphs
        gc.collect()
        if args.device == 'cuda':
            torch.cuda.empty_cache()


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('file', type=Path)
    p.add_argument('--exe', required=True, type=Path)
    p.add_argument('--checkpoint', required=True, type=Path)
    p.add_argument('--runtime', default='node')
    p.add_argument('--device', choices=['cpu', 'cuda'], default='cuda')
    p.add_argument('--transfer', action='store_true')
    p.add_argument('--reverse', action='store_true')
    p.add_argument('--repeat', type=positive, default=2)
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    run(p.parse_args())
