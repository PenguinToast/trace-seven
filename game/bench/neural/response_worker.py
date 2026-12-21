"""E1188. Launch one verified response segment within an allocated worker."""
import argparse
import json
import os
from pathlib import Path
import sys

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import response_trial as trial
from response_plan import ACTIVE, digest, require


def resume(root, spec, origin, rival, receipt, pin):
    raw = receipt.read_bytes()
    require(digest(raw) == pin, 'Changed response publication')
    row = json.loads(raw)
    expected = trial.assignment(spec, origin, rival, False, folder=root)
    require(row['binding'] == expected and type(row['index']) is int
            and 0 <= row['index'] < expected['updates']-1
            and receipt.name == f"{row['index']:04d}.response.json", 'Wrong response segment')
    checkpoint = receipt.with_name(f"{row['index']:04d}.pt")
    require(digest(checkpoint.read_bytes()) == row['checkpoint'], 'Unverified response checkpoint')
    return checkpoint, row['checkpoint']


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('origin', choices=ACTIVE)
    cli.add_argument('runner', choices=('a1','b0'))
    cli.add_argument('--output', type=Path)
    cli.add_argument('--resume', type=Path)
    cli.add_argument('--receipt-sha')
    cli.add_argument('--smoke', action='store_true')
    args = cli.parse_args()
    source = HERE.parents[1]
    root = source.parent
    require(source == Path.cwd() and source.name == 'source', 'Run from the staged training source')
    spec = json.loads((root/'schedule.json').read_bytes())
    require(args.runner in ACTIVE[args.origin] and bool(args.resume) == bool(args.receipt_sha),
            'Wrong response inputs')
    if args.smoke:
        require(not (args.output or args.resume) and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
                and not torch.cuda.is_available(), 'Expected a CPU rehearsal only')
        import response_smoke
        torch.set_num_threads(2)
        os.environ['TRACE7_ENCODER_LIBRARY'] = str(root/'union_pack.dll')
        response_smoke.check(root, spec, args.origin, args.runner, exe=root/'trace7-sim.exe')
        return
    require(args.output and torch.cuda.device_count() == 1, 'One assigned GPU and one new output required')
    os.environ['TRACE7_ENCODER_LIBRARY'] = str(root/'libunion_pack.so')
    restart = resume(root, spec, args.origin, args.runner, args.resume, args.receipt_sha) if args.resume else None
    trial.run(root, spec, args.origin, args.runner, args.output, root/'trace7-sim', restart=restart)


if __name__ == '__main__':
    main()
