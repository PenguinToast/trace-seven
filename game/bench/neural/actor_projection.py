"""E1083. Compare packed and dense policy outputs on complete actor frames.

Run with python -IB actor_projection.py E1027_ATTEMPT. CPU only. This is
a numerical probe with frozen weights. No decisions are sent to the
simulator except the original tape. Only use observations that have
passed a complete E1027 replay with matching independent TS receipts.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_inbox as inbox
import curve_replay as replay
from dual_report import require
import inference
import model
from span_window import _bind
import scored_history as history


class Sample:
    def __init__(self, reader, selected):
        self.reader = reader
        self.selected = selected
        self.ordinal = 0
        self.header = None

    def read(self, size):
        chunk = self.reader.read(size)
        require(len(chunk) == size, 'Truncated input')
        if self.header is None:
            self.header = chunk
        else:
            if self.ordinal in self.selected:
                self.selected[self.ordinal] = self.header + chunk
            self.ordinal += 1
            self.header = None
        return chunk


def frames(attempt):
    require(sha256(inbox.EXE.read_bytes()).hexdigest() == inbox.PIN, 'Unexpected actor')
    task, arena = next(inbox.tasks(attempt, 120))
    selected = dict.fromkeys((0, 56, 200, 400, 560, 680, 760))

    def check(reader, *rest):
        return replay.check_frames(Sample(reader, selected), *rest)

    proof = _bind(replay.replay, check_frames=check)(task)
    require(proof['rows'] == arena['neural_steps'] and all(selected.values()), 'Wrong dispatch')
    return proof, selected


def parse(exe, frame):
    _, size, n, done = struct.unpack_from('<4I', frame)
    require(len(frame) == 16+size, 'Truncated frame')
    if n <= 32:
        return None
    data = subprocess.run([exe, '--within', '--export'], input=frame, stdout=subprocess.PIPE,
                          check=True, timeout=15).stdout
    line, payload = data.split(b'\n', 1)
    rows, b, a, live, updates, _, _ = map(int, line.split())
    require(n == rows, 'Changed batch size')
    shape = inference.bucket(n, b, a, compact=True)
    if shape is None:
        return None
    height, stride, menu = shape
    words = np.frombuffer(payload, dtype='<u4')
    require(words.size == updates*3+n*stride and 0 < updates <= live, 'Bad export')
    plan = words[:3*updates].reshape(-1, 3)
    inverse = words[3*updates:].reshape(n, stride)
    state, board, actions = [np.zeros(shape, dtype=np.int32) for shape in
                             [(height, 48), (height, stride, 32), (height, menu, 36)]]
    restore = np.zeros((height, stride), dtype=np.int64)
    offset = 16+16*done
    for i in range(n):
        _, count = struct.unpack_from('<2I', frame, offset)
        row = np.frombuffer(frame, dtype='<i2', count=count, offset=offset+8)
        width, choices = map(int, row[:2])
        split = 52+32*width
        state[i] = row[4:52]
        board[i, :width] = row[52:split].reshape(-1, 32)
        actions[i, :choices] = row[split:split+36*choices].reshape(-1, 36)
        restore[i, :width] = inverse[i, :width]
        offset += 8+2*count
    require(offset == len(frame) and (board[:, :, 1] != 0).sum() == live, 'Bad board mask')
    # Match padded addresses too. Reserve one extra zero board slot.
    cap = height*stride//4
    if updates+1 > cap:
        return None
    restore[board[:, :, 1] == 0] = cap-1
    packed = np.zeros((cap, 32), dtype=np.int32)
    packed[:updates] = board.reshape(-1, 32)[plan[:, 0]]
    packed[:updates, 20:22] = plan[:, 1:]
    require(np.array_equal(packed[restore][:, :, :20], board[:, :, :20]) and
            np.array_equal(packed[restore][:, :, 22:], board[:, :, 22:]), 'Reconstruction failed')
    inputs = tuple(torch.from_numpy(x) for x in (state, board, actions))
    return n, inputs, (torch.from_numpy(packed)[None], torch.from_numpy(restore.ravel()))


def policy(folder):
    field = history.panels.study(cache=True)
    sources = history.sources(field, history.PINS[field.receipt][2])
    path, = [p for p in sources if p.name == 'inputs.tar.gz']
    digest, entries = sources[path]
    member, = [p for j, lane, p in field.plan.paths() if (j, lane) == ('cache-a', 'lane0')]
    pin = entries[member]
    history.recover(path, digest, {member: pin}, folder)
    checkpoint = folder/(pin+'.pt')
    spec = torch.load(checkpoint, weights_only=True, map_location='cpu')['schema']
    net, _ = model.load(checkpoint, spec, 'cpu')
    require(net.width == 192 and net.linked and net.relation is None and net._index_mode == 'dense',
            'Expected linked Scratch backbone')
    return net.requires_grad_(False)


def compare(net, n, inputs, layout, bf16):
    h = torch.randn(len(inputs[0]), net.width, generator=torch.Generator().manual_seed(1083))
    with torch.autocast('cpu', dtype=torch.bfloat16, enabled=bf16, cache_enabled=False):
        net.eval()
        with torch.inference_mode():
            ref = net(*inputs, h, compute_belief=False)
        # The existing packed board path is training-only. Exercise it
        # on a frozen net, without gradients on any parameter or input.
        net.train()
        with torch.enable_grad():
            actual = net(*inputs, h, compute_belief=False, board_layout=layout)
    legal = inputs[2][:n, :, 1] != 0
    result = {}
    for name, k in [('logit', 0), ('value', 1), ('hidden', 3)]:
        x, y = ref[k][:n], actual[k][:n]
        if k == 0:
            require(torch.equal(x.isfinite(), legal) and torch.equal(y.isfinite(), legal), 'Changed mask')
            result['changed_top'] = (x.argmax(-1) != y.argmax(-1)).sum().item()
            x, y = x[legal], y[legal]
        require(torch.isfinite(x).all() and torch.isfinite(y).all() and not y.requires_grad,
                'Non-finite value or unexpected gradient')
        result[name] = (x-y).abs().max().item()
    return result


def report(attempt):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU probe only')
    torch.set_num_threads(1)
    proof, samples = frames(attempt)
    results = {}
    with tempfile.TemporaryDirectory(dir=Path('.neural').absolute()) as tmp:
        exe = inbox.build(tmp)
        net = policy(Path(tmp))
        for step, frame in samples.items():
            batch = parse(exe, frame)
            if batch is None:
                continue
            n, inputs, layout = batch
            results[step] = dict(n=n, live=int((inputs[1][:, :, 1] != 0).sum()), cap=layout[0].size(1),
                                 legal=int((inputs[2][:, :, 1] != 0).sum()),
                                 fp32=compare(net, n, inputs, layout, False),
                                 bf16=compare(net, n, inputs, layout, True))
    require(results, 'No eligible frames')
    return dict(games=proof['games'], rows=proof['rows'], frames=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), allow_nan=False))
