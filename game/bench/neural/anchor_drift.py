"""E996. Is a 16-decision behavior memory a useful start on older menus?

Read only the linked E983 terminal receipts and held training trajectories.
Recompute seat histories in CPU float32. These reconstructed behavior
probabilities are a diagnostic, never a replacement for logged probabilities
during training. No game state, sampled moves or outcomes enter forward.
"""
import argparse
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

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import circuit_panels
import curve_replay
from dual_report import require
import published_window
import tempo_plan as plan


EXE = Path('bench/rust/target/release/trace7-sim.exe')
PIN = '3b109a0b476112e5e73bb9a7be0b22d40ee153f16ab65ff8f85fee77d051f383'
SAMPLE = 8


class Capture:
    def __init__(self, stream):
        self.stream = stream
        self.frame = None
        self.seats = [[[], []] for _ in range(SAMPLE)]

    def read(self, n):
        raw = self.stream.read(n)
        if self.frame is None:
            self.frame = struct.unpack('<4I', raw)
            return raw
        _, length, live, done = self.frame
        self.frame = None
        at = done*16
        for _ in range(live):
            i, size = struct.unpack_from('<II', raw, at)
            at += 8
            if i < len(self.seats):
                row = np.frombuffer(raw[at:at+2*size], dtype='<i2')
                require(row[4] in (0, 1) and (row[-int(row[0]):] == -1).all(), 'Invalid visible row')
                self.seats[i][int(row[4])].append(row)
            at += size*2
        require(at == length == len(raw), 'Missing replay body')
        return raw


def histories(files, job):
    require(sha256(EXE.read_bytes()).hexdigest() == PIN, 'Unexpected Windows simulator')
    parts = [curve_replay._task(EXE, job, lane+'/0000', files)[2:] for lane in plan.LANES]
    workload, choices, verdict = parts[0]
    require(all(p[:2] == parts[0][:2] and json.loads(p[2])['checked'] == json.loads(verdict)['checked']
                for p in parts) and len(json.loads(choices)) == 432, 'Unmatched training starts')
    env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
    env['TRACE7_POLICY_THREADS'] = '1'
    with TemporaryDirectory() as tmp:
        path = Path(tmp)/'workload.json'
        path.write_bytes(workload)
        with subprocess.Popen([EXE, 'shadow-policy', path], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              env=env) as child:
            try:
                capture = Capture(child.stdout)
                counts = curve_replay.check_frames(capture, child.stdin, json.loads(choices),
                                                    json.loads(verdict)['checked'], 384)
                child.stdin.close()
                require(child.wait(timeout=20) == 0 and not child.stdout.read(1)
                        and counts['games'] == 432 and capture.frame is None, 'Incomplete replay')
            except BaseException:
                child.kill()
                raise
    return capture.seats


def networks(attempt, name, files, course, archive, model):
    expected = {'scratch.pt': course.parents[name]['checkpoint']}
    for lane in plan.LANES:
        for i in (15, 39):
            stem = f'{lane}/{i:04d}'
            expected[stem+'.pt'] = json.loads(files[stem+'.ready.json'])['files']['.pt']
    seen = {}
    prefix = '.neural/'+name+'/'
    with (attempt/(name+'.tar.gz')).open('rb') as fp:
        require(file_digest(fp, 'sha256').hexdigest() == archive, 'Archive changed')
        fp.seek(0)
        with tarfile.open(fileobj=fp, mode='r|gz') as tar:
            for m in tar:
                key = m.name.removeprefix(prefix)
                if key not in expected:
                    continue
                require(m.name == prefix+key and m.isfile() and 0 < m.size <= 64 << 20 and key not in seen,
                        'Unexpected checkpoint member')
                raw = tar.extractfile(m).read()
                require(sha256(raw).hexdigest() == expected[key], 'Changed checkpoint')
                state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
                require(state['metadata']['teacher_free'] is True
                        and state['schema']['profile'] == 'manual-compact-9-pass', 'Foreign learner')
                net, _ = model.load(BytesIO(raw), state['schema'], torch.device('cpu'))
                seen[key] = net.eval()
    require(seen.keys() == expected.keys(), 'Missing endpoint')
    return seen


def stats(old, full, cached, masks):
    """Compare the logits-only KL derivative at fixed histories, before backpropagation."""
    def gap(a, b):
        return a.masked_fill(~masks, 0.) - b.masked_fill(~masks, 0.)

    def direction(logp):
        ratio = gap(logp, old)
        q = logp.exp()
        kl = (q*ratio).sum(1, keepdim=True)
        return kl.sum(), q*(ratio-kl)

    true_kl, g = direction(full)
    cached_kl, h = direction(cached)
    p, q = full.exp(), cached.exp()
    return dict(rows=len(p), true_kl=true_kl.item(), cached_kl=cached_kl.item(),
                stale_kl=(p*gap(full, cached)).sum().item(), tv=(p-q).abs().sum().item()/2,
                changed=int((p.argmax(1) != q.argmax(1)).sum()),
                dot=(g*h).sum().item(), g2=g.square().sum().item(), h2=h.square().sum().item())


@torch.inference_mode()
def measure(model, old, current, tapes):
    import anchor_memory as anchor
    width = model.state_width(old)
    require(width == model.state_width(current) == 192, 'Changed recurrent size')
    reference = torch.zeros((len(tapes), width))
    now = torch.zeros_like(reference)
    rows = []
    for start in range(0, max(map(len, tapes)), anchor.LENGTH):
        active = [i for i, tape in enumerate(tapes) if start < len(tape)]
        parts = [tapes[i][start:start+anchor.LENGTH] for i in active]
        frames = [r for part in parts for r in part+[part[-1]]*(anchor.LENGTH-len(part))]
        args = model.batch_rows(frames, old.device, old.spec)
        masks = args[2][:, :, 1] != 0
        valid = masks.sum(1) > 1
        valid &= torch.tensor([j < len(t) for t in parts for j in range(anchor.LENGTH)])
        def step(net, h):
            logits, _, _, memory = net(*args, h[active], compute_belief=False)
            require(torch.isfinite(logits[masks]).all() and logits[~masks].isneginf().all(), 'Invalid logits')
            return logits.double().log_softmax(1), memory

        old_log, parent = step(old, reference)
        full, fresh = step(current, now)
        cached, _ = step(current, reference)
        if valid.any():
            chunks = []
            for j, (i, part) in enumerate(zip(active, parts, strict=True)):
                seat = int(part[0][4])
                vectors = tuple(anchor._visible(r, seat) for r in part)
                targets = tuple(anchor._logs(old_log[j*anchor.LENGTH+k, :int(r[1])].float().numpy(), int(r[1]))
                                for k, r in enumerate(part))
                chunks.append(anchor.Chunk(i, seat, start, reference[i].numpy().tobytes(), vectors, targets))
            packed, fixed, selected = anchor.batch(chunks, current)
            require(all(torch.equal(a, b) for a, b in zip(packed, (*args, reference[active]), strict=True))
                    and torch.equal(valid, selected)
                    and torch.equal(fixed[valid], old_log.masked_fill(~masks, 0.).float()[valid]),
                    'Changed replay inputs or behavior targets')
        if start == 0:
            require(torch.equal(cached, full), 'Different zero-memory forecasts')
        elif valid.any():
            rows.append(stats(old_log[valid], full[valid], cached[valid], masks[valid]))
        # Only sequences with a full block can continue after this point.
        now[active] = fresh
        reference[active] = parent
    require(rows, 'No voluntary decisions after the first block')
    return {key: sum(row[key] for row in rows) for key in rows[0]}


def run(attempt):
    require(os.environ['CUDA_VISIBLE_DEVICES'] == '-1' and not torch.cuda.is_available()
            and attempt.parent.resolve(strict=True) == plan.TARGET.resolve(strict=True)
            and attempt.resolve(strict=True) == attempt.absolute(), 'Expected a CPU-only E983 review')
    torch.set_num_threads(1)
    report = json.loads((attempt/'tempo.verified.json').read_bytes())
    require(report['games'] == 69120 and len(report['devices']) == 2, 'Incomplete E983 study')
    course = plan.course(attempt.parent)
    field = circuit_panels.study(relay=True)
    field.reference()
    root = (field.source/circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    require(Path(model.__file__).resolve() == root/'model.py', 'Use the frozen policy')
    sys.path.pop(0)
    for slot, job in enumerate(plan.jobs()):
        name = job['name']
        files, window, digest = published_window.read(attempt, job)
        device = report['devices'][slot]
        require(window['terminal'] and window['count'] == 80 and digest == device['archive']
                and course.parents[name] == device['detail']['parent'], 'Different terminal weights')
        samples = histories(files, name)
        nets = networks(attempt, name, files, course, digest, model)
        print(json.dumps(dict(job=name, archive=digest, lengths=[[len(t) for t in pair] for pair in samples])),
              flush=True)
        for seat in (0, 1):
            tapes = [pair[seat] for pair in samples]
            for arm, learner in device['detail']['training'].items():
                for age in (16, 40):
                    key = f"{learner['lane']}/{age-1:04d}.pt"
                    result = measure(model, nets['scratch.pt'], nets[key], tapes)
                    print(json.dumps(dict(job=name, seat=seat, arm=arm, age=age, **result), allow_nan=False),
                          flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    run(cli.parse_args().attempt)
