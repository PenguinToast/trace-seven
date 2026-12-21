"""E1061. Standalone compact-9 actor operand parity and optional CUDA timing.

python -IB numeric_lookup.py                 # CPU bit checks, no timing
python -IB numeric_lookup.py --cuda          # explicit GPU opt-in

Use the same Torch CUDA build as compact_packet.py. Synthetic int32 inputs
represent the signed 16-bit words after scatter. Check both sparse values
and a signed range sweep. Time only the three BF16 Linear inputs, excluding
table setup, input validation, scatter, the projections and all training.
"""
import argparse
import json
from statistics import median

import torch


# inference.bucket(compact=True) through the primary actor's 384 slots.
SIZES = {(160, 32): (1, 4, 8, 16, 32, 64, 96, 128, 192, 256, 384),
         (192, 64): (16, 64, 128, 192, 256, 384)}
SHAPES = tuple((n, b, a) for (b, a), sizes in SIZES.items() for n in sizes)
FIELDS = ('state', 'piece', 'option')
DOMAIN = 1 << 16
BIAS = DOMAIN // 2
# Several transforms per capture amortize Python graph launches on tiny inputs.
UNROLL = 8


def table(device):
    # Compute on the target device. Keep the original FP32 transform and
    # round once at the BF16 Linear boundary. Never evaluate asinh in BF16.
    codes = torch.arange(-BIAS, BIAS, device=device, dtype=torch.int32)
    return codes.float().asinh().bfloat16()


def fixture(shape, device, *, sweep):
    """A full signed-domain stress case or zero-heavy small integer fields."""
    if shape not in SHAPES:
        raise ValueError('Unexpected compact-9 bucket')
    n, b, a = shape

    def words(count):
        i = torch.arange(count, device=device, dtype=torch.int32)
        if sweep:
            return i.remainder(DOMAIN) - BIAS
        return torch.where(i.remainder(4) == 1, i.remainder(63) - 31, 0)

    state = words(n*48).view(n, 48)
    pieces = words(n*b*28).view(n, b, 28)
    board = torch.full((n, b, 32), 17, device=device, dtype=torch.int32)
    board[:, :, 2:20] = pieces[:, :, :18]
    board[:, :, 22:] = pieces[:, :, 18:]
    actions = torch.full((n, a, 36), 23, device=device, dtype=torch.int32)
    actions[:, :, 4:] = words(n*a*32).view(n, a, 32)
    return state, board, actions


def validate(frame, lut):
    """Check synthetic buffers before capture, outside all timed replays."""
    if (lut.shape != (DOMAIN,) or lut.dtype != torch.bfloat16 or not lut.is_contiguous()
            or lut.device.type not in ('cpu', 'cuda')):
        raise ValueError('Expected a contiguous BF16 table')
    state, board, actions = frame
    if (state.ndim != 2 or board.ndim != 3 or actions.ndim != 3
            or any(t.dtype != torch.int32 or t.device != lut.device or not t.is_contiguous() for t in frame)):
        raise ValueError('Expected contiguous widened compact words on one device')
    n, b, a = len(state), board.size(1), actions.size(1)
    if ((n, b, a) not in SHAPES or state.shape != (n, 48) or board.shape != (n, b, 32)
            or actions.shape != (n, a, 36)):
        raise ValueError('Unexpected compact-9 layout')
    for t in frame:
        low, high = torch.aminmax(t)
        if int(low) < -BIAS or int(high) >= BIAS:
            raise ValueError('Expected signed 16-bit inputs')


def reference(frame):
    """Mirror Policy.forward through each Linear's autocast input."""
    state, board, actions = frame
    pieces = torch.cat((board[:, :, 2:20], board[:, :, 22:]), dim=-1)
    return tuple(t.float().asinh().bfloat16() for t in (state, pieces, actions[:, :, 4:]))


def cpu_lookup(frame, lut):
    """Independent flat-address check of the CUDA indexing on CPU."""
    validate(frame, lut)
    if lut.device.type != 'cpu':
        raise ValueError('CPU check only')
    state, board, actions = frame
    n, b, a = len(state), board.size(1), actions.size(1)
    k = torch.arange(n*b*28)
    col = k % 28
    piece = board.flatten()[32*(k//28) + col + 2 + 2*(col >= 18)].view(n, b, 28)
    k = torch.arange(n*a*32)
    option = actions.flatten()[36*(k//32) + 4 + k%32].view(n, a, 32)
    return tuple(lut[t + BIAS] for t in (state, piece, option))


def compare(expected, actual):
    for name, x, y in zip(FIELDS, expected, actual, strict=True):
        if (x.dtype != torch.bfloat16 or y.dtype != x.dtype or y.device != x.device
                or not y.is_contiguous() or x.shape != y.shape
                or not torch.equal(x.view(torch.int16), y.view(torch.int16))):
            raise ValueError('BF16 operand mismatch in '+name)


# BF16 words are copied verbatim. Even a corrupted source outside the
# preflight domain can only produce a NaN sentinel, never an invalid read.
KERNEL = r"""
__device__ __forceinline__ unsigned short lookup(const unsigned short* lut, int x) {
    unsigned int address = (unsigned int)x + 32768u;
    return address < 65536u ? lut[address] : 0x7fc0u;
}

extern "C" __global__ void numeric_lookup(
    const int* state, const int* board, const int* actions, const unsigned short* lut,
    unsigned short* s, unsigned short* p, unsigned short* o, int n, int b, int a) {
    int k = blockIdx.x * blockDim.x + threadIdx.x;
    if (k < n*48) s[k] = lookup(lut, state[k]);
    if (k < n*b*28) {
        int col = k % 28;
        int src = 32*(k/28) + col + (col < 18 ? 2 : 4);
        p[k] = lookup(lut, board[src]);
    }
    if (k < n*a*32) o[k] = lookup(lut, actions[36*(k/32) + 4 + k%32]);
}
"""


def cuda_lookup(frame, lut, kernel):
    validate(frame, lut)
    if lut.device.type != 'cuda':
        raise ValueError('CUDA inputs required')
    state, board, actions = frame
    n, b, a = len(state), board.size(1), actions.size(1)
    outputs = tuple(lut.new_empty(shape) for shape in ((n, 48), (n, b, 28), (n, a, 32)))
    blocks = (max(t.numel() for t in outputs)+255)//256

    def launch():
        kernel(grid=(blocks, 1, 1), block=(256, 1, 1), args=[*frame, lut, *outputs, n, b, a])
        return outputs

    return launch


def capture(fn, stream):
    for _ in range(4):
        fn()
    graph = torch.cuda.CUDAGraph()
    with torch.cuda.graph(graph, stream=stream):
        for _ in range(UNROLL):
            outputs = fn()
    return graph, outputs


def measure(graph, stream, replays, events):
    start, end = events
    start.record(stream)
    for _ in range(replays):
        graph.replay()
    end.record(stream)
    end.synchronize()
    return 1000 * start.elapsed_time(end) / (replays * UNROLL)


def benchmark(shape, lut, kernel, stream, cycles, replays):
    frame = fixture(shape, lut.device, sweep=True)
    launch = cuda_lookup(frame, lut, kernel)
    graphs = [capture(fn, stream) for fn in (lambda: reference(frame), launch)]
    events = [torch.cuda.Event(enable_timing=True) for _ in range(2)]
    for event in events:
        event.record(stream)  # Allocate both before entering any measured pair.
    rows = []
    for sweep in (True, False):
        if not sweep:
            # Use the same captured pointers after changing every input.
            fresh = fixture(shape, lut.device, sweep=False)
            validate(fresh, lut)
            for dest, src in zip(frame, fresh, strict=True):
                dest.copy_(src)
        expected = reference(frame)
        for graph, outputs in graphs:
            for t in outputs:
                t.fill_(float('nan'))
            graph.replay()
            compare(expected, outputs)
        for _ in range(8):
            for graph, _ in graphs:
                graph.replay()
        stream.synchronize()
        times = [[], []]
        for cycle in range(cycles):
            for i in ((0, 1, 1, 0) if cycle % 2 == 0 else (1, 0, 0, 1)):
                times[i].append(measure(graphs[i][0], stream, replays, events))
        for _, outputs in graphs:
            compare(expected, outputs)
        baseline, candidate = map(median, times)
        rows.append(dict(shape=shape, distribution='sweep' if sweep else 'sparse',
                         operands=sum(t.numel() for t in expected), bits_match=True,
                         reference_us=times[0], lookup_us=times[1],
                         median_saved_us=baseline-candidate, speedup=baseline/candidate))
    return rows


def run(cuda=False, cycles=4, replays=100):
    if type(cycles) is not int or cycles <= 0 or cycles % 2 or type(replays) is not int or replays <= 0:
        raise ValueError('Use positive even cycles and positive replay counts')
    if not cuda:
        torch.set_num_threads(1)
        lut = table('cpu')
        for shape in SHAPES:
            for sweep in (True, False):
                frame = fixture(shape, 'cpu', sweep=sweep)
                compare(reference(frame), cpu_lookup(frame, lut))
        return dict(device='cpu', torch=torch.__version__, shapes=len(SHAPES), cases=2*len(SHAPES),
                    domain=DOMAIN, bits_match=True)
    if not torch.cuda.is_available() or not torch.cuda.is_bf16_supported(including_emulation=False):
        raise RuntimeError('A CUDA device with native BF16 is required')
    if not hasattr(torch.cuda, '_compile_kernel'):
        raise RuntimeError('Use the compact actor Torch build with CUDA kernel compilation')
    stream = torch.cuda.Stream()
    with torch.cuda.stream(stream):
        lut = table('cuda')
        kernel = torch.cuda._compile_kernel(KERNEL, 'numeric_lookup')
        rows = [row for shape in SHAPES for row in benchmark(shape, lut, kernel, stream, cycles, replays)]
    return dict(device=torch.cuda.get_device_name(), torch=torch.__version__, cuda=torch.version.cuda,
                table_bytes=lut.numel()*lut.element_size(), cycles=cycles, replays=replays,
                calls_per_replay=UNROLL, timing='CUDA event us per operand triple', rows=rows)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cuda', action='store_true')
    parser.add_argument('--cycles', type=int, default=4)
    parser.add_argument('--replays', type=int, default=100)
    print(json.dumps(run(**vars(parser.parse_args())), allow_nan=False))
