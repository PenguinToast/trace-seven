"""Stage just the board rows used by grouped PPO. Isolated from training.

Run compact_resident.py a or b with CUDA hidden to compare the E790
fixed-action opening on CPU. No policy update or live rollout.
"""
import argparse
import json
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from encoder_graph import Batch, capacity
from encoder_pack import Layout
from resident import Resident
from stream_fixture import require


class CompactResident(Resident):
    """For encoder_graph.Batch only. Keep all states, moves and PPO targets."""

    def __init__(self, host, representatives, device):
        device = torch.device(device)
        # The planner has already resolved all links, masks and copies.
        # Keep exactly its order including the padding representative at 0.
        # The existing loss gather also requests the first piece of every
        # observation. Keep those rows verbatim, even for partially filled
        # blocks whose final observation is repeated by the recurrent mask.
        split = len(representatives)
        board = host.board.new_empty((split + len(host.info), host.board.size(1)))
        torch.index_select(host.board, 0, representatives[:, 0].contiguous(), out=board[:split])
        torch.index_select(host.board, 0, host.info[:, 0].contiguous(), out=board[split:])
        info = host.info.clone()
        info[:, 0] = torch.arange(split, len(board))
        representatives[:, 0] = torch.arange(split, dtype=representatives.dtype)
        self.device = device
        self.board, self.info = board.to(device), info.to(device)
        for key, value in vars(host).items():
            if key not in ('board', 'info', 'device'):
                setattr(self, key, value.to(device) if torch.is_tensor(value) else value)

    def _gather(self, ix, b, a, include_labels):
        require(b == 1 and not include_labels, 'Grouped PPO requires exactly the first board row')
        return super()._gather(ix, b, a, include_labels)


def stage(host, device, library):
    """Return an encoder_pack.Layout with the same select and gather kernels.

    Build before any upload. Mutate only the new CPU plan's source addresses.
    The dense host remains available for the ordinary reference and checks.
    """
    layout = Layout(host, host, library)
    layout.cache = CompactResident(host, layout.tables[0], device)
    layout.tables = [t.to(device) for t in layout.tables]
    for key, value in vars(layout).items():
        if torch.is_tensor(value):
            setattr(layout, key, value.to(device))
    return layout


def compare(ordinary, compact, blocks):
    """Verify every representative and loss input in the requested order."""
    host = ordinary.cache
    ids = [host.index[id(s), start] for s, start in blocks]
    width = max(host.shapes[i][1] for i in ids)
    shape = (*map(int, ordinary.widths[ids].max(0)), width)
    padded = capacity(len(ids), shape)
    if padded and padded[-1] <= len(host.apos):
        shape = padded

    def inputs(layout):
        ix = torch.tensor(ids, device=layout.cache.device)
        batch = Batch(layout, ix, shape)
        rows, *loss = batch.gather(blocks, 16, False)
        return (*layout.select(ix, shape[-1], shape[:3]), *rows, *loss)

    for a, b in zip(inputs(ordinary), inputs(compact), strict=True):
        if a is not None:
            require(a.dtype == b.dtype and a.stride() == b.stride() and torch.equal(a, b),
                    'Changed grouped PPO inputs')
        else:
            require(b is None, 'Unexpected supervision')
    return bool(padded and shape == padded)


def replay(arm, library):
    from encoder_graph import CAPACITIES
    from learning import batches
    from scatter_stage import BASE, histories, SPEC

    torch.set_num_threads(1)
    sequences, evidence = histories(arm)
    host = Resident(sequences, SPEC, 16, 'cpu', beliefs=False)
    start = perf_counter()
    ordinary = Layout(host, host, library)
    middle = perf_counter()
    compact = stage(host, 'cpu', library)
    end = perf_counter()
    require(ordinary.counts == compact.counts and np.array_equal(ordinary.widths, compact.widths),
            'Changed encoder widths')
    for layout in (ordinary, compact):
        # Use the same column capacity as encoder_graph.Plan.
        layout.columns = torch.arange(max(len(layout.columns), max(map(max, CAPACITIES))))
    opts = json.loads((BASE/'control'/'graph'/(arm+'-graph')/'args.json').read_bytes())
    require(opts['bucket'] is True and opts['length'] == 16 and opts['batch'] == 1024,
            'Unexpected recurrent batch settings')
    rng = np.random.default_rng(opts['seed'])
    groups = padded = 0
    for _ in range(2):
        order = []
        for blocks in batches(sequences, 16, 1024, rng, bucket=True):
            order.extend(host.index[id(s), i] for s, i in blocks)
            padded += compare(ordinary, compact, blocks)
            groups += 1
        require(sorted(order) == list(range(len(host.index))), 'Incomplete seat histories')
    return dict(evidence, blocks=len(host.index), batches=groups, padded=padded,
                board_bytes=host.board.nbytes, compact_board_bytes=compact.cache.board.nbytes,
                pieces=compact.counts[0], cpu_plan_s=middle-start, cpu_plan_and_compaction_s=end-middle)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arm', choices=('a', 'b'))
    parser.add_argument('--encoder', type=Path, default=Path('.neural/encoder-e627/union_pack.dll'))
    args = parser.parse_args()
    print(json.dumps(replay(args.arm, args.encoder), allow_nan=False))
