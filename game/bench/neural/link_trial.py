"""E364. Stage E359's guard once per rollout, outside the replayed PPO batches.

Both timing arms use E349's overlapping schedule. The 'menu' wire label
now counts board deliveries instead of menu reads. Keep the original
padded menu graph and the actor's ordinary message reduction.
"""
from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import overlap_menu as trial

PROOF = dict(experiment='E364', device='cuda', precision=['fp32', 'bf16'], guard=32,
             ordered=8, fallback=4, observations=694124, batches=1408, slots=160070368)
RESIDENT = 'cdb19dc6ef06508861feb0c6467970036f7663483ceadc24578988342aad186b'


def inject(data):
    anchor = b'        self.board = transfer(board)'
    if sha256(data).hexdigest() != RESIDENT or data.count(anchor) != 1:
        raise ValueError('Expected E349 Resident')
    return data.replace(anchor, b"""        if '_check_links' in globals():
            _check_links(board, info)
""" + anchor)


def inspect_links(board, info):
    """Certify every row of the actual dense CPU table before transfer.

    A padded source only self-sends to a new empty slot. Repetition of
    a recurrent tail duplicates the observation in another address space.
    Reject an ineligible rollout instead of silently timing the stock path.
    """
    import numpy as np
    if (board.ndim != 2 or board.shape[1] != 32 or board.dtype != np.int16
            or info.ndim != 2 or info.shape[1] != 6 or info.dtype != np.int64 or not len(info)
            or board[0].any()):
        raise ValueError('Expected a dense v2 table with a zero padding row')
    first, sizes = info[:, 0], info[:, 1]
    if (first[0] != 1 or sizes.min() < 1 or sizes.max() > 256
            or not np.array_equal(first[1:] - first[:-1], sizes[:-1])
            or int(first[-1]) + int(sizes[-1]) != len(board)):
        raise ValueError('Discontinuous observations')
    # Bound temporary tables to one chunk, even for long episodes.
    peaks = [0, 0]
    for start in range(0, len(first), 8192):
        starts = first[start:start+8192]
        ends = starts + sizes[start:start+8192]
        base = starts[0]
        for channel in range(2):
            links = board[base:ends[-1], 20+channel]
            senders = np.flatnonzero(links)
            rows = np.searchsorted(ends, base + senders, side='right')
            targets = links[senders]
            destinations = starts[rows] + targets - 1
            if np.any(targets < 1) or np.any(destinations >= ends[rows]):
                raise ValueError('Link outside its own observation')
            counts = np.bincount(destinations - base, minlength=len(links))
            counts += links == 0
            peaks[channel] = max(peaks[channel], int(counts.max()))
            if peaks[channel] >= PROOF['guard']:
                raise ValueError('Wide link group requires ordinary scatter')
    return tuple(peaks)


def child(original, folder, slot, smoke):
    if folder.parent.name == 'control':
        return original(folder, slot, smoke)

    import torch
    import link_reduce as links
    import resident

    require = trial.require
    require(links.WIDE == PROOF['guard'], 'Changed link guard')
    progress = dict(observations=0, stages=0, passes=0, batches=0, slots=0)

    def check(board, info):
        require(progress['passes'] == 2*progress['stages'], 'Unexpected staging order')
        inspect_links(board, info)
        progress['stages'] += 1
        progress['observations'] += len(info)

    class Delivery(torch.autograd.Function):
        @staticmethod
        def forward(ctx, x, dest, counts):
            ctx.save_for_backward(dest)
            ctx.counts = counts
            return links._cpu(x, dest) if smoke else links._cuda(x, dest, False)

        @staticmethod
        @torch.autograd.function.once_differentiable
        def backward(ctx, grad):
            dest, = ctx.saved_tensors
            ctx.counts['backward'] += 1
            return (links._pull(grad, dest) if smoke else links._cuda(grad, dest, True)), None, None

    @contextmanager
    def epoch(net):
        require(net.linked and net._index_mode == 'padding' and not hasattr(net, '_menu_pair')
                and torch.are_deterministic_algorithms_enabled()
                and not torch.is_deterministic_algorithms_warn_only_enabled()
                and 2*progress['stages'] - progress['passes'] in (1, 2), 'Expected checked dense PPO')
        counts = dict(forward=0, backward=0, board=0, actions=0)

        def menus(module, args):
            counts['actions'] += args[2].size(0) * args[2].size(1)

        def members(pieces, board, offsets=None, prefix=0, link_bounds=None):
            require(offsets is None and not prefix and link_bounds is None and board.ndim == 3
                    and board.size(2) == 32 and board.shape[:2] == pieces.shape[:2]
                    and 0 < len(board) <= 65535 and 0 < board.size(1) <= 256,
                    'Unexpected member layout')
            x = net.send(pieces)
            require(x.dtype in (torch.bfloat16, torch.float32) and x.size(2) == links.WIDTH
                    and x.device == board.device and x.is_cuda != bool(smoke), 'Changed link payload')
            counts['forward'] += 1
            counts['board'] += x.size(0)*x.size(1)
            inbox = Delivery.apply(x, board[:, :, 20:22].to(torch.int32).contiguous(), counts)
            return net.local_norm(pieces + net.receive(inbox))

        with net.register_forward_pre_hook(menus), patch.object(net, '_members', members):
            yield counts
        progress['passes'] += 1
        progress['batches'] += counts['forward']
        progress['slots'] += counts['board']

    with patch.object(resident, '_check_links', check, create=True), patch.object(trial.menu, 'menu_reads', epoch):
        original(folder, slot, smoke)
    n = 2 if smoke else 4
    require(progress['stages'] == n and progress['passes'] == 2*n and progress['batches'] > 0
            and (smoke or all(progress[k] == PROOF[k] for k in ('observations', 'batches', 'slots'))),
            'Incomplete staged link coverage')


def main():
    if '--child' in sys.argv:
        original = trial.child
        with patch.object(trial, 'child', lambda *args: child(original, *args)):
            trial.main()
        return
    smoke = '--cpu-smoke' in sys.argv
    device = 'cpu' if smoke else 'cuda'
    args = [sys.executable, '-B', str(HERE/'link_reduce.py')]
    result = subprocess.run(args if smoke else [*args, '--cuda'], capture_output=True, text=True, timeout=120)
    if result.returncode or result.stdout.strip() != "exact " + device + " {'ordered': 8, 'fallback': 4}":
        raise RuntimeError('Link preflight failed ' + result.stderr[-1000:])
    print(json.dumps(dict(PROOF, device=device)), flush=True)
    with patch.object(trial, '__file__', __file__):
        trial.main()


if __name__ == '__main__':
    main()
