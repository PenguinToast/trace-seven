"""E1104. Localize dense versus representative-board numerical drift.

Beside sealed E1089 actor_graph.py, E1027 model.py and actor_drift.py run
python -IB actor_stages.py IN.npz CHECKPOINT [--frame 200]. Replays only.
Instrumented runs retain intermediate allocations. Discard their timings.
"""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import sys
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_drift as drift
import actor_graph as graph
from dual_report import require


def extend(frame):
    """Pad only the packed board up to dense M. Keep every live route."""
    state, board, actions, inverse, plan = frame
    extra = len(inverse)-len(plan)
    require(extra > 0 and not board.flatten(0, 1)[plan[-1, 0]].any()
            and not plan[-1, 1:].any(), 'Missing zero sentinel')
    restore = inverse.masked_fill(inverse == len(plan)-1, len(inverse)-1)
    return [state, board, actions, restore, torch.cat((plan, plan[-1:].expand(extra, -1)))]


def traced(forward, tapes):
    """Keep references during graph capture, with no added tensor operations."""
    def call(net, inputs, layout=None):
        tape = tapes[layout is not None] = {}

        def tap(module, name, before=None):
            def record(_module, args, output):
                if name.startswith('block') and len(args) == 3:
                    tape.setdefault('mask', []).append(args[2])
                if before:
                    tape.setdefault(before, []).append(args[0])
                tape.setdefault(name, []).append(output)
            stack.enter_context(module.register_forward_hook(record))

        with ExitStack() as stack:
            tap(net.piece, 'piece', 'fields')
            tap(net.input_norm, 'norm', 'sum')
            tap(net.send[0], 'send')
            tap(net.send[1], 'messages')
            tap(net.receive, 'receive', 'inbox')
            tap(net.local_norm, 'pieces', 'residual')
            for i, block in enumerate(net.blocks):
                if i in net._board_reads:
                    tap(block.kv, f'kv{i}')
                tap(block, f'block{i}')
            return forward(net, inputs, layout)
    return call


def difference(x, y, mask):
    """Measure active elements only. Account for padding separately."""
    require(x.shape == y.shape and x.shape[:2] == mask.shape and x.ndim == 3
            and x.dtype == y.dtype and mask.dtype == torch.bool, 'Unaligned stage')
    delta = (x.float()-y.float()).abs()
    require(delta.isfinite().all(), 'Non-finite stage')
    unequal = delta.ne(0)
    changed = unequal.any(-1)
    result = dict(dtype=str(x.dtype), active=int(mask.sum()),
                  changed_slots=int((mask & changed).sum()),
                  changed_rows=int((mask & changed).any(1).sum()),
                  changed_padding=int((~mask & changed).sum()), max_abs=0.)
    if result['changed_slots']:
        delta.masked_fill_(~mask[..., None], 0.)
        m, f = divmod(int(delta.argmax()), delta.size(-1))
        i, j = divmod(m, delta.size(1))
        result.update(max_abs=float(delta[i, j, f]), peak=[i, j, f],
                      dense=float(x[i, j, f]), packed=float(y[i, j, f]))
    return result


def stages(tapes, frame, n):
    a, b = tapes[False], tapes[True]
    require(list(a) == list(b), 'Different stage order')
    _, board, actions = graph.observation(n, frame)
    packed, inverse = graph.gather(board, *frame[3:])
    live = board[:, :, 1] != 0
    legal = actions[:, :, 1] != 0
    valid = torch.cat((live, legal), dim=1)
    for x, y in zip(a['mask'], b['mask'], strict=True):
        require(torch.equal(x.cpu(), valid) and torch.equal(y.cpu(), valid), 'Changed attention mask')
    legal[n:] = False  # dummy action in unoccupied graph lanes

    def restore(t):
        require(t.shape[:2] == packed.shape[:2], 'Unexpected representative shape')
        return t[0].index_select(0, inverse.to(t.device)).view(*live.shape, -1)

    original = restore(packed)
    require(torch.equal(original[..., :20], board[..., :20])
            and torch.equal(original[..., 22:], board[..., 22:]), 'Changed board fields or mask')
    rows = {}

    def add(key, x, y, mask):
        rows[key] = difference(x, y, mask.to(x.device))

    for key in ('fields', 'piece', 'sum', 'norm', 'send', 'messages', 'inbox', 'receive',
                'residual', 'pieces'):
        add(key, a[key][0], restore(b[key][0]), live)
    for key in ('sum', 'norm'):
        add('move_'+key, a[key][1], b[key][1], legal)
    for key in a:
        if key.startswith('kv'):
            dense, = a[key]
            moves, pieces = b[key]
            add(key+'_board', dense[:, :board.size(1)], restore(pieces), live)
            add(key+'_moves', dense[:, board.size(1):], moves, legal)
        if key.startswith('block'):
            x, = a[key]
            y, = b[key]
            slots = torch.arange(len(x))[:, None].expand(x.shape[:2]) < n
            add(key, x, y, slots)
    return dict(first=next((k for k, v in rows.items() if v['changed_slots']), None),
                dense_rows=live.numel(), packed_rows=len(frame[-1]), stages=rows)


def report(path, checkpoint, frame=200):
    read, compare = graph.read, graph.compare
    baseline = {}
    result = {}

    def run(mode):
        current = {}
        tapes = {}
        checks = []

        def selected(source, pin):
            for k, n, inputs in read(source, pin):
                if k == frame:
                    current['inputs'] = extend(inputs) if mode == 'padded' else inputs
                    yield k, n, current['inputs']

        def observe(outputs, actions, n):
            check = compare(outputs, actions, n)
            j = len(checks)
            if mode == 'plain':
                baseline[j] = [[t.cpu().clone() for t in branch] for branch in outputs]
            else:
                # A numerical change induced by observation invalidates attribution.
                # In the padded control only the dense branch must match.
                for i in range(1 if mode == 'padded' else 2):
                    require(all(torch.equal(t.cpu(), old) for t, old in
                                zip(outputs[i], baseline[j][i], strict=True)), 'Capture changed under observation')
            checks.append(check)
            if mode != 'plain' and not j:
                # All retained stages precede the recurrent state input.
                result[mode] = stages(tapes, current['inputs'], n)
            return check

        with ExitStack() as stack:
            stack.enter_context(patch.object(graph, 'read', selected))
            stack.enter_context(patch.object(graph, 'compare', observe))
            if mode != 'plain':
                stack.enter_context(patch.object(graph, 'forward', traced(graph.forward, tapes)))
            info = drift.report(path, checkpoint, frame)
        require(len(checks) == 2, 'Missing replay')
        return info

    ref = run('plain')
    run('packed')
    padded = run('padded')
    return dict(device=ref['device'], torch=ref['torch'], frame=frame,
                original=ref['frames'][frame], control=padded['frames'][frame], **result)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('path', type=Path)
    cli.add_argument('checkpoint', type=Path)
    cli.add_argument('--frame', type=int, choices=graph.FRAMES, default=200)
    print(json.dumps(report(**vars(cli.parse_args())), allow_nan=False))
