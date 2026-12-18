"""Recover pre-action forecasts on the two E195c Scratch self-play rotations.

Run from game/ with --exe SIM --runtime BUN --out NEW_DIRECTORY.
Each policy advances on its private history. Keep only forecasts and
scalar diagnostics, in simulator order, after the complete TS digest
check. Never pass the other seat's forecast back to the network.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from critic_focus import PARENT, PINS, SOURCE
from model import batch_rows, load
from native import SEATS, manual_schema
from native_replay import replay
from panel import digest


INPUTS = {**PINS,
          SOURCE / '0001.json': 'b0c5028857e57f219e262a23798303b53ce17eb1ecfbb9d8b4f38666b8211669',
          SOURCE / '0001.choices.json': '18200b444fcf972b09a94948aa5eb480f7ce3217feb2d2c2af6cf9b4e7b4cb4e',
          SOURCE / '0001.audit.json': '5c82dcb9a52a843815fe4f828e0e4e4b0fd283eab2d8cd735c6795856939c0bf'}
FIELDS = ['seat', 'actions', 'value', 'logit_score_squared', 'max_probability']


@torch.inference_mode()
def capture(net, path, exe, *, observer=None):
    actions = json.loads(path.with_suffix('.choices.json').read_bytes())
    n = len(actions)
    histories = torch.zeros(2*n, net.width)
    rows = [[] for _ in actions]
    net.eval()

    def observe(batch):
        observations = [np.frombuffer(x['row'], dtype='<i2') for x in batch]
        slots = [2*x['i'] + SEATS.index(x['side']) for x in batch]
        if len({j//2 for j in slots}) != len(batch) or any(
                row[4] != j % 2 or row[2] != -1 or row[3] != 0
                for j, row in zip(slots, observations, strict=True)):
            raise ValueError('Invalid private observation')
        inputs = batch_rows(observations, 'cpu', net.spec)
        logits, value, _, memory = net(*inputs, hidden=histories[slots], compute_belief=False)
        histories[slots] = memory
        prob = logits.softmax(1)
        # The accepted move is consulted only after inference. The squared
        # norm of grad_log_pi with respect to logits is an offline diagnostic.
        picked = [actions[j//2][len(rows[j//2])] for j in slots]
        if observer is not None:
            observer(slots, prob, picked, [int(row[1]) for row in observations])
        norm = 1 - 2*prob[torch.arange(len(slots)), picked] + prob.square().sum(1)
        summaries = torch.stack((value, norm.clamp_min(0.), prob.amax(1)), dim=1).tolist()
        for j, row, scores in zip(slots, observations, summaries, strict=True):
            rows[j//2].append([j%2, int(row[1]), *scores])

    proof = replay(path, exe, observe=observe)
    if proof['complete'] != n or [len(r) for r in rows] != list(map(len, actions)):
        raise ValueError('Incomplete or changed replay')
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    return dict(proof=proof, fields=FIELDS,
                games=[dict(win=SEATS.index(r['winner']), rows=g) for r, g in zip(audit, rows, strict=True)])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--runtime', required=True)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    torch.set_num_threads(3)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    if any(digest(p) != pin for p, pin in INPUTS.items()):
        raise ValueError('Changed E195c inputs')
    schema = manual_schema(args.runtime, True, live_ice=True, subroutines=True, captions=True,
                           run_history=True, access_links=True, current_links=True)
    net, state = load(PARENT, schema, 'cpu')
    if state['metadata'].get('teacher_free') is not True or schema['profile'] != 'manual-compact-9-pass':
        raise ValueError('Expected teacher-free compact 9 policy')
    args.out.mkdir()
    for i in range(2):
        path = SOURCE / f'{i:04}.json'
        data = capture(net, path, args.exe)
        data.update(inputs={p.as_posix(): sha for p, sha in INPUTS.items()},
                    versions=dict(simulator=digest(args.exe), torch=torch.__version__,
                                  **{f: digest(Path(__file__).with_name(f)) for f in
                                     ('model.py', 'native.py', 'native_replay.py', 'paired_forecast.py')}))
        dest = args.out / path.name
        with dest.open('x') as out:
            json.dump(data, out, allow_nan=False, separators=(',', ':'))
        print(json.dumps(dict(**data['proof'], sha256=digest(dest))), flush=True)


if __name__ == '__main__':
    main()
