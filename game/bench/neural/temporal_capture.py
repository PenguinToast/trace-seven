"""E1020. Read three 120-update-spaced snapshots per Scratch lineage on CPU.

Run temporal_capture.py STRIDE_ATTEMPT CREDIT_ATTEMPT OUTPUT from the
operator game directory with CUDA hidden. Replay all 432 accepted games
per learner. Keep compact menu logits for a fixed, registration-disjoint
subset of ordinary openings. Never use these tables to train a policy.
"""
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

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion
import anchor_drift as drift
import circuit_panels
import credit_results as credit
from dual_report import digest, require
import published_window
import stride_results as stride


CALIBRATION, TEST = 16, 80
SIZE = CALIBRATION + TEST
LANES = ('lane0', 'lane1')


def select(pairs):
    """Use each registration at most once, including across the calibration boundary."""
    require(len(pairs) == 432, 'Missing registrations')
    seen, selected = set(), []
    order = np.random.default_rng(1020).permutation(430)
    for i in order:
        keys = []
        for side, deck in zip(('corp', 'runner'), pairs[i], strict=True):
            require(deck['side'] == side, 'Unexpected seat')
            keys.append((side, deck['identity'], tuple(sorted(deck['cards'].items()))))
        if not seen.intersection(keys):
            selected.append(int(i))
            seen.update(keys)
            if len(selected) == SIZE:
                return selected
    raise ValueError('Insufficient disjoint registrations')


def archive(reader, attempt, job, course, scripts, indices):
    name = job['name']
    files, manifest, pin = published_window.read(attempt, job)
    reader._review(files, manifest, job, course, scripts)
    require(manifest['count'] >= 2*(121 if reader is credit else 240), 'Short snapshot')
    expected = {}
    for lane in LANES:
        for index in indices:
            stem = f'{lane}/{index:04d}'
            ready = files[stem+'.ready.json']
            require(digest(ready) == manifest['markers'][stem], 'Wrong checkpoint marker')
            expected[f'.neural/{name}/{stem}.pt'] = json.loads(ready)['files']['.pt']
    saved = {}
    with (attempt/(name+'.tar.gz')).open('rb') as source:
        require(file_digest(source, 'sha256').hexdigest() == pin, 'Snapshot rotated during read')
        source.seek(0)
        with tarfile.open(fileobj=source, mode='r|gz') as tar:
            for item in tar:
                if item.name in expected:
                    require(item.isfile() and 0 < item.size <= 64 << 20 and item.name not in saved,
                            'Invalid weight member')
                    raw = tar.extractfile(item).read()
                    require(digest(raw) == expected[item.name], 'Checkpoint changed')
                    saved[item.name] = raw
    require(saved.keys() == expected.keys(), 'Missing retained weight')
    print(name, pin, manifest['count'], flush=True)
    prefix = '.neural/'+name+'/'
    return files, manifest, pin, {k.removeprefix(prefix): data for k, data in saved.items()}


class History(list):
    def __init__(self):
        super().__init__()
        self.choices = []


class Capture:
    """Tee accepted frames without retaining the other 336 histories."""

    def __init__(self, stream, choices, ids):
        self.stream = stream
        self.frame = None
        self.choices = choices
        self.seats = {i: (History(), History()) for i in ids}

    def read(self, n):
        raw = self.stream.read(n)
        if self.frame is None:
            self.frame = struct.unpack('<4I', raw)
            return raw
        _, _, live, done = self.frame
        self.frame = None
        at = done*16
        for _ in range(live):
            i, size = struct.unpack_from('<II', raw, at)
            at += 8
            pair = self.seats.get(i)
            if pair:
                row = np.frombuffer(raw[at:at+2*size], dtype='<i2')
                trace = pair[int(row[4])]
                trace.choices.append(self.choices[i][sum(map(len, pair))])
                trace.append(row)
            at += size*2
        require(at == n == len(raw), 'Truncated replay frame')
        return raw


def collect(data, choices, checked, counts, ids):
    env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
    env['TRACE7_POLICY_THREADS'] = '1'
    with TemporaryDirectory() as tmp:
        work = Path(tmp)/'round.json'
        work.write_bytes(data)
        with subprocess.Popen([drift.EXE, 'shadow-policy', work], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, env=env) as child:
            try:
                capture = Capture(child.stdout, choices, ids)
                got = drift.curve_replay.check_frames(capture, child.stdin, choices, checked, 384)
                child.stdin.close()
                require(child.wait(timeout=20) == 0 and not child.stdout.read(1)
                        and capture.frame is None and got == {k: counts[k] for k in got},
                        'Incomplete accepted Rust readback')
            except BaseException:
                if child.poll() is None:
                    child.kill()
                raise
    traces = []
    for i in ids:
        pair = capture.seats[i]
        require(all(pair) and sum(map(len, pair)) == len(choices[i]), 'Missing history')
        traces.extend(pair)
    return traces


def load(raw, model, rate):
    state = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    group, = state['optimizer']['param_groups']
    require(state['metadata']['teacher_free'] is True and group['lr'] == rate
            and state['schema']['profile'] == 'manual-compact-9-pass'
            and state['config'] == dict(width=192, depth=3, mechanics=True), 'Unexpected model')
    net, _ = model.load(BytesIO(raw), state['schema'], torch.device('cpu'))
    return net.eval()


@torch.inference_mode()
def evaluate(nets, model, learning, traces, checked, ids):
    """Rebuild independent same-seat GRUs through singleton and voluntary menus."""
    width = model.state_width(nets[-1])
    require(all(n.spec == nets[-1].spec and model.state_width(n) == width for n in nets),
            'Different input schema')
    memories = torch.zeros(3, len(traces), width)
    scores = [[] for t in traces]
    for at in range(0, max(map(len, traces)), 16):
        active = [j for j, t in enumerate(traces) if at < len(t)]
        for k in range(0, len(active), 20):
            group = active[k:k+20]
            parts = [traces[j][at:at+16] for j in group]
            rows = [row for part in parts for row in part + [part[-1]]*(16-len(part))]
            # The first four fields contain counts and blank labels.
            batch = model.batch_rows(rows, 'cpu', nets[-1].spec)
            logits = []
            for m, net in enumerate(nets):
                policy, value, _, final = net(*batch, hidden=memories[m, group], compute_belief=False)
                memories[m, group] = final
                logits.append(policy)
            packed = torch.stack(logits, dim=-1).numpy()
            old = value.numpy()
            for b, j in enumerate(group):
                for t, row in enumerate(parts[b]):
                    n, idx = int(row[1]), b*16+t
                    require(row[4] == j % 2 and row[2] == -1 and row[3] == 0,
                            'Choice, result or wrong seat in inference')
                    scores[j].append((float(old[idx]), packed[idx, :n].copy()))
        if at % 512 == 0:
            print('Recurrent step', at, 'live', len(active), flush=True)
    labels, legal = [], []
    for j, trace in enumerate(traces):
        winner = checked[ids[j//2]]['winner']
        result = 1 if winner == ('corp', 'runner')[j % 2] else -1
        seq = learning.Sequence(trace, result, [(0., v, None) for v, _ in scores[j]])
        require(len(trace) == len(trace.choices) == len(scores[j]), 'Incomplete score history')
        learning.credit(seq, .8, .95)
        for t, (v, menu) in enumerate(scores[j]):
            if len(menu) > 1:
                labels.append((j//2, j%2, len(menu), trace.choices[t], seq.advantages[t], result-v))
                legal.append(menu)
    return np.array(labels, dtype=np.float64), np.concatenate(legal)


def recipe(files, lane):
    args = json.loads(files[lane+'/args.json'])
    require((args['batch'], args['length'], args['epochs'], args['kl_penalty'], args['entropy'],
             args['belief_mode']) == (1024, 16, 2, .2, .003, 'none'), 'Changed objective')
    return {k: v for k, v in args.items() if k not in (
        'workload', 'output', 'exe', 'checkpoint', 'seed', 'checkpoint_sha256', 'workload_sha256')}


def capture(previous, current, output):
    require(os.environ['CUDA_VISIBLE_DEVICES'] == '-1' and not torch.cuda.is_available()
            and output.parent == Path('.neural').resolve(strict=True) and output.suffix == '.npz'
            and not output.exists(), 'Require CPU-only new private table')
    torch.set_num_threads(3)
    torch.set_num_interop_threads(1)
    actor_promotion.pinned(drift.EXE, drift.PIN)
    field = circuit_panels.study(relay=True)
    field.reference()
    root = (field.source/circuit_panels.SOURCE/'bench/neural').resolve()
    sys.path.insert(0, str(root))
    import model
    import learning
    sys.path.pop(0)
    require(all(Path(m.__file__).resolve() == root/(m.__name__+'.py') for m in (model, learning)),
            'Wrong frozen inference modules')
    for attempt, reader in ((previous, stride), (current, credit)):
        require(attempt.parent == reader.plan.TARGET.absolute() and attempt.resolve(strict=True) == attempt
                and reader.MID == 120 and reader.ROUNDS == 240, 'Wrong signed experiment')
    old_jobs, old_course, old_scripts = stride._inputs(previous)
    jobs, course, scripts = credit._inputs(current)
    require(all(old_scripts[k] == scripts[k] == digest((root/k).read_bytes())
                for k in ('model.py', 'learning.py', 'native.py')),
            'Different learner code')
    tables, records, shared = {}, [], None
    for old_job, job in zip(old_jobs, jobs, strict=True):
        before, _, old_pin, earlier = archive(stride, previous, old_job, old_course, old_scripts, (119, 239))
        files, manifest, pin, latest = archive(credit, current, job, course, scripts, (119,))
        name = job['name']
        for slot, lane in enumerate(LANES):
            parent = course.parents[name][lane]
            config = recipe(files, lane)
            blobs = (earlier[lane+'/0119.pt'], earlier[lane+'/0239.pt'], latest[lane+'/0119.pt'])
            hashes = list(map(digest, blobs))
            require(parent['archive'] == old_pin and parent['job'] == old_job['name']
                    and parent['lane'] == slot and parent['checkpoint'] == hashes[1]
                    and parent['rate'] == config['lr'] and config == recipe(before, lane),
                    'Broken lineage or modified objective')
            stem = lane+'/0120'
            marker = manifest['markers'][stem]
            schedule = json.loads(files[lane+'-workload.json'])['rounds'][120]
            data, choices, checked, counts = actor_promotion.inputs(
                name, stem, marker, files, schedule, gates=credit.worker.CROSSOVER)
            pairs = json.loads(data)['pairs']
            if shared is None:
                shared = pairs[:430]
            require(pairs[:430] == shared, 'Unmatched ordinary openings')
            ids = select(pairs)
            print(name, lane, counts, flush=True)
            traces = collect(data, choices, checked, counts, ids)
            nets = [load(raw, model, parent['rate']) for raw in blobs]
            labels, logits = evaluate(nets, model, learning, traces, checked, ids)
            prefix = name+'-'+lane
            tables[prefix+'-labels'] = labels
            tables[prefix+'-logits'] = logits
            records.append(dict(key=prefix, parent=old_pin, archive=pin, hashes=hashes, rate=parent['rate'],
                                marker=marker, schedule=digest(data), counts=counts, ids=ids))
            print(prefix, 'captured', len(labels), 'possible moves', len(logits), flush=True)
            del nets, traces
        del before, files, earlier, latest
    actor_promotion.pinned(drift.EXE, drift.PIN)
    require(len(records) == 4 and len({h for row in records for h in row['hashes']}) == 12,
            'Repeated weight or missing lineage')
    with output.open('xb') as dest:
        np.savez_compressed(dest, records=json.dumps(records, sort_keys=True), **tables)
    print('E1020', output.name, sha256(output.read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    capture(*(Path(p).absolute() for p in sys.argv[1:]))
