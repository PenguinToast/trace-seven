"""Rehearse E1114 on the operator without allocating any CUDA buffers.

Read only the first N frames for paired CPU inference. Still verify the
whole original trajectory and both private routing and sampling inputs.
"""
import argparse
import json
import os
from pathlib import Path
import sys
from types import SimpleNamespace

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import actor_recurrent as probe
from actor_recurrent import dispatch, graph, incoming, require, sampler, PairedChoices


def scatter(packet, shape, key, history):
    n, _, _ = shape
    height, width, actions = key
    require(int(packet[:4].view(torch.int32)[0]) == n, 'Bad packet size')
    state = torch.zeros(height, 48, dtype=torch.int32)
    board = torch.zeros(height, width, 32, dtype=torch.int32)
    menu = torch.zeros(height, actions, 36, dtype=torch.int32)
    desc = packet[4:4+32*n].view(torch.int32).view(n, 8)
    index = (desc[:, 0]*2+desc[:, 1]).long()
    pieces = packet[4+32*n:].view(torch.int16)
    for i, (_, _, offset, b, a, size, _, _) in enumerate(desc.tolist()):
        source = pieces[offset:offset+size]
        state[i] = source[4:52]
        board[i, :b] = source[52:52+32*b].view(b, 32)
        menu[i, :a] = source[52+32*b:52+32*b+36*a].view(a, 36)
    menu[n:, 0, 1] = 1
    hidden = history.new_zeros(height, history.shape[1])
    hidden[:n] = history.index_select(0, index)
    return SimpleNamespace(index=index, static=(state, board, menu, hidden))


class Eager:
    def __init__(self, net, history, key, route):
        self.net, self.history, self.key = net, history, key
        self.elapsed = []

    def step(self, packet, shape, route, dynamic):
        self.layout = scatter(packet, shape, self.key, self.history)
        static = self.layout.static
        if route is None:
            result = graph.forward(self.net, static)
        else:
            layout = graph.gather(static[1], *route[1:])
            result = incoming(graph.forward)(self.net, static, layout)
        self.history.index_copy_(0, self.layout.index, result[3][:shape[0]])
        return result, False


def report(directory, name, weight, library, count):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and 1 <= count <= dispatch.SCHEDULE[name][1]
            and graph.digest(weight) == dispatch.WEIGHTS[name], 'Wrong CPU operator settings')
    parts = [(directory/(name+'-'+key+'.json')).read_bytes() for key in dispatch.MEMBERS]
    exe = Path('.neural/actor-e1054.exe')
    dispatch.task(name, exe, parts)
    methods = sampler((HERE/'arena.py').read_text(encoding='utf8'))
    picks = PairedChoices(dispatch.SCHEDULE[name][0], json.loads(parts[0])['seed'], json.loads(parts[1]), methods)
    spec = torch.load(weight, map_location='cpu', weights_only=True)['schema']
    net, _ = graph.model.load(weight, spec, 'cpu')
    net.eval().requires_grad_(False)
    # Both histories are advanced on every initial frame without a reset.
    with torch.inference_mode(), torch.autocast('cpu', dtype=torch.bfloat16, cache_enabled=False):
        check = probe.Encounter(net, picks, actor=Eager)

        def observe(*args):
            if check.count < count:
                check(*args)

        proof = dispatch.replay(name, exe, parts, library, consume=observe, pinned=False)
    require(check.count == count and check.histories[0].isfinite().all(), 'Incomplete history')
    return dict(verified=proof['sha256'], frames=count, sampled=sum(picks.at), first=check.first,
                maxima=check.maxima, changed=picks.edits, matching=torch.equal(*check.histories))


if __name__ == '__main__':
    import subprocess
    from tempfile import TemporaryDirectory

    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('directory', type=Path)
    cli.add_argument('name', choices=dispatch.SCHEDULE)
    cli.add_argument('weight', type=Path)
    cli.add_argument('--library', type=Path)
    cli.add_argument('--count', type=int, default=12)
    args = cli.parse_args()
    if args.library:
        print(json.dumps(report(**vars(args)), allow_nan=False))
    else:
        with TemporaryDirectory() as folder:
            subprocess.run([sys.executable, '-IB', __file__, *sys.argv[1:], '--library',
                            dispatch.build(folder, prehashed=True)], check=True)
