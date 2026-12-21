"""Run full and interrupted CPU response updates with tiny training-only subsets."""
import argparse
from contextlib import redirect_stdout
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import response_trial as trial
from specialist_smoke import equal
from response_plan import ACTIVE, generate, digest, require


def check(root, spec, parent, target, *, exe=None):
    exe = exe or (HERE.parent/'rust/target/release/trace7-sim.exe').resolve(strict=True)
    stem = parent+'-'+target

    def fit(arm, restart=None):
        output = root/(stem+'-'+arm)
        with output.with_suffix('.log').open('x', encoding='utf8') as f, redirect_stdout(f):
            end = trial.run(root, spec, parent, target, output, exe, smoke=True, restart=restart)
        rows = [json.loads((output/f'{i:04d}.response.json').read_bytes()) for i in ([1] if restart else [0, 1])]
        last = output/'0001.pt'
        require(digest(last.read_bytes()) == end == rows[-1]['checkpoint'], 'Changed response endpoint')
        return output, rows, torch.load(last, weights_only=True, map_location='cpu')

    folder, rows, expected = fit('from-start')
    require(len(rows) == 2, 'Missing response receipt')
    first = folder/'0000.pt'
    restart = (first, rows[0]['checkpoint'])
    _, repeated, actual = fit('continued', restart)
    equal(rows[-1]['proof'], repeated[-1]['proof'])
    for field in ('model', 'optimizer', 'metadata'):
        try:
            equal(expected[field], actual[field])
        except ValueError as exc:
            raise ValueError('Changed '+field+' after response restart') from exc
    equal(expected, actual)
    require(repeated[-1]['previous'] == restart[1], 'Broken restart chain')
    ages = {int(x['step']) for x in expected['optimizer']['state'].values()}
    require(len(ages) == 1, 'Uneven optimizer age')
    print(json.dumps(dict(origin=parent, opponent=target, resumed=True, age=ages.pop(),
                          decisions=[r['proof']['decisions'] for r in rows],
                          traces=[r['proof']['rollout_sha256'] for r in rows])), flush=True)


def exercise(origins):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.set_num_threads(2)
    os.environ['TRACE7_ENCODER_LIBRARY'] = str(Path('.neural/encoder-e627/union_pack.dll').resolve(strict=True))
    with TemporaryDirectory(dir='.neural') as temp:
        root = Path(temp)/'response'
        spec = generate(root)
        for origin in origins:
            for target in ACTIVE[origin]:
                check(root, spec, origin, target)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--origin', choices=ACTIVE)
    args = parser.parse_args()
    exercise([args.origin] if args.origin else list(ACTIVE))
