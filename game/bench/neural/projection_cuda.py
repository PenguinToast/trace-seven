"""E464. Rebuild both E428 shuffled passes and test E456 on every layout.

The operator can import constants without a Torch installation. No model,
optimizer or privileged targets are loaded. States and derivatives are synthetic.
"""
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import struct
from time import time


DATA = Path('.neural/study/projection-e464')
EXE = '.neural/progress-e459'
SIM = '2296c4bc7dec6e2eccee0839484f624833cb5275fff93721d9ada8f3d1d050a9'
TAPES = ('a0-0000', 'b1-0000')
FALLBACK = 'b0-0013'
PREVIOUS = 'b0-0012'
WARM = 2
FIELDS = ('output', 'input_grad', 'send.layer.0.weight', 'send.layer.0.bias',
          'receive.layer.weight', 'local_norm.weight', 'local_norm.bias')
# Independent Windows E459 over all 432 accepted TS receipts per tape. Includes
# every padded address in both passes and E456's six sentinel positions.
LAYOUTS = {
    'a0-0000': 'b852e7e1b7724be085373b6c0d5cd68a79ff8f29841966905cba9d0f11c6fb04',
    'b1-0000': 'b1d9682599323e20126f136589f6bc799b0435dfff8f390032d8a07418a9241b',
    'b0-0013': 'eec3119573356fcc295304050cba581c332f3c41c1ee35054c542d5af0111eba',
}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def verify_capture(label, capture):
    data = json.dumps(capture, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()
    require(sha256(data).hexdigest() == LAYOUTS[label], 'Changed E428 replay or projection layouts')


def layouts(path, exe):
    """Every physical address is checked before padding or taking a fallback."""
    import numpy as np
    import torch
    import sparse_projection as sparse
    from ordered_learner import verify
    from learning import Sequence, batches
    from native_replay import replay

    record = sparse.marker(path)
    for suffix in ('.json', '.choices.json', '.audit.json'):
        require(sha256(path.with_suffix(suffix).read_bytes()).hexdigest() == record['files'][suffix],
                'Changed E428 round evidence')
    coverage = verify(record['log'])
    args = record['identity']['args']
    rng = np.random.default_rng(int(args[args.index('--seed')+1]))
    if path.stem == FALLBACK:
        rng.bit_generator.state = sparse.marker(path.with_name(PREVIOUS+'.json'))['shuffle']
    seats = defaultdict(list)

    def observe(batch):
        for item in batch:
            data = np.frombuffer(item['row'], dtype='<i2')
            b, a = map(int, data[:2])
            links = data[52:52+32*b].reshape(b, 32)[:, 20:22].copy()
            seats[item['i'], item['side']].append((b, a, links))

    audit = replay(path, exe, observe=observe)
    require(audit['complete'] == audit['games'] == 432 and len(seats) == 864
            and audit['rows'] == coverage['observations'] and not audit['recovered'],
            'Incomplete accepted-game replay')
    sequences = [Sequence(seats[k], 1) for k in sorted(seats)]
    peaks = [0, 0]
    passes = []
    for counts in coverage['passes']:
        layouts = []
        actions = board = 0
        for blocks in batches(sequences, 16, 1024, rng, bucket=True):
            rows = [s.rows[min(j, len(s.rows)-1)] for s, k in blocks for j in range(k, k+16)]
            widths = np.array([r[0] for r in rows])
            width = int(widths.max())
            actions += len(rows)*max(r[1] for r in rows)
            board += len(rows)*width
            links = np.zeros((len(rows), width, 2), dtype=np.int32)
            for i, (b, _, pointers) in enumerate(rows):
                links[i, :b] = pointers
            require(not (links < 0).any() and not (links > widths[:, None, None]).any(),
                    'Link outside live observation')
            # Include null self-sends exactly as in ordered_learner.inspect_links.
            origin = np.arange(1, width+1)
            bases = np.arange(len(rows))[:, None]*width
            for k in (0, 1):
                col = links[..., k]
                dest = bases + np.where(col, col, origin)
                peaks[k] = max(peaks[k], int(np.bincount(dest.ravel()).max()))
            layouts.append(torch.from_numpy(links))
        require(counts == dict(forward=len(layouts), backward=len(layouts), actions=actions, board=board),
                'Changed E428 batch population')
        passes.append(layouts)
    require(peaks == coverage['peaks'] and rng.bit_generator.state == record['shuffle'],
            'Changed fan-in or final shuffle')
    return audit, coverage, passes


def sentinels(layouts):
    return [(i, layouts[i]) for i in (0, len(layouts)//2, len(layouts)-1)]


def layout_proof(rows, fallback):
    """Commit every selected address, batch position and projected row count."""
    import sparse_projection as sparse
    h = sha256()
    board = send = receive = 0
    for i, links in rows:
        sparse.guard(links, fallback)
        n, width, _ = links.shape
        h.update(struct.pack('<3I', i, n, width))
        h.update(links.numpy().tobytes())
        board += n*width
        if fallback == 'none':
            a, b = sparse.selectors(links, 'cpu')
            send += len(a)
            receive += len(b)
        else:
            send += n*width
            receive += n*width
    return dict(layout=h.hexdigest(), batches=len(rows), board=board, send=send, receive=receive)


def error_summary():
    return {name: dict(exact=0, max_abs=0., relative_l2=0.) for name in FIELDS}


def measure(slot, epoch, rows, fallback, proof, *, device, bf16):
    """First pair for fidelity, then both warm orders. Include CPU selectors and upload."""
    import torch
    import sparse_projection as sparse

    require(len(rows) == proof['batches'], 'Missing projection batch')
    cuda = device == 'cuda'
    errors = error_summary()
    times = [[0., 0.] for _ in range(WARM+1)]
    first = (slot + epoch) % 2
    sends = receives = 0
    if cuda:
        torch.cuda.reset_peak_memory_stats()
    start = time()
    for i, links in rows:
        torch.manual_seed(453 + epoch*1000 + i)
        net = sparse.Messages().to(device)
        x = torch.randn(*links.shape[:2], 192, device=device, requires_grad=True)
        upstream = torch.randn_like(x)
        board = torch.zeros(*links.shape[:2], 32, dtype=torch.int32, device=device)
        board[..., 20:22] = links
        for j, total in enumerate(times):
            pair = {}
            for mode in ((first+j) % 2, (first+j+1) % 2):
                elapsed, out = sparse.evaluate(net, x, upstream, board, links,
                                               fallback=fallback, sparse=bool(mode), bf16=bf16)
                total[mode] += elapsed
                if j == 0:
                    pair[mode] = out
                if mode:
                    a, b = net.send.index, net.receive.index
                    require((a is None) == (b is None) == (fallback != 'none'), 'Wrong projection route')
                    sends += len(a) if a is not None else x.shape[0]*x.shape[1]
                    receives += len(b) if b is not None else x.shape[0]*x.shape[1]
                del out
            if j == 0:
                require(pair[0].keys() == pair[1].keys() == errors.keys(), 'Missing projection gradients')
                for name, summary in errors.items():
                    diff = sparse.difference(pair[0][name], pair[1][name])
                    summary['exact'] += int(diff['exact'])
                    for k in ('max_abs', 'relative_l2'):
                        summary[k] = max(summary[k], diff[k])
                del pair
        del net, x, upstream, board
    require(sends == len(times)*proof['send'] and receives == len(times)*proof['receive'],
            'Incomplete projection coverage')
    return dict(epoch=epoch, precision='bf16' if bf16 else 'fp32', first=first, **proof,
                unix_start=start, unix_end=time(), comparisons=errors, pairs_s=times,
                peak_bytes=torch.cuda.max_memory_allocated() if cuda else 0)
