"""E916. Compare the start and midpoint on each midpoint's next self-play games.

From the operator game directory, use the CPU training Python with -IB,
CUDA hidden. Supply the original E859 attempt and an unused output path.
The accepted actions and outcomes are evaluation labels only.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import future_capture as frozen
from future_objective import require
import relay_referee
import relay_results

AGE = 120
GAMES = tuple(range(2, 430, 5))
COLUMNS = ('game', 'seat', 'time', 'choices', 'result', 'value', 'move', 'scale', 'mm', 'ms', 'ss')


def scores(before, current, choices, counts):
    """Chosen score and full conditional second moments, excluding padding."""
    require(before.shape == current.shape and len(counts) == len(current)
            and before.ndim == 2 and choices.shape == counts.shape == (len(current),),
            'Expected equally shaped menus')
    legal = torch.arange(current.shape[1])[None, :] < counts[:, None]
    require(((counts > 1) & (counts <= current.shape[1]) & (choices >= 0) & (choices < counts)).all()
            and torch.isfinite(before[legal]).all() and torch.isfinite(current[legal]).all()
            and torch.isneginf(before[~legal]).all() and torch.isneginf(current[~legal]).all(),
            'Illegal choice, logits or padding')
    p = current.double().softmax(-1)
    scale = current.double().masked_fill(~legal, 0.)
    move = scale - before.double().masked_fill(~legal, 0.)
    scale -= (p*scale).sum(1, keepdim=True)
    move -= (p*move).sum(1, keepdim=True)
    index = torch.arange(len(current))
    return torch.stack([move[index, choices], scale[index, choices], (p*move*move).sum(1),
                        (p*move*scale).sum(1), (p*scale*scale).sum(1)], 1)


@torch.inference_mode()
def compare(entry):
    proof, _, _, checked = entry
    all_traces = frozen.verified(entry)
    traces = [all_traces[2*g+s] for g in GAMES for s in range(2)]
    del all_traces
    module, parent = frozen.model(proof['origin'])
    _, live = frozen.model(proof['behavior'])
    require(parent.spec == live.spec and proof['origin'] != proof['behavior'], 'Changed policy schema')
    models = (parent, live)
    memories = [torch.zeros(len(traces), 192) for _ in models]
    blocks = []
    length = 16
    for t in range(0, max(map(len, traces)), length):
        active = [j for j, trace in enumerate(traces) if t < len(trace)]
        for k in range(0, len(active), 24):
            ids = active[k:k+24]
            rows, labels, take = [], [], []
            for j in ids:
                seq = traces[j][t:t+length]
                game, side = GAMES[j//2], j % 2
                result = 1 if checked[game]['winner'] == ('corp', 'runner')[side] else -1
                for i, row in enumerate(seq):
                    if row[1] > 1:
                        take.append(len(rows)+i)
                        labels.append((game, side, t+i, int(row[1]), result))
                rows.extend(seq)
                rows.extend([seq[-1]]*(length-len(seq)))
            batch = module.batch_rows(rows, 'cpu', live.spec)
            logits = []
            for net, memory in zip(models, memories, strict=True):
                policy, value, _, final = net(*batch, hidden=memory[ids], compute_belief=False)
                memory[ids] = final
                logits.append(policy[take])
            if take:
                choice = torch.tensor([int(rows[i][2]) for i in take])
                count = torch.tensor([int(rows[i][1]) for i in take])
                stats = scores(*logits, choice, count)
                # Value after the second forward is the acting midpoint's estimate.
                blocks.append(np.column_stack((labels, value[take].numpy(), stats.numpy())))
        if t % 256 == 0:
            print(proof['job'], proof['update'], t, len(active), flush=True)
    data = np.concatenate(blocks)
    data = data[np.lexsort((data[:, 2], data[:, 1], data[:, 0]))]
    expected = [(GAMES[j//2], j % 2, t) for j, seq in enumerate(traces)
                for t, row in enumerate(seq) if row[1] > 1]
    require(np.array_equal(data[:, :3], expected) and np.isfinite(data).all(), 'Incomplete voluntary history')
    return data


def main(attempt, out):
    torch.set_num_threads(2)
    require(not torch.cuda.is_available() and attempt.parent == relay_results.plan.TARGET.absolute()
            and attempt.resolve(strict=True) == attempt and out.parent == Path('.neural').resolve(strict=True)
            and not out.exists() and out.suffix == '.npz', 'Expected E859, CPU and a new private output')
    entries = relay_referee.accepted(attempt, AGE, with_policies=True)
    pairs = [json.loads(entry[1])['pairs'] for entry in entries]
    require(len(pairs[0]) >= 430 and all(pairs[0][:430] == p[:430] for p in pairs[1:]),
            'Different registration indices across learners')
    reports, rows = [], []
    for entry in entries:
        info = entry[0]
        print('Reconstructing', info, flush=True)
        reports.append(info)
        rows.append(compare(entry))
        print('Matched', len(rows[-1]), 'voluntary decisions', flush=True)
    with out.open('xb') as f:
        np.savez_compressed(f, columns=COLUMNS, receipts=json.dumps(reports, sort_keys=True),
                            **{f'lane{i}': data for i, data in enumerate(rows)})
    print(out.name, sha256(out.read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('output', type=Path)
    args = cli.parse_args()
    main(args.attempt.absolute(), args.output.absolute())
