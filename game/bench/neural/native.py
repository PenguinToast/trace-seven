"""Manual-window PPO workbench. Uses a separate, reduced v2 observation schema.

The subprocess sees the schedule. The player receives only its own tensors,
and sampled indices only travel back after a complete batch has been evaluated.
"""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
from struct import Struct
import subprocess
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from inference import RolloutGraphs
from learning import Sequence, credit, epoch
from model import Policy, schema, save, load


SEATS = ('corp', 'runner')
HEADER, END, ROW = Struct('<4I'), Struct('<3I'), Struct('<2I')
PROFILE = 'manual-compact-2'
POLICY_MAGIC = 0x37545003
SCRIPT = Path(__file__).resolve().parents[1] / 'rust' / 'policy.ts'


def read(pipe, size):
    data = pipe.read(size)
    if len(data) != size:
        raise EOFError('Incomplete manual policy frame')
    return data


class Driver:
    def __init__(self, process, jobs, width, forced_passes=False):
        self.process, self.jobs, self.width = process, jobs, width
        self.forced_passes = forced_passes
        self.started, self.remaining = 0, [len(jobs)]
        self.active, self.pending = set(), []
        self.trace = [[] for _ in jobs]

    def receive(self, w):
        if w or self.pending or not self.remaining[0]:
            raise RuntimeError('Out-of-order policy frame')
        source = self.process.stdout
        magic, size, n, done = HEADER.unpack(read(source, HEADER.size))
        if (magic != POLICY_MAGIC + self.forced_passes or size > 2**29 or done > len(self.active)
                or n != min(self.width, self.remaining[0] - done)):
            raise ValueError('Invalid manual policy header')
        buf = read(source, size)
        offset, batch, results = 0, [], []
        for _ in range(done):
            deal, side, steps = END.unpack_from(buf, offset)
            offset += END.size
            passes = 0
            if self.forced_passes:
                passes = int.from_bytes(buf[offset:offset+4], 'little')
                offset += 4
            if deal not in self.active or side > 1 or len(self.trace[deal]) + passes != steps or steps > 6000:
                raise ValueError('Invalid terminal or incomplete episode')
            self.active.remove(deal)
            self.remaining[0] -= 1
            results.append(dict(i=deal, winner=SEATS[side], steps=steps))
            if self.forced_passes:
                results[-1]['forced_passes'] = passes
        seen = set()
        for _ in range(n):
            deal, count = ROW.unpack_from(buf, offset)
            offset += ROW.size
            if deal == self.started and self.started < len(self.jobs):
                self.started += 1
                self.active.add(deal)
            if deal not in self.active or deal in seen:
                raise ValueError('Duplicate or unknown manual seat')
            seen.add(deal)
            # Materialize only this player's bytes. Trajectories retain no
            # references to the enclosing frame or the opponent's observations.
            data = buf[offset:offset + count*2]
            offset += count*2
            row = np.frombuffer(data, dtype='<i2')
            if (len(row) != count or count < 52 or row[0] < 1 or row[1] < 1 or row[4] not in (0, 1)
                    or count != 52 + int(row[0])*33 + int(row[1])*36 or row[2] != -1 or row[3] != 0
                    or not np.all(row[-int(row[0]):] == -1)):
                raise ValueError('Invalid compact observation or privileged label')
            side = SEATS[row[4]]
            batch.append(dict(i=deal, side=side, pilot=self.jobs[deal][side], row=data))
            self.pending.append((deal, int(row[1])))
        if seen != self.active or offset != len(buf):
            raise ValueError('Incomplete manual frame')
        return dict(batch=batch, results=results)

    def send(self, w, answers):
        if w or not answers or len(answers) != len(self.pending):
            raise ValueError('Misaligned manual answers')
        for (_, n), answer in zip(self.pending, answers, strict=True):
            if not isinstance(answer, (int, np.integer)) or not 0 <= answer < n:
                raise ValueError('Illegal menu index')
        for (deal, _), answer in zip(self.pending, answers, strict=True):
            self.trace[deal].append(int(answer))
        self.process.stdin.write(np.asarray(answers, dtype='<u4').tobytes())
        self.process.stdin.flush()
        self.pending.clear()


class Manual:
    def __init__(self, workload, exe, reference=False):
        self.workload = workload
        self.spec = json.loads(workload.read_bytes())
        self.exe, self.reference = exe, reference
        self.trace = None

    @contextmanager
    def __call__(self, command, config, jobs, pool):
        if (pool or config['version'] != 2 or config.get('workers', 1) != 1 or config.get('supervise')
                or any(config.get(k) for k in ('selective', 'search', 'refinement', 'pastStyle'))
                or len(jobs) != self.spec['games'] or self.spec['seed'] != config['seed']
                or self.spec['parallel'] != config['parallel'] or config['maxSteps'] != 6000
                or any(j['index'] != i or j.get('practice') or
                       any(j[s] not in ('net', 'past') for s in SEATS) for i, j in enumerate(jobs))):
            raise ValueError('Incompatible manual schedule or simulator settings')
        cmd = ([*command[:-1], SCRIPT, self.workload] if self.reference else
               [self.exe, 'policy', self.workload])
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
            driver = Driver(proc, jobs, self.spec['parallel'], self.spec['forced_passes'])
            try:
                yield driver
                if driver.remaining[0] or driver.pending:
                    raise RuntimeError('Manual rollout not fully drained')
                proc.stdin.close()
                if proc.stdout.read(1) or proc.wait() != 0:
                    raise RuntimeError('Manual simulator failed to close cleanly')
                self.trace = driver.trace
            finally:
                if proc.poll() is None:
                    proc.kill()


def manual_schema(runtime, forced_passes):
    return dict(schema(2, runtime), profile=PROFILE + ('-pass' if forced_passes else ''))


def initialize(args, spec, device):
    if not args.checkpoint:
        return Policy(spec, width=args.width, depth=args.depth, mechanics=True).to(device), True
    version = torch.load(args.checkpoint, map_location='cpu', weights_only=True, mmap=True)['schema']
    if version != spec and not (args.transfer and dict(version, profile=spec['profile']) == spec
                                and 'profile' not in version):
        raise ValueError('Use --transfer for initialization from a full v2 policy')
    model, state = load(args.checkpoint, version, device)
    ancestry = state['metadata'].get('teacher_free')
    if type(ancestry) is not bool:
        raise ValueError('Unknown policy ancestry')
    if state['config'].get('route_features'):
        raise ValueError('Visible ICE features currently require the full observation profile')
    model.spec = spec
    return model, ancestry


def run(args):
    torch.set_num_threads(2)
    torch.manual_seed(args.seed)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    device = torch.device(args.device)
    if args.bf16 and device.type != 'cuda':
        raise ValueError('Use CUDA for bfloat16')
    rng = np.random.default_rng(args.seed)
    spec = manual_schema(args.runtime, args.forced_passes)
    model, teacher_free = initialize(args, spec, device)
    opt = torch.optim.AdamW(model.parameters(), lr=args.lr, fused=device.type == 'cuda')
    graphs = {'net': RolloutGraphs(model, args.bf16)} if args.cuda_graphs else None
    source = json.loads(args.workload.read_bytes())
    args.output.mkdir(parents=True, exist_ok=False)
    source_hash = hashlib.sha256(args.checkpoint.read_bytes()).hexdigest() if args.checkpoint else None
    record = dict(vars(args), checkpoint_sha256=source_hash, profile=spec['profile'])
    (args.output / 'args.json').write_text(json.dumps(record, default=str), encoding='utf8')
    for i in range(args.iterations):
        info = dict(source, forced_passes=args.forced_passes,
                    seed=source['seed'] if i == 0 else f"{source['seed']}/epoch-{i}")
        info.pop('result', None)
        file = args.output / f'{i:04d}.json'
        file.write_text(json.dumps(info), encoding='utf8')
        sim = Manual(file, args.exe, args.reference)
        settings = dict(runtime=args.runtime, parallel=info['parallel'], seed=info['seed'], maxSteps=6000,
                        profile=True, bf16=args.bf16)
        jobs = [dict(index=j, corp='net', runner='net') for j in range(info['games'])]
        start = perf_counter()
        results, trajectories = play(settings, jobs, {'net': model}, sample=True, record=True,
                                     simulator=sim, graphs=graphs)
        elapsed = perf_counter() - start
        (args.output / f'{i:04d}.choices.json').write_text(json.dumps(sim.trace), encoding='utf8')
        sequences = []
        digest = hashlib.sha256(json.dumps(results, sort_keys=True).encode())
        decisions = 0
        for t in trajectories:
            seq = Sequence([item[0] for item in t], int(t[-1][0][3]), [item[1:] for item in t])
            for row in seq.rows:
                digest.update(row)
                decisions += int(row[1] > 1)
            credit(seq, .8, .95)
            sequences.append(seq)
        if len(sequences) != 2 * len(jobs):
            raise RuntimeError('Missing one or more seat trajectories')
        print(json.dumps(dict(iteration=i, teacher_free=teacher_free, rollout_sha256=digest.hexdigest(),
                              forced_passes=sum(r.get('forced_passes', 0) for r in results),
                              games=len(results), corp_wins=sum(r['winner']=='corp' for r in results),
                              decisions=decisions, decisions_per_second=decisions/elapsed)), flush=True)
        for _ in range(args.epochs):
            print(json.dumps(dict(ppo=epoch(model, opt, sequences, args, rng, rl=True))), flush=True)
        if args.epochs:
            save(args.output / f'{i:04d}.pt', model, opt, (i+1)*args.epochs, teacher_free=teacher_free,
                 games=(i+1)*len(results), profile=spec['profile'], source=str(args.checkpoint))
        print(json.dumps(dict(total_s=perf_counter()-start, decisions_s=decisions/(perf_counter()-start))), flush=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('workload', type=Path)
    p.add_argument('output', type=Path)
    p.add_argument('--exe', type=Path, default=SCRIPT.parent / 'target' / 'release' / ('trace7-sim.exe' if os.name == 'nt' else 'trace7-sim'))
    p.add_argument('--runtime', default='node')
    p.add_argument('--reference', action='store_true')
    p.add_argument('--forced-passes', action='store_true',
                   help='Resolve forced Continue windows without an inference step')
    p.add_argument('--checkpoint', type=Path)
    p.add_argument('--transfer', action='store_true')
    p.add_argument('--seed', type=int, default=17)
    p.add_argument('--iterations', type=int, default=1)
    p.add_argument('--epochs', type=int, default=0)
    p.add_argument('--device', choices=['cpu', 'cuda'], default='cpu')
    p.add_argument('--cuda-graphs', action='store_true')
    p.add_argument('--bf16', action='store_true')
    p.add_argument('--batch', type=int, default=512)
    p.add_argument('--length', type=int, default=16)
    p.add_argument('--width', type=int, default=64)
    p.add_argument('--depth', type=int, default=2)
    p.add_argument('--lr', type=float, default=1e-4)
    p.set_defaults(entropy=.005, kl_penalty=0., profile=True, bucket=True, belief_mode='none')
    opt = p.parse_args()
    if (min(opt.batch, opt.length, opt.iterations) < 1 or opt.epochs < 0 or opt.lr <= 0 or
            (opt.cuda_graphs and opt.device != 'cuda') or (opt.transfer and not opt.checkpoint)):
        p.error('Check batch, sequence, optimizer, checkpoint and device settings')
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    run(opt)
