"""Reusable CUDA graphs for single-step rollout inference on fixed-shape buffers."""
import torch

SIZES = (16, 64, 128, 192, 256, 384, 512, 768, 1024)


def bucket(size, board, actions):
    # Common cases only. Menus and boards have no hard limit in the arena.
    if board <= 192 and actions <= 64:
        return next((n for n in SIZES if size <= n), None)


def buffers(inputs, size):
    state, board, actions, hidden = inputs
    return (state.new_zeros(size, state.size(1)),
            board.new_zeros(size, 192, board.size(2)),
            actions.new_zeros(size, 64, actions.size(2)),
            hidden.new_zeros(size, hidden.size(1)))


def populate(static, inputs):
    n = inputs[0].size(0)
    for dst, src in zip(static, inputs, strict=True):
        if src.ndim == 3:
            dst.zero_()
            dst[:n, :src.size(1)].copy_(src)
        else:
            dst[:n].copy_(src)
    # Give padding lanes a finite softmax and at least one attention key.
    static[2][n:, 0, 1] = 1


class RolloutGraphs:
    """One instance per pilot, reused across in-place optimizer updates.

    The model must retain its parameters, precision and device. Its normal
    catalog cache is bypassed at capture so every replay reads live weights.
    """

    def __init__(self, net, bf16):
        if net.device.type != 'cuda':
            raise ValueError('Rollout graphs require CUDA')
        self.net = net
        self.bf16 = bf16
        self.entries = {}
        self.oom = set()
        self.fallback = self.replays = 0

    def _capture(self, static):
        net = self.net
        stream = torch.cuda.Stream(device=net.device)
        current = torch.cuda.current_stream(net.device)
        stream.wait_stream(current)
        graph = torch.cuda.CUDAGraph()
        with torch.cuda.stream(stream), torch.autocast('cuda', dtype=torch.bfloat16,
                                                       enabled=self.bf16, cache_enabled=False):
            # Warm up cuBLAS, attention, and the GRU on a side stream.
            for _ in range(3):
                net(*static)
            net._catalog = None
            try:
                with torch.cuda.graph(graph, stream=stream):
                    output = net(*static)
            finally:
                net._catalog = None
        current.wait_stream(stream)
        return static, graph, output

    def _prepare(self, inputs, size):
        # A large fixed buffer or its private graph pool may not fit even
        # when the unpadded operation would. Release local references before
        # retrying dynamically. Don't hide other CUDA or model errors.
        try:
            static = buffers(inputs, size)
            populate(static, inputs)
            self.entries[size] = self._capture(static)
        except torch.cuda.OutOfMemoryError:
            self.net._catalog = None
            self.oom.add(size)

    def __call__(self, state, board, actions, hidden):
        n, menus = actions.shape[:2]
        size = bucket(n, board.size(1), menus)
        inputs = state, board, actions, hidden
        if size in self.entries:
            populate(self.entries[size][0], inputs)
        elif size is not None and size not in self.oom:
            self._prepare(inputs, size)
        if size not in self.entries:
            self.fallback += 1
            return self.net(*inputs)
        _, graph, output = self.entries[size]
        graph.replay()
        self.replays += 1
        logits, values, _, final = output
        # The arena retains recurrent states even when a seat is absent from
        # intervening batches. No retained state may alias a replay buffer.
        return logits[:n, :menus], values[:n], None, final[:n].clone()
