"""Warm inference throughput on a uniform sample of complete rollout frames.

Call observe() only on an untimed replay. The reservoir holds unlabelled CPU
bytes. Packing, transfers, warmup, graph capture and validation finish before
timing. Each frame exercises the complete forward including the GRU, with a
zero incoming state because the simulator does not supply recurrent memory.
Graph input copies on the device and the returned memory clone are included.

This measures a saturated stream of staged requests. It excludes simulator
work, action selection, recurrent bookkeeping, feedback and training. CUDA
events may include launch gaps. Rows/s is neither games/s nor a prediction
for a different GPU. CPU timings are an FP32 smoke check only.
"""
from collections import Counter
from contextlib import contextmanager, nullcontext
from pathlib import Path
import random
from statistics import median
from time import perf_counter

import numpy as np
import torch

from inference import _shape, bucket
from model import batch_rows


def _time(device, run, repeat):
    """One interval per full reservoir pass, no synchronization between frames."""
    if device.type == 'cpu':
        elapsed = []
        for _ in range(repeat):
            start = perf_counter()
            run()
            elapsed.append((perf_counter() - start) * 1000.)
        return elapsed
    stream = torch.cuda.current_stream(device)
    events = [(torch.cuda.Event(enable_timing=True), torch.cuda.Event(enable_timing=True))
              for _ in range(repeat)]
    # Materialize lazy events and drain warmup before recording the samples.
    for begin, end in events:
        begin.record(stream)
        end.record(stream)
    stream.synchronize()
    for begin, end in events:
        begin.record(stream)
        run()
        end.record(stream)
    stream.synchronize()
    return [begin.elapsed_time(end) for begin, end in events]


def _distribution(shapes, graphs):
    """Use graphs actually captured, counting oversized and OOM fallbacks as eager."""
    table = []
    for shape, count in sorted(Counter(shapes).items()):
        key = None if graphs is None else bucket(*shape, compact=graphs.compact)
        captured = graphs is not None and key in graphs.entries
        table.append(dict(frames=count, shape=list(shape),
                          executed=list(_shape(key) if captured else shape),
                          graph=captured, oom=graphs is not None and key in graphs.oom))
    return table


class Frames:
    warmup = 2

    def __init__(self, model, graphs, count=12, seed=17):
        if type(count) is not int or count < 1:
            raise ValueError('Expected a positive reservoir size')
        if model.device.type not in ('cpu', 'cuda') or model.spec['version'] != 2:
            raise ValueError('Expected a CPU or CUDA v2 policy')
        if graphs is not None and (model.device.type != 'cuda' or graphs.net is not model or not graphs.bf16):
            raise ValueError('Supply BF16 rollout graphs for this CUDA model or None')
        self.model, self.graphs = model, graphs
        self.count, self.seed = count, seed
        self._rng = random.Random(seed)
        self._frames = []
        self.seen = self.seen_rows = 0

    def observe(self, batch):
        if not batch:  # terminal packet
            return
        # Sample whole frames, not individual rows. A thin late frame has
        # exactly the same inclusion probability as a full early one.
        slot = self.seen if self.seen < self.count else self._rng.randrange(self.seen + 1)
        if slot < self.count:
            rows = []
            for item in batch:
                data = bytes(item['row'])
                row = np.frombuffer(data, dtype='<i2')
                if (len(row) < 52 or row[0] < 1 or row[1] < 1
                        or len(row) != 52 + int(row[0])*33 + int(row[1])*36
                        or row[2] != -1 or row[3] != 0
                        or item['side'] not in ('corp', 'runner') or row[4] != int(item['side'] == 'runner')
                        or not data.endswith(b'\xff\xff' * int(row[0]))):
                    raise ValueError('Expected unlabelled, seat-aligned compact inference rows')
                rows.append(data)
            self._frames[slot:slot+1] = [(self.seen, tuple(rows))]
        self.seen += 1
        self.seen_rows += len(batch)

    def _forward(self, frame):
        state, board, actions, hidden = frame
        with torch.autocast(state.device.type, dtype=torch.bfloat16, enabled=state.is_cuda):
            return (self.graphs or self.model)(state, board, actions, hidden=hidden)

    @contextmanager
    def _staged(self):
        if not self._frames:
            raise ValueError('No rollout frames observed')
        device = self.model.device
        frames = []
        training = self.model.training
        with torch.inference_mode(), (torch.cuda.device(device) if device.type == 'cuda' else nullcontext()):
            try:
                self.model.eval()
                for _, raw in sorted(self._frames):
                    rows = [np.frombuffer(data, dtype='<i2') for data in raw]
                    inputs = batch_rows(rows, device, self.model.spec)
                    hidden = torch.zeros(len(rows), self.model.width, device=device)
                    frames.append((*inputs, hidden))
                for i in range(self.warmup):
                    for frame in frames:
                        logits, value, _, after = self._forward(frame)
                        if i == 0 and (not torch.equal(logits.isfinite(), frame[2][:, :, 1] != 0)
                                       or not value.isfinite().all() or not after.isfinite().all()):
                            raise ValueError('Invalid policy, value or recurrent output')
                yield frames
            finally:
                self.model.train(training)

    def measure(self, repeat=8):
        if type(repeat) is not int or repeat < 1:
            raise ValueError('Expected positive inference repeats')
        with self._staged() as frames:
            def run():
                for frame in frames:
                    self._forward(frame)

            shapes = [(s.size(0), b.size(1), a.size(1)) for s, b, a, _ in frames]
            distribution = _distribution(shapes, self.graphs)
            elapsed = _time(self.model.device, run, repeat)
        seconds = sum(elapsed) / 1000.
        if seconds <= 0:
            raise RuntimeError('Timer resolution too low for this sample')
        rows = sum(n for n, _, _ in shapes)
        cuda = self.model.device.type == 'cuda'
        return dict(device=str(self.model.device), precision='bf16_autocast' if cuda else 'fp32_smoke',
                    timer='cuda_events' if cuda else 'perf_counter', hidden='zeros',
                    seed=self.seed, seen_frames=self.seen, seen_rows=self.seen_rows,
                    sampled_indices=sorted(i for i, _ in self._frames),
                    frames=len(shapes), rows=rows, warmup=self.warmup, repeat=repeat,
                    shape_order=['rows', 'max_board', 'max_menu'], shapes=distribution,
                    graph_frames=sum(d['frames'] for d in distribution if d['graph']),
                    pass_ms=elapsed, median_pass_ms=median(elapsed), seconds=seconds,
                    ms_per_frame=1000.*seconds/(repeat*len(shapes)), rows_s=rows*repeat/seconds)

    def measure_range(self, name):
        """Profile a warm pass without including capture, copies from host or validation."""
        if self.model.device.type != 'cuda':
            raise ValueError('NVTX ranges require CUDA')
        with self._staged() as frames:
            torch.cuda.synchronize(self.model.device)
            with torch.cuda.nvtx.range(name):
                for frame in frames:
                    self._forward(frame)
                torch.cuda.synchronize(self.model.device)

    def timeline(self, path):
        """Export one separate warm pass. Profiling overhead stays out of measure()."""
        path = Path(path)
        if path.exists():
            raise FileExistsError(path)
        path.parent.mkdir(parents=True, exist_ok=True)
        cuda = self.model.device.type == 'cuda'
        activities = [torch.profiler.ProfilerActivity.CPU]
        if cuda:
            activities.append(torch.profiler.ProfilerActivity.CUDA)
        with self._staged() as frames:
            if cuda:
                torch.cuda.current_stream(self.model.device).synchronize()
            with torch.profiler.profile(activities=activities, record_shapes=True) as profiler:
                with torch.profiler.record_function('ProfilerStep#0'):
                    for frame in frames:
                        with torch.profiler.record_function('queue.submit'):
                            self._forward(frame)
                    if cuda:
                        with torch.profiler.record_function('queue.wait'):
                            torch.cuda.current_stream(self.model.device).synchronize()
        profiler.export_chrome_trace(str(path))
