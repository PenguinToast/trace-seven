"""E1169. Reassemble the routed actor's board and move K/V in one write.

In an isolated E1153 capture use fused(incoming(graph.forward)). Only
BF16 reads of routed frames change. No hooks persist after the forward.
Run routed_kv.py [--compile-sm89] from the operator game/ with CUDA hidden
for the CPU rehearsal and E1149 workload accounting. No GPU timings.
"""
import argparse
from contextlib import ExitStack
from functools import cache
from inspect import getsource
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from textwrap import dedent
from types import MethodType
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require
from inference import bucket


# One warp copies 384 BF16 words (48 aligned vectors). Preserve repeated
# addresses in original order. Even padding receives the projection bias.
KERNEL = r"""
extern "C" __global__ void routed_kv(const uint4* board, const int* inverse,
    const uint4* moves, uint4* output, int B, int A, int groups) {
    int t = blockIdx.x * 4 + threadIdx.y;
    int col = t % (B + A), batch = t / (B + A);
    const uint4* src;
    if (col < B) {
        unsigned index = inverse[batch * B + col];
        if (index >= (unsigned)groups) { asm("trap;"); return; }
        src = board + index * 48;
    } else {
        src = moves + (batch * A + col - B) * 48;
    }
    int x = threadIdx.x;
    output[t * 48 + x] = src[x];
    if (x < 16) output[t * 48 + x + 32] = src[x + 32];
}
"""


@cache
def _kernel(device):
    require(not torch.cuda.is_current_stream_capturing(), 'Warm up the K/V join before capture')
    with torch.cuda.device(device):
        return torch.cuda._compile_kernel(KERNEL, 'routed_kv')


def _shape(n, b, a):
    require(32 < n <= 384 and bucket(n, b, a, compact=True) == (n, b, a),
            'Expected a wide compact actor bucket')


def assemble(board, inverse, moves):
    """Replace board.index_select followed by cat. Both GEMMs are unchanged."""
    require(torch.is_inference_mode_enabled() and moves.ndim == 3 and inverse.ndim == 1
            and board.device == moves.device == inverse.device and board.device.type in ('cpu', 'cuda')
            and board.dtype == moves.dtype == torch.bfloat16 and inverse.dtype == torch.int32
            and all(t.is_contiguous() and t.data_ptr() % 16 == 0 and not t.is_neg()
                    for t in (board, inverse, moves)), 'Expected aligned BF16 projections and int32 map')
    n, a, width = moves.shape
    require(n > 0 and width == 384 and inverse.numel() % n == 0, 'Unexpected K/V dimensions')
    b = inverse.numel()//n
    _shape(n, b, a)
    groups = n*b//4
    require(board.shape == (groups, width), 'Expected quarter-size routed board')
    out = moves.new_empty((n, b+a, width))
    if moves.is_cuda:
        # The raw launcher uses the current stream. Never launch onto
        # another GPU or compile on first use inside graph capture.
        require(torch.cuda.current_device() == moves.device.index, 'Wrong active CUDA device')
        _kernel(moves.device)(grid=(n*(b+a)//4, 1, 1), block=(32, 4, 1),
                              args=[board, inverse, moves, out, b, a, groups])
    else:
        # CPU specification. Copy words to preserve NaNs, signed zero and
        # every payload bit even under autocast.
        rows = board.view(torch.int16).expand(n, -1, -1)
        dst = out.view(torch.int16)
        indices = inverse.view(n, b, 1).long().expand(-1, -1, width)
        torch.gather(rows, 1, indices, out=dst[:, :b])
        dst[:, b:].copy_(moves.view(torch.int16))
    return out


@cache
def _adapt(method):
    old = """keys = self.kv(pieces).squeeze(0).index_select(0, inverse)
        kv = torch.cat((keys.view(len(x), -1, kv.size(-1)), kv), dim=1)"""
    new = """kv = _assemble(self.kv(pieces).squeeze(0), inverse, kv)"""
    source = dedent(getsource(method))
    require(source.count(old) == 1, 'Changed board K/V reconstruction')
    scope = dict(method.__globals__, _assemble=assemble)
    exec(compile(source.replace(old, new), '<routed_kv>', 'exec'), scope)
    return scope[method.__name__]


def fused(forward):
    """Wrap E1108 only while capturing an isolated actor. Leave dense calls alone."""
    def call(net, inputs, layout=None):
        if layout is None:
            return forward(net, inputs)
        require(torch.is_inference_mode_enabled() and not net.training and net.width == 192
                and tuple(net._board_reads) == (0, 2) and len(net.blocks) == 3,
                'Expected the two-read inference backbone')
        with ExitStack() as stack:
            for i in net._board_reads:
                block = net.blocks[i]
                require('forward' not in vars(block), 'Nested actor experiment')
                run = MethodType(_adapt(type(block).forward), block)
                stack.enter_context(patch.object(block, 'forward', run))
            return forward(net, inputs, layout)
    return call


def traffic(path):
    """Logical intermediate bytes, not device bandwidth or time saved."""
    import actor_ceiling as ceiling
    from actor_graph import digest
    require(digest(path) == 'e9d3bd5d0e268c1375a3c57ae779bd799eed5088e07a46caf95db707e92593ae',
            'Unexpected E1149 dispatch')
    records = ceiling.decode(json.loads(path.read_bytes()))
    require(records and records.keys() == ceiling.MIX.keys(), 'Missing E1149 replays')
    result = {}
    for name, record in records.items():
        pairs, proof = record['warm_pairs'], record['proof']
        ceiling.check_pairs(name, proof, pairs)
        calls = rows = warm = removed = peak = 0
        for key, count in proof['calls'].items():
            if key in ('narrow', 'capacity', 'dynamic'):
                continue
            shape = tuple(map(int, key.split('x')))
            _shape(*shape)
            n, b, a = shape
            samples = pairs[str((shape, True))]['warm']
            require(samples + 1 == count, 'Missing cold or warm route')
            calls += count
            rows += proof['sizes'][key]
            warm += samples
            temporary = n*b*384*2
            peak = max(peak, temporary)
            # Two reads per actor, each formerly writing and reading a
            # separate dense board K/V before writing the combined table.
            removed += samples*2*2*temporary
        result[name] = dict(calls=calls, all_calls=sum(proof['calls'].values()), rows=rows,
                            all_rows=proof['rows'], warm_calls=warm, removed_warm_bytes=removed,
                            largest_intermediate_bytes=peak)
    return result


@torch.inference_mode()
def rehearse(path):
    """Use the archived E1084 observations and the linked CPU model."""
    from actor_receive import incoming, drift, graph
    from actor_projection import policy
    with TemporaryDirectory() as folder:
        net = policy(Path(folder)).eval()
        require(graph.digest(Path(folder)/(graph.WEIGHT+'.pt')) == graph.WEIGHT, 'Changed actor weight')
    base = incoming(graph.forward)
    candidate = fused(base)
    results = {}
    with torch.autocast('cpu', dtype=torch.bfloat16, cache_enabled=False):
        for k, n, frame in graph.read(path, drift.FRAMES):
            inputs = graph.observation(n, frame)
            layout = graph.gather(frame[1], *frame[3:])
            for seed in (1084, 1085):
                obs = (*inputs, graph.memory(n, len(inputs[0]), net.width, seed))
                out = base(net, obs, layout), candidate(net, obs, layout)
                graph.compare(out, inputs[2], n)
                require(all(torch.equal(x.view(torch.int32), y.view(torch.int32))
                            for x, y in zip(*out, strict=True)), 'Changed actor output bits')
            results[k] = n
    return results


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--compile-sm89', action='store_true')
    args = cli.parse_args()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU probe only')
    torch.set_num_threads(1)
    report = dict(traffic=traffic(Path('.neural/dispatch-e1112/gpu.json')))
    if args.compile_sm89:
        from torch.cuda._utils import _nvrtc_compile
        ptx = _nvrtc_compile(KERNEL, 'routed_kv', compute_capability='89')
        require(b'.entry routed_kv' in ptx, 'Missing compiled CUDA entry')
        report['ptx_bytes'] = len(ptx)
    report['frames'] = rehearse(Path('.neural/board-e1089.npz'))
    require(not torch.cuda.is_initialized(), 'Unexpected GPU initialization')
    print(json.dumps(report))
