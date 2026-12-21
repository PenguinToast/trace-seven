"""E1084. Prepare E1083 graph inputs locally, time only on a free GPU.

Use export ATTEMPT OUT.npz on the CPU operator. Run bench IN.npz SHA
CHECKPOINT in the pinned game source on a CUDA worker. No deployment,
training or network operations. Charge the route upload, gather, dense
expansion and memory traffic. The baseline and candidate share resident
dense inputs. Simulator and Python overhead are outside CUDA event time.
"""
import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
from statistics import median
import sys
from tempfile import TemporaryDirectory

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model
from dual_report import require


WEIGHT = '323cb13562ae68ebb1922cae1babe2540a798a3c51bf8852fe7612f94affd9f5'
FRAMES = (0, 56, 200, 560, 680, 760)
TENSORS = ('state', 'board', 'actions', 'inverse', 'plan')


def digest(path):
    with path.open('rb') as f:
        return file_digest(f, 'sha256').hexdigest()


def gather(board, inverse, plan):
    # The final representative is zero padding, even in a full graph.
    packed = board.flatten(0, 1).index_select(0, plan[:, 0].contiguous())
    packed[:, 20:22].copy_(plan[:, 1:])
    return packed.unsqueeze(0), inverse


def route(board, packed, inverse):
    """Materialize an upper bound on H2D bytes including padded routes."""
    groups = packed.size(1)
    count = int((packed[0, :, 1] != 0).sum())
    require(0 < count < groups and len(inverse) == board.size(0)*board.size(1)
            and (packed[0, count:] == 0).all(), 'Missing zero representative')
    flat = board.flatten(0, 1)
    pad = torch.where(flat[:, 1] == 0)[0]
    require(len(pad) > 0 and (inverse[pad] == groups-1).all(), 'No padding address')
    address = torch.full((groups,), len(flat), dtype=torch.int64)
    address.scatter_reduce_(0, inverse, torch.arange(len(flat)), reduce='amin')
    require((address[:count] < len(flat)).all(), 'Unused live representative')
    address[count:] = pad[0]
    plan = torch.cat((address.int()[:, None], packed[0, :, 20:22]), dim=1)
    restore = inverse.int()
    check, _ = gather(board, restore, plan)
    require(torch.equal(check, packed), 'Route changed packed inputs')
    return restore, plan


def export(attempt, output):
    import actor_projection as probe
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Operator should use CPU')
    torch.set_num_threads(1)
    proof, samples = probe.frames(attempt)
    require(proof['rows'] == 209471 and proof['games'] == 432, 'Different replay')
    arrays = {}
    with TemporaryDirectory() as temp:
        exe = probe.inbox.build(temp)
        for k in FRAMES:
            n, inputs, layout = probe.parse(exe, samples[k])
            inverse, plan = route(inputs[1], *layout)
            arrays[str(k)] = np.array([n], dtype=np.int32)
            for label, t in zip(TENSORS, (*inputs, inverse, plan), strict=True):
                arrays[f'{k}_{label}'] = t.numpy()
    with output.open('xb') as f:
        np.savez_compressed(f, **arrays)
    pin = digest(output)
    restored = list(read(output, pin))
    require(len(restored) == len(FRAMES), 'Missing frames')
    return dict(sha256=pin, bytes=output.stat().st_size, shapes=[
        (k, n, list(rows[1].shape), rows[4].size(0)) for k, n, rows in restored])


def read(path, pin):
    require(digest(path) == pin, 'Wrong probe archive')
    with np.load(path, allow_pickle=False) as src:
        for k in FRAMES:
            n = int(src[str(k)].item())
            frame = [torch.from_numpy(src[f'{k}_{name}']) for name in TENSORS]
            state, board, actions, inverse, plan = frame
            size, width, d = board.shape
            require(32 < n <= size <= 384 and width in (160, 192) and d == 32
                    and all(t.dtype == torch.int32 for t in frame)
                    and state.shape == (size, 48) and inverse.shape == (size*width,)
                    and actions.shape == (size, 32 if width == 160 else 64, 36)
                    and plan.shape == (size*width//4, 3), 'Changed graph dimensions')
            yield k, n, frame


def benchmark(net, n, frame, stream, repeats):
    state, board, actions = [t.cuda() for t in frame[:3]]
    hidden = torch.zeros(len(board), net.width, device=board.device)
    pinned = [t.pin_memory() for t in frame[3:]]
    maps = [torch.empty_like(t, device=board.device) for t in pinned]

    def call(compact):
        layout = None
        if compact:
            for dest, source in zip(maps, pinned, strict=True):
                dest.copy_(source, non_blocking=True)
            layout = gather(board, *maps)
        return net(state, board, actions, hidden, board_layout=layout, compute_belief=False)

    # Both use frozen weights, the same catalogue computation and the
    # identical attention/GRU/readout. Only the packed layout changes.
    graphs, outputs, memory = [], [], []
    for compact in (False, True):
        for _ in range(4):
            call(compact)
        stream.synchronize()
        before = torch.cuda.memory_allocated()
        graph = torch.cuda.CUDAGraph()
        with torch.cuda.graph(graph, stream=stream):
            out = call(compact)
        graphs.append(graph)
        outputs.append(out)
        memory.append(torch.cuda.memory_allocated()-before)
    timers = [torch.cuda.Event(enable_timing=True) for _ in range(2)]
    for event in timers:
        event.record(stream)
    checks = []
    for seed in (1084, 1085):
        hidden.copy_(torch.randn(hidden.shape, generator=torch.Generator().manual_seed(seed)))
        for t in maps:
            t.zero_()
        for graph in graphs:
            graph.replay()
        legal = actions[:n, :, 1] != 0
        require(all(torch.equal(out[0][:n].isfinite(), legal) for out in outputs), 'Changed legal mask')
        x, y = [row[0][:n] for row in outputs]
        delta = [(x[legal]-y[legal]).abs().max().item()]
        delta += [(outputs[0][i][:n]-outputs[1][i][:n]).abs().max().item() for i in (1, 3)]
        checks.append(dict(max_abs=delta, changed_top=int((x.argmax(1) != y.argmax(1)).sum())))
    times = [[], []]
    for k in range(8):
        for i in ((0, 1, 1, 0) if k % 2 == 0 else (1, 0, 0, 1)):
            timers[0].record(stream)
            for _ in range(repeats):
                graphs[i].replay()
            timers[1].record(stream)
            timers[1].synchronize()
            times[i].append(timers[0].elapsed_time(timers[1])/repeats)
    return dict(rows=n, checks=checks, median_ms=list(map(median, times)), ms=times,
                graph_allocated_bytes=memory, route_bytes=sum(t.numel()*t.element_size() for t in pinned))


def bench(path, pin, checkpoint, repeats):
    require(digest(checkpoint) == WEIGHT and 1 <= repeats <= 100, 'Wrong weight or replay count')
    spec = torch.load(checkpoint, map_location='cpu', weights_only=True)['schema']
    net, _ = model.load(checkpoint, spec, 'cuda')
    net.train().requires_grad_(False)
    require(net.width == 192 and net._index_mode == 'dense' and net.relation is None, 'Different backbone')
    stream = torch.cuda.Stream()
    stream.wait_stream(torch.cuda.current_stream())
    with torch.cuda.stream(stream), torch.enable_grad(), torch.autocast('cuda', torch.bfloat16, cache_enabled=False):
        result = {k: benchmark(net, n, frame, stream, repeats) for k, n, frame in read(path, pin)}
    return dict(device=torch.cuda.get_device_name(), version=torch.__version__, frames=result)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    mode = cli.add_subparsers(dest='mode', required=True)
    create = mode.add_parser('export')
    create.add_argument('attempt', type=Path)
    create.add_argument('output', type=Path)
    run = mode.add_parser('bench')
    run.add_argument('path', type=Path)
    run.add_argument('pin')
    run.add_argument('checkpoint', type=Path)
    run.add_argument('--repeats', type=int, default=10)
    args = vars(cli.parse_args())
    fn = export if args.pop('mode') == 'export' else bench
    print(json.dumps(fn(**args), allow_nan=False))
