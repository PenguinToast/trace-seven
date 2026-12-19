"""E487. Test the E471 board cast inside both passes of the pinned E428 learner.

From game/ with Torch and Bun:
python -IB bench/neural/join_probe.py --exe .neural/triage-e459/build-projection/release/trace7-sim.exe
Use --cuda only on the matched worker image. This tests numerics, never speed.
No new games, published checkpoints or privileged labels. The behavior
distribution, input memory and old values are synthetic test fixtures.
"""
import argparse
from collections import defaultdict
from contextlib import nullcontext
from hashlib import sha256
from io import BytesIO
import json
import math
import os
from pathlib import Path
import sys
import tarfile
import tempfile
from types import SimpleNamespace
from unittest.mock import patch

if __name__ == '__main__':
    os.environ.update(OMP_NUM_THREADS='1', MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1',
                      CUBLAS_WORKSPACE_CONFIG=':4096:8', TRACE7_POLICY_THREADS='4')

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import join_learner


PACKAGE = Path('.neural/cloud-ordered-curve-e428/inputs.tar.gz')
SOURCE = '.neural/bounded-ab-source/'
PACKAGE_SHA = 'f2b357e8770c8fa289ea7301cee9a29cf23b7e3d1fed5d81c085da578feaaba7'
PARENT = Path('.neural/parent-e470/scratch.pt')
PARENT_SHA = '5bf66678dd7cb15d7ea410abc8376f41cb47396deba8b77e3b4d7a2d71b9667c'
ARCHIVE = Path('.neural/replay-e453c')
TAPES = ('a0-0000', 'b1-0000', 'b0-0013')


def require(ok, error):
    if not ok:
        raise ValueError(error)


def prepare(package, root):
    # Reconstruct only the pinned Python tree and its printed features.
    import re
    with package.open('rb') as f:
        digest = sha256()
        for chunk in iter(lambda: f.read(1 << 20), b''):
            digest.update(chunk)
        require(digest.hexdigest() == PACKAGE_SHA, 'Changed E428 input')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as archive:
            for item in archive:
                if not item.name.startswith(SOURCE):
                    continue
                name = item.name[len(SOURCE):]
                if name != 'data/cards.json' and not re.fullmatch(r'bench/neural/\w+\.py', name):
                    continue
                require(item.isfile() and item.size < 1 << 24, 'Bad member')
                path = root/name
                path.parent.mkdir(exist_ok=True, parents=True)
                with path.open('xb') as target:
                    target.write(archive.extractfile(item).read())
    folder = root/'bench/neural'
    (folder/'joined_model.py').write_bytes(join_learner.inject((folder/'model.py').read_bytes()))
    return folder


def capture(path, exe, deals, *, decay=.85):
    from native_replay import replay
    from sparse_projection import marker
    from ordered_learner import verify
    from learning import Sequence, credit
    proof = marker(path)
    for suffix in ('.audit.json', '.choices.json', '.json'):
        require(sha256(path.with_suffix(suffix).read_bytes()).hexdigest() == proof['files'][suffix],
                'Changed E428 transcript')
    coverage = verify(proof['log'])
    choices = json.loads(path.with_suffix('.choices.json').read_bytes())
    winners = json.loads(path.with_suffix('.audit.json').read_bytes())['checked']
    selected = set(deals)
    require(len(selected) == len(deals) and selected and selected <= set(range(432)), 'Invalid deal sample')
    seen = [0]*432
    seats = defaultdict(list)

    def observe(batch):
        for item in batch:
            i = item['i']
            if i in selected:
                row = np.frombuffer(item['row'], dtype='<i2').copy()
                row[2] = choices[i][seen[i]]
                seats[i, item['side']].append(row)
            seen[i] += 1

    audit = replay(path, exe, observe=observe)
    require(audit['complete'] == audit['games'] == 432 and not audit['recovered']
            and audit['rows'] == coverage['observations'] and seen == list(map(len, choices))
            and len(seats) == 2*len(selected), 'Incomplete accepted replay')
    rng = np.random.default_rng(487)
    sequences = []
    for (i, side), rows in sorted(seats.items()):
        hidden = rng.uniform(-1., 1., (len(rows), 192)).astype(np.float32)
        hidden[0] = 0
        samples = [(-math.log(int(row[1])), float(rng.uniform(-.8, .8)), h)
                   for row, h in zip(rows, hidden, strict=True)]
        seq = Sequence(rows, 1 if winners[i]['winner'] == side else -1, samples)
        credit(seq, decay, .95)
        sequences.append(seq)
    return sequences, audit['rows']


def digest(value):
    """Compare every bit, including signed zero. Unused parameters stay unused."""
    if value is None:
        return None
    data = value.detach().cpu().contiguous()
    return str(data.dtype), list(data.shape), sha256(data.reshape(-1).view(torch.uint8).numpy()).hexdigest()


def compare(expected, actual):
    require(expected.keys() == actual.keys(), 'Changed evidence coverage')
    for name in expected:
        if expected[name] != actual[name]:
            raise ValueError('Changed '+str(name))


def run(module, parent, cache, device, bf16, treatment):
    import learning
    import native
    from ordered_learner import Ordered
    net = module.Policy(parent['schema'], **parent['config'])
    require(net.catalog_hash == parent['catalog_hash'], 'Changed printed features')
    net.load_state_dict(parent['model'])
    net.to(device)
    net.configure_indexing('padding')
    opt = native.native_optimizer(net, 3e-6)
    args = SimpleNamespace(epochs=2, length=16, batch=1024, bf16=bf16, profile=True, bucket=True,
                           stream_audit=True, audit_workers=12, current_links=True, forced_passes=True,
                           belief_mode='none', catalogue_padding=True, ppo_no_prefill=True,
                           resident=True, pack_readout=False, reference=False, repair_mismatches=True,
                           persistent_audit=True, overlap_credit=True, entropy=.003, kl_penalty=.2)
    ordered = Ordered(args, cache, True)
    rng = np.random.default_rng(487)
    evidence = {}
    steps = 0
    update, clip = learning.update, torch.nn.utils.clip_grad_norm_

    def forward(module, inputs, outputs):
        for i, output in enumerate(outputs):
            evidence[steps, 'output', i] = digest(output)

    def gradients(params, *a, **kw):
        for name, p in net.named_parameters():
            evidence[steps, 'before clip', name] = digest(p.grad)
        return clip(params, *a, **kw)

    def step(model, optimizer, blocks, length, rl, amp, *a, **kw):
        nonlocal steps
        # The original epoch enables BF16 only on CUDA. Exercise the exact
        # update body on CPU under both precision modes as a portability check.
        require(amp == (bf16 and device == 'cuda'), 'Unexpected precision')
        metrics = update(model, optimizer, blocks, length, rl, bf16, *a, **kw)
        evidence[steps, 'metrics'] = digest(metrics)
        for name, p in net.named_parameters():
            evidence[steps, 'weight', name] = digest(p)
            for key, value in opt.state.get(p, {}).items():
                evidence[steps, 'optimizer', name, key] = digest(value)
        steps += 1
        return metrics

    with (patch.object(learning, 'update', step), patch.object(torch.nn.utils, 'clip_grad_norm_', gradients),
          net.register_forward_hook(forward), join_learner.use(net) if treatment else nullcontext() as counts):
        for i in range(2):
            evidence[i, 'epoch'] = ordered.run(learning.epoch, net, opt, cache.sequences, args, rng,
                                                rl=True, resident=cache)
    record = ordered.finish()
    require(steps == sum(x['backward'] for x in record['passes'])
            and all({k[0] for k, v in evidence.items() if k[1] == field and v is not None} == set(range(steps))
                    for field in ('before clip', 'weight', 'optimizer', 'output', 'metrics')),
            'Missing optimizer evidence')
    if treatment:
        eligible = record['fallback'] != 'dense'
        require(counts['shared'] == (steps if bf16 and eligible else 0)
                and counts['dense'] == (steps if not bf16 and eligible else 0)
                and all(counts[k] == (sum(p[k] for p in record['passes']) if eligible else 0)
                        for k in ('board', 'actions')), 'Missing join coverage')
    evidence['coverage'] = record
    return evidence, counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--tape', choices=TAPES, default=TAPES[0])
    parser.add_argument('--deals', type=int, nargs='+', default=[0])
    parser.add_argument('--cuda', action='store_true')
    args = parser.parse_args()
    torch.set_num_threads(1)
    torch.manual_seed(487)
    torch.use_deterministic_algorithms(True)
    torch.utils.deterministic.fill_uninitialized_memory = False
    device = 'cuda' if args.cuda else 'cpu'
    with tempfile.TemporaryDirectory() as folder:
        src = prepare(PACKAGE, Path(folder))
        sys.path.insert(0, str(src))
        import model
        import joined_model
        import resident
        require(all(Path(m.__file__).parent == src for m in (model, joined_model, resident)),
                'Expected frozen learner modules')
        data = PARENT.read_bytes()
        require(sha256(data).hexdigest() == PARENT_SHA, 'Changed E428 parent')
        parent = torch.load(BytesIO(data), map_location='cpu', weights_only=True)
        require(parent['metadata']['teacher_free'] is True and parent['config'] ==
                dict(width=192, depth=3, mechanics=True), 'Wrong parent')
        sequences, rows = capture(ARCHIVE/(args.tape+'.json'), args.exe, args.deals)
        cache = resident.Resident(sequences, parent['schema'], 16, device, beliefs=False)
        for amp in (True, False):
            expected, _ = run(model, parent, cache, device, amp, False)
            actual, counts = run(joined_model, parent, cache, device, amp, True)
            compare(expected, actual)
            record = actual['coverage']
            print(json.dumps(dict(tape=args.tape, deals=args.deals, verified_rows=rows, device=device,
                                  observations=record['observations'], fallback=record['fallback'],
                                  bf16=amp, join=counts, compared=len(expected), exact=True)), flush=True)


if __name__ == '__main__':
    main()
