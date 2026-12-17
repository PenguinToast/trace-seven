"""Which omissions change a frozen policy's choices on the same visible positions?"""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import struct
import subprocess
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from collect import sim_command
from model import batch_rows, load, schema


def parts(row):
    split = 52 + int(row[0])*32
    return row[4:52], row[52:split].reshape(-1, 32), row[split:-int(row[0])].reshape(-1, 36)


def restore(full, reduced, group):
    """The complete board carries its own pointers. Never splice a row address
    from one representation into the other without replacing its destination."""
    if group == 'compact':
        return reduced
    dest = reduced.copy()
    f, b, a = parts(full)
    s, board, choices = parts(dest)
    if not np.array_equal(a[:, 1], choices[:, 1]) or f[0] != s[0]:
        raise ValueError('Unpaired menus')
    if group == 'state':
        s[:] = f
    elif group == 'prompt':
        s[44:46] = f[44:46]
    elif group == 'caption':
        choices[:, 22:24] = a[:, 22:24]
    elif group == 'preview':
        choices[:, 5:22] = a[:, 5:22]
        choices[:, 26:] = a[:, 26:]
    elif group == 'previous':
        board[board[:,1] == 22] = b[b[:,1] == 22]
    elif group == 'faces':
        common = board[:,1] <= 17
        source = b[b[:,1] <= 17]
        if not np.array_equal(source[:, 1], board[common, 1]):
            raise ValueError('Different face layout')
        # Restore numerical face properties, leaving piece/host references
        # in the reduced layout. Do not add new rows.
        board[common, 3:20] = source[:, 3:20]
        board[common, 22:] = source[:, 22:]
    elif group == 'board_links':
        dest = full.copy()
        state, pieces, menu = parts(dest)
        state[:] = s
        pieces[pieces[:,1] == 22] = board[board[:,1] == 22]
        menu[:,5:24] = choices[:,5:24]
        menu[:,26:] = choices[:,26:]
    else:
        raise ValueError('Unknown restoration')
    return dest


def replay(args):
    command = [*sim_command(args.runtime)[:-1], Path(__file__).with_suffix('.ts'),
               args.trace / '0000.json', args.trace / '0000.choices.json', str(args.games)]
    if getattr(args, 'forced_passes', False):
        command.append('--forced-passes')
    if getattr(args, 'live_ice', False):
        command.append('--live-ice')
    seats = defaultdict(list)
    with subprocess.Popen(command, stdout=subprocess.PIPE) as child:
        try:
            while head := child.stdout.read(12):
                deal, n, m = struct.unpack('<3I', head)
                pair = np.frombuffer(child.stdout.read((n+m)*2), dtype='<i2')
                if len(pair) != n+m or deal >= args.games or pair[4] not in (0, 1):
                    raise ValueError('Incomplete input replay')
                seats[deal, int(pair[4])].append((pair[:n], pair[n:]))
            if child.wait() or len(seats) != args.games*2:
                raise ValueError('Replay failed or incomplete')
        finally:
            if child.poll() is None:
                child.kill()
    return seats


def hidden_states(net, rows):
    # Run contiguous, complete histories to recover the memory immediately
    # before each decision. The model's ordinary output contains only the
    # last hidden state. Reuse full-history memory for every counterfactual.
    zero = torch.zeros(1, net.width)
    result = [zero]
    def capture(_, inputs, outputs):
        result.append(outputs[0][0].clone())
    hook = net.history.register_forward_hook(capture)
    try:
        for start in range(0, len(rows), 128):
            batch = batch_rows(rows[start:start+128], net.device, net.spec)
            net(*batch, hidden=result[-1][-1:])
    finally:
        hook.remove()
    return torch.cat(result)[:-1]


@torch.inference_mode()
def run(args):
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    net, _ = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    net.eval()
    seats = replay(args)
    for side in (0, 1):
        data = []
        for (_, s), pairs in seats.items():
            if s == side:
                hidden = hidden_states(net, [a for a, _ in pairs])
                data.extend((a,b,h) for (a,b),h in zip(pairs, hidden, strict=True) if a[1] > 1)
        if not data:
            raise ValueError('No voluntary choices')
        totals = defaultdict(lambda: torch.zeros(3, dtype=torch.float64))
        for start in range(0, len(data), 64):
            chunk = data[start:start+64]
            h = torch.stack([x[2] for x in chunk])
            def policy(rows):
                logits = net(*batch_rows(rows, net.device, net.spec), hidden=h)[0]
                return (logits/.6).log_softmax(1)
            ref = policy([x[0] for x in chunk])
            for group in ('compact', 'state', 'prompt', 'caption', 'preview', 'previous', 'faces', 'board_links'):
                alt = policy([restore(a,b,group) for a,b,_ in chunk])
                delta = (ref-alt).masked_fill(~ref.isfinite(), 0.)
                kl = (ref.exp()*delta).sum()
                tv = (ref.exp()-alt.exp()).abs().sum()*.5
                changes = (ref.argmax(1) != alt.argmax(1)).sum()
                totals[group] += torch.stack([kl,tv,changes])
        print(json.dumps(dict(side=('corp','runner')[side], decisions=len(data), mean_kl_tv_changed={
            group: [round(x,6) for x in (total/len(data)).tolist()] for group,total in totals.items()})), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trace', type=Path)
    p.add_argument('--checkpoint', required=True, type=Path)
    p.add_argument('--games', type=int, default=12)
    p.add_argument('--runtime', default='node')
    p.add_argument('--live-ice', action='store_true', help='Compare full inputs against compact v3')
    run(p.parse_args())
