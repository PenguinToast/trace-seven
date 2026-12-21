"""E1004. Measure the influence of historical KL on actual AdamW steps.

Run anchor_sensitivity.py E983_ATTEMPT with CUDA hidden. Fixed-action
CPU reconstruction for scale selection only. No network or optimizer
is published. Age 16 stresses the proposed eight-age retention limit.
"""
from copy import deepcopy
from hashlib import file_digest, sha256
from io import BytesIO
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_drift as drift
from dual_report import require


class Answers(drift.Capture):
    """Attach sampled indices to owned copies, leaving the referee stream intact."""

    def __init__(self, stream, moves):
        super().__init__(stream)
        self.moves = moves

    def read(self, n):
        frame = self.frame
        data = super().read(n)
        if frame is None:
            return data
        _, size, count, end = frame
        pos = end*16
        for _ in range(count):
            deal, words = struct.unpack_from('<II', data, pos)
            pos += 8
            if deal < len(self.seats):
                seat, = struct.unpack_from('<h', data, pos+8)
                hist = self.seats[deal][seat]
                row = hist[-1].copy()
                row[2] = self.moves[deal][sum(map(len, self.seats[deal]))-1]
                hist[-1] = row
            pos += words*2
        require(pos == size, 'Incomplete training frame')
        return data


def fresh(files, job, lane, learning, games, *, iteration=16):
    _, _, work, moves, verdict = drift.curve_replay._task(drift.EXE, job, f'{lane}/{iteration:04d}', files)
    moves = json.loads(moves)
    evidence = json.loads(verdict)['checked']
    env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
    env['TRACE7_POLICY_THREADS'] = '1'
    with TemporaryDirectory() as tmp:
        src = Path(tmp)/'schedule.json'
        src.write_bytes(work)
        with subprocess.Popen([drift.EXE, 'shadow-policy', src], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, env=env) as child:
            try:
                collector = Answers(child.stdout, moves)
                collector.seats = [[[], []] for _ in range(games)]
                counts = drift.curve_replay.check_frames(collector, child.stdin, moves, evidence, 384)
                child.stdin.close()
                require(child.wait(timeout=20) == 0 and not child.stdout.read(1) and counts['games'] == 432,
                        'Incomplete fresh replay')
            except BaseException:
                child.kill()
                raise
    seqs = []
    for deal, pair in enumerate(collector.seats):
        require(sum(map(len, pair)) == len(moves[deal]), 'Missing actions')
        for seat, rows in enumerate(pair):
            win = 1 if evidence[deal]['winner'] == ('corp', 'runner')[seat] else -1
            rows[-1][3] = win
            seqs.append(learning.Sequence(rows, win, []))
    return seqs


@torch.no_grad()
def reconstruct(net, histories, model, sequences, anchor, *, old):
    """Eight games, both seats. Advance GRU state along all real observations."""
    h = torch.zeros((len(histories), model.state_width(net)))
    chunks = []
    for start in range(0, max(map(len, histories)), 16):
        live = [i for i, rows in enumerate(histories) if start < len(rows)]
        parts = [histories[i][start:start+16] for i in live]
        rows = [row for t in parts for row in t+[t[-1]]*(16-len(t))]
        inputs = model.batch_rows(rows, net.device, net.spec)
        logits, values, _, next_h = net(*inputs, hidden=h[live], compute_belief=False)
        log = logits.float().log_softmax(1).numpy()
        for j, (i, part) in enumerate(zip(live, parts, strict=True)):
            seat = i % 2
            require(all(r[4] == seat for r in part), 'Seat changed')
            state = h[i].numpy().copy()
            if old:
                chunks.append(anchor.Chunk(i//2, seat, start, state.tobytes(),
                    tuple(anchor._visible(r, seat) for r in part),
                    tuple(anchor._logs(log[16*j+k, :int(r[1])], int(r[1])) for k, r in enumerate(part))))
            else:
                for k, r in enumerate(part):
                    idx = j*16+k
                    require(0 <= r[2] < r[1], 'Missing verified action')
                    sequences[i].behavior.append((float(log[idx, r[2]]), float(values[idx]),
                                                 state if k == 0 else None))
        h[live] = next_h
    return chunks


def optimizer_state(attempt, job, files, lane, digest):
    key = lane+'/0015'
    expected = json.loads(files[key+'.ready.json'])['files']['.pt']
    with (attempt/(job+'.tar.gz')).open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == digest, 'Changed E983 archive')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as tar:
            for item in tar:
                if item.name == '.neural/'+job+'/'+key+'.pt':
                    require(item.isfile() and 0 < item.size <= 64 << 20, 'Wrong optimizer member')
                    raw = tar.extractfile(item).read()
                    require(sha256(raw).hexdigest() == expected, 'Wrong optimizer hash')
                    opt = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['optimizer']
                    group, = opt['param_groups']
                    require(group['lr'] == 3e-6 and len(opt['state']) == 100
                            and group['betas'] == (.9, .999), 'Wrong base optimizer')
                    group.update(fused=False, foreach=False)
                    return opt
    raise ValueError('Missing optimizer')


def vector(tensors):
    return torch.cat([x.detach().flatten() for x in tensors])


def cosine(left, right):
    # FP32 reductions over the whole model can exceed one on identical vectors.
    left, right = left.double(), right.double()
    return float(left @ right/(left.norm()*right.norm()))


def flat_penalty(params, penalty):
    match = {id(p): g for p, g in zip(penalty.params, penalty.gradients, strict=True)}
    return vector(match[id(p)] if id(p) in match else torch.zeros_like(p) for p in params)


def adam(net, opt, params, grads, memory, beta):
    """Evaluate exactly one counterfactual step. Caller restores weights and Adam before reuse."""
    for p, g in zip(params, grads, strict=True):
        p.grad = g.clone()
    memory.add(beta)
    norm = torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
    opt.step()
    return norm.item(), vector(params)

def study(job, net, opt_state, archived, seqs, learning, penalty, seed, steps, passes):
    rng = np.random.default_rng(seed)
    sampled = [c for c in archived if c.deal < 4]
    rng.shuffle(sampled)
    require(len(sampled) >= 64, 'Insufficient replay blocks')
    selected = sampled[:64]
    start = perf_counter()
    term = penalty.measure(net, selected)
    held = [penalty.measure(net, [c for c in archived if c.deal >= 4 and c.seat == i])
            for i in (0, 1)]
    print(json.dumps(dict(job=job, replay=term.cost, held=[r.cost for r in held], steps=steps,
                          blocks=len(archived), measured_s=perf_counter()-start)), flush=True)
    # Reconstruct two ordinary passes over the small subset and use full
    # 64-block minibatches only. Always advance on the zero-KL reference.
    opt = torch.optim.AdamW(net.parameters(), lr=3e-6, fused=False, foreach=False)
    opt.load_state_dict(opt_state)
    index = 0
    for epoch in range(passes):
        for chunk in learning.batches(seqs, 16, 1024, rng, bucket=True):
            if len(chunk) < 64:
                continue
            learning.update(net, opt, chunk, 16, True, False, .003, .2, beliefs=False, backward_only=True)
            params = tuple(p for p in net.parameters() if p.grad is not None)
            grads = tuple(p.grad.detach().clone() for p in params)
            original = vector(params)
            saved = deepcopy(opt.state_dict())
            direction = vector(grads)
            aux = flat_penalty(params, term)
            other = [flat_penalty(params, r) for r in held]
            require(len(params) == len(saved['state']) and len(params) == 100,
                    'Different optimizer coverage')
            def restore():
                with torch.no_grad():
                    parts = original.split([p.numel() for p in params])
                    for p, src in zip(params, parts, strict=True):
                        p.copy_(src.view_as(p))
                opt.load_state_dict(deepcopy(saved))
            base_norm, base = adam(net, opt, params, grads, term, 0.)
            change = base-original
            require(change.norm() > 0, 'Zero AdamW change')
            rows = []
            for beta in (.03, .1, .3, .03*steps):
                restore()
                norm, alt = adam(net, opt, params, grads, term, beta)
                diff = alt-base
                rows.append(dict(beta=beta, clip_norm=norm, relative=float(diff.norm()/change.norm()),
                                 fresh=float(direction @ diff), own=float(aux @ diff),
                                 held=[float(g @ diff) for g in other]))
            restore()
            _, repeated = adam(net, opt, params, grads, term, 0.)
            require(torch.equal(base, repeated), 'Unmatched AdamW step after counterfactuals')
            index += 1
            now = penalty.measure(net, selected)
            latest = flat_penalty(params, now)
            print(json.dumps(dict(job=job, epoch=epoch, batch=index, raw=base_norm, aux=float(aux.norm()),
                                  adam=float(change.norm()), cosine=cosine(direction, aux),
                                  held_cos=[cosine(aux, g) for g in other], cost=now.cost,
                                  stale_cos=cosine(latest, aux), stale_ratio=float(latest.norm()/aux.norm()),
                                  arms=rows), allow_nan=False), flush=True)
    require(index >= passes, 'Expected full PPO minibatches')


def run(attempt, passes, device, *, games=drift.SAMPLE, probe=study):
    require(os.environ['CUDA_VISIBLE_DEVICES'] == '-1' and not torch.cuda.is_available()
            and attempt.parent.resolve(strict=True) == drift.plan.TARGET.resolve(strict=True)
            and attempt.resolve(strict=True) == attempt.absolute(), 'Expected the CPU-only E983 review')
    torch.set_num_threads(3)
    raw = (attempt/'tempo.verified.json').read_bytes()
    require(sha256(raw).hexdigest() == 'c6627363fbd773fc885d715b76012e82b18b4875467e6ffd7887d7faa57897e6',
            'Changed E983 report')
    report = json.loads(raw)
    course = drift.plan.course(attempt.parent)
    field = drift.circuit_panels.study(relay=True)
    field.reference()
    root = (field.source/drift.circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    import learning
    require(all(Path(m.__file__).resolve() == root/(m.__name__+'.py') for m in (model, learning)),
            'Expected frozen policy and update')
    sys.path.pop(0)
    import anchor_memory as anchor
    from anchor_refresh import Penalty
    for slot, job in enumerate(drift.plan.jobs()):
        if device is not None and slot != device:
            continue
        name = job['name']
        files, window, digest = drift.published_window.read(attempt, job)
        meta = report['devices'][slot]
        require(window['terminal'] and window['count'] == 80 and digest == meta['archive']
                and course.parents[name] == meta['detail']['parent'], 'Different terminal course')
        lane = meta['detail']['training']['base']['lane']
        args = json.loads(files[lane+'/args.json'])
        require((args['lr'], args['batch'], args['length'], args['kl_penalty'], args['entropy'])
                == (3e-6, 1024, 16, .2, .003), 'Unexpected training recipe')
        tables = drift.histories(files, name)
        seqs = fresh(files, name, lane, learning, games)
        nets = drift.networks(attempt, name, files, course, digest, model)
        net = nets[lane+'/0015.pt']
        old = reconstruct(nets['scratch.pt'], [s for pair in tables for s in pair], model, None, anchor, old=True)
        for first in range(0, len(seqs), 16):
            group = seqs[first:first+16]
            reconstruct(net, [s.rows for s in group], model, group, anchor, old=False)
            if games > drift.SAMPLE and first % 128 == 0:
                print(json.dumps(dict(job=name, reconstructed=(first+len(group))//2)), flush=True)
        for seq in seqs:
            learning.credit(seq, .8, .95)
        opt = optimizer_state(attempt, name, files, lane, digest)
        marker = json.loads(files[lane+'/0016.ready.json'])
        steps = marker['log'][-1]['shared']['passes'][0]['steps']
        require(180 <= steps <= 220, 'Unexpected PPO step count')
        probe(name, net, opt, old, seqs, learning, Penalty, 10040+slot, steps, passes)


if __name__ == '__main__':
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--device', type=int, choices=(0, 1))
    cli.add_argument('--passes', type=int, default=2, choices=(1, 2))
    args = cli.parse_args()
    run(args.attempt, args.passes, args.device)
