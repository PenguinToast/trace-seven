"""E883 CPU worker. Invoke via cross_field.py, in the frozen E851 evaluator."""
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from time import perf_counter

import torch


def identity(data):
    return sha256(json.dumps(data, allow_nan=False, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def both_temperatures(temperature):
    # arena.play normally scales only the challenger. Scale both at the
    # logits boundary, keeping the outer temperature at 1 and all hidden
    # states and value predictions unchanged.
    def adjust(module, inputs, outputs):
        return (outputs[0].float()/temperature, *outputs[1:])
    return adjust


def bind(spec, runtime, corp, runner, config):
    return dict(policies=[corp, runner], weights=[spec['pins'][key] for key in (corp, runner)],
                evaluator=spec['reference'], source=spec['actor'], study=spec['study'],
                temperature=spec['temperature'], policy_seed=spec['seed'], runtime=runtime,
                config=config)


def validate(record, link):
    data = record['cell']
    if identity(data) != record['sha256'] or data['link'] != link:
        raise ValueError('Changed cell or evaluation conditions')
    rows = data['games']
    if len(rows) != link['config']['parallel']:
        raise ValueError('Incomplete games')
    for i, row in enumerate(rows):
        if (row['i'] != i or row.get('winner') not in ('corp', 'runner')
                or not 0 < row['steps'] <= link['config']['maxSteps'] or 'step_cap' in row
                or len(row['lists']) != 2 or len(row['schedule']) != 2):
            raise ValueError(f'Invalid game at {i}')
    return rows


def run(root, weights, through, cells, smoke):
    sys.path.insert(0, str(Path('bench/neural').resolve(strict=True)))
    import arena
    import controls
    import model
    from workers import WorkerPool
    spec = json.loads((root/f'inputs-{through}.json').read_bytes())['spec']
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    runtime = dict(bun=controls.runtime_identity('bun'), torch=str(torch.__version__), threads=1)
    if (runtime['bun']['version'] != '1.4.4' or torch.cuda.is_available() or
            controls.reference_hash() != spec['reference'] or
            sha256(Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest() != spec['actor']):
        raise ValueError('Unexpected development reference')
    profile = 'manual-compact-9-pass'
    schema = dict(model.schema(2, 'bun'), profile=profile)
    count = 4 if smoke else spec['games']
    cfg = dict(pool='dev', seed=spec['deals']+('-test' if smoke else ''), parallel=count,
               maxSteps=24000, workers=4, runtime='bun', version=2, headless=True,
               manual=True, binary=True, temperature=1., deterministic=True, groups=1)
    jobs = [dict(index=i, corp='net', runner='past') for i in range(count)]
    memo = {}

    def get(key):
        if key not in memo:
            pin = spec['pins'][key]
            raw = (weights/(pin+'.pt')).read_bytes()
            if sha256(raw).hexdigest() != pin:
                raise ValueError('Changed policy')
            policy, ckpt = model.load(BytesIO(raw), schema, torch.device('cpu'))
            if ckpt['metadata']['teacher_free'] is not True:
                raise ValueError('Unexpected policy ancestry')
            policy.register_forward_hook(both_temperatures(spec['temperature']))
            memo[key] = policy.eval()
        return memo[key]

    with WorkerPool() as pool:
        for corp, runner in cells:
            path = root/(corp+'-vs-'+runner+'.json')
            link = bind(spec, runtime, corp, runner, cfg)
            if not smoke and path.exists():
                validate(json.loads(path.read_bytes()), link)
                print('reused', corp, runner, flush=True)
                continue
            nets = dict(net=get(corp), past=get(runner))
            torch.manual_seed(spec['seed'])
            start = perf_counter()
            rows, traces = arena.play(cfg.copy(), jobs, nets, sample=True, pool=pool)
            if traces:
                raise ValueError('Unexpected training traces')
            data = dict(link=link, games=rows, seconds=perf_counter()-start)
            record = dict(cell=data, sha256=identity(data))
            validate(record, link)
            if not smoke:
                temp = path.with_suffix(f'.{os.getpid()}.partial')
                with temp.open('x') as out:
                    json.dump(record, out, allow_nan=False)
                    out.flush()
                    os.fsync(out.fileno())
                os.link(temp, path)
                temp.unlink()
            print('smoke' if smoke else 'complete', corp, runner, len(rows), round(data['seconds'], 2), flush=True)


if __name__ == '__main__':
    run(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]), json.loads(sys.argv[4]), '--smoke' in sys.argv)
