"""Batch independent headless matches, keeping recurrent memory private to each seat."""
import base64
import json
import random
import subprocess
from contextlib import ExitStack
from time import perf_counter

import numpy as np
import torch

from collect import SIM
from model import Policy, batch_rows


def _sample(logp, seats, generators):
    # Draw in seat order, independent of the number and sizes of other menus.
    # A separate stream per seat also keeps policy randomness out of the deal.
    draws = np.fromiter((generators[key].getrandbits(24) for key in seats), dtype=np.float32)
    draws *= 2. ** -24
    cdf = np.exp(logp).cumsum(axis=1)
    total = cdf[:, -1]
    if not np.isfinite(total).all():
        raise ValueError('Invalid policy distribution')
    # The sum can differ from 1 by rounding. Never select trailing padding.
    threshold = np.minimum(total * draws, np.nextafter(total, np.float32(0)))
    return (cdf <= threshold[:, None]).sum(axis=1).tolist()


def _resolve(search, values):
    # One common root decision, averaged over the same worlds. Values are
    # win minus loss, so .08 corresponds to four percentage points.
    matrix = np.asarray([[next(values) if isinstance(v, str) else v for v in world]
                         for world in search['outcomes']])
    if matrix.shape[1] != 2 or not np.isfinite(matrix).all():
        raise ValueError('Expected paired rollout results')
    gain = matrix[:, 1] - matrix[:, 0]
    change = gain.mean() > .08 and (gain > 0).mean() >= .6
    return search['moves'][int(change)]


def _search(batch, net, answers):
    requests = [(i, item['search']) for i, item in enumerate(batch) if 'search' in item]
    rows = [np.frombuffer(base64.b64decode(leaf), dtype='<i2')
            for _, req in requests for pair in req['outcomes'] for leaf in pair if isinstance(leaf, str)]
    # Start a fresh value block at the synthetic next turn. Branches never
    # advance the live seat's recurrent state or its sampling stream.
    estimates = []
    for i in range(0, len(rows), 256):
        chunk = rows[i:i + 256]
        hidden = torch.zeros(len(chunk), net.width, device=net.device)
        _, value, _, _ = net(*batch_rows(chunk, net.device, net.spec), hidden=hidden)
        estimates.extend(value.tolist())
    values = iter(estimates)
    for i, request in requests:
        answers[i] = _resolve(request, values)


def _decide(batch, networks, memory, pending, generators, record, stats):
    # The simulator interleaves opponents. Return answers in its original order.
    answers = [None] * len(batch)
    if any('search' in item for item in batch):
        _search(batch, networks['net'], answers)
    for pilot in ('net', 'past'):
        indices = [i for i, request in enumerate(batch) if request['pilot'] == pilot and 'row' in request]
        if not indices:
            continue
        start = perf_counter()
        net = networks[pilot]
        keep = record and pilot == 'net'
        seats = [(batch[i]['i'], batch[i]['side']) for i in indices]
        rows = [np.frombuffer(base64.b64decode(batch[i]['row']), dtype='<i2') for i in indices]
        inputs = batch_rows(rows, net.device, net.spec)
        zero = torch.zeros(net.width, device=net.device)
        hidden = torch.stack([memory.get(seat, zero) for seat in seats])
        ready = perf_counter()
        logits, values, _, next_hidden = net(*inputs, hidden=hidden)
        memory.update(zip(seats, next_hidden.unbind()))
        scores = logits.float()
        if generators is not None or keep:
            scores = scores.log_softmax(dim=-1)
        # One synchronization per network, including the pre-action memory
        # and likelihoods used by PPO. No per-seat GPU random launches.
        if keep:
            scores = torch.cat((scores, values[:, None], hidden), dim=1)
        output = scores.cpu().numpy()
        inferred = perf_counter()
        width = logits.size(1)
        menu = output[:, :width]
        moves = (_sample(menu, seats, generators) if generators is not None
                 else menu.argmax(axis=1).tolist())
        for i, move in zip(indices, moves):
            answers[i] = move
        if keep:
            for seat, row, move, step in zip(seats, rows, moves, output):
                row = row.copy()
                row[2] = move
                pending.setdefault(seat, []).append((row, float(step[move]), float(step[width]), step[width+1:]))
        stats['batches'] += 1
        stats['neural_steps'] += len(indices)
        stats['max_batch'] = max(stats['max_batch'], len(indices))
        stats['pack_s'] += ready - start
        stats['inference_s'] += inferred - ready
        stats['sample_record_s'] += perf_counter() - inferred
    if None in answers:
        raise RuntimeError('Unknown neural pilot')
    return answers


def _send(proc, message):
    proc.stdin.write(json.dumps(message).encode() + b'\n')
    proc.stdin.flush()


def _label(trajectory, targets):
    raw = np.frombuffer(base64.b64decode(targets), dtype='<i2')
    cursor = 0
    for row, *_ in trajectory:
        count = int(row[0])
        row[-count:] = raw[cursor:cursor+count]
        cursor += count
    if cursor != len(raw):
        raise ValueError('Unmatched end-of-game labels')


@torch.inference_mode()
def play(config: dict, jobs: list[dict], networks: dict[str, Policy], sample: bool,
         record: bool = False) -> tuple[list[dict], list[list[tuple]]]:
    start = perf_counter()
    if record and config.get('search'):
        raise ValueError('Hybrid evaluations are off-policy and cannot produce PPO trajectories')
    config = dict(config, supervise=record and config.get('supervise', False))
    if (config.get('file') or config.get('parallel', 0) < 1 or config.get('maxSteps', 0) < 1
            or config.get('workers', 1) < 1):
        raise ValueError('Expected positive parallel, workers and maxSteps')
    versions = {net.spec['version'] for net in networks.values()}
    if len(versions) > 1:
        raise ValueError('All arena pilots must use the same observation version')
    if versions:
        config = dict(config, version=versions.pop())
    parallel = min(config['parallel'], len(jobs))
    workers = min(config.get('workers', 1), parallel)
    stats = dict(workers=workers, parallel=parallel, batches=0, neural_steps=0, max_batch=0,
                 read_s=0., pack_s=0., inference_s=0., sample_record_s=0.)
    generators = {} if sample else None
    policy_seed = torch.initial_seed()
    results = {}
    memory, pending, complete = {}, {}, {}
    procs = []
    with ExitStack() as stack:
        for net in networks.values():
            stack.callback(net.train, net.training)
            net.eval()
        try:
            # Contiguous partitions avoid assigning all baseline jobs to
            # one worker when evaluation alternates baseline and neural seats.
            remaining = []
            for w in range(workers):
                first = len(jobs) * w // workers
                last = len(jobs) * (w + 1) // workers
                slots = parallel * (w + 1) // workers - parallel * w // workers
                proc = stack.enter_context(subprocess.Popen(
                    SIM, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=1 << 20))
                procs.append((proc, first, last))
                remaining.append(last - first)
                _send(proc, dict(config, jobs=jobs[first:last], parallel=slots))
            while len(results) < len(jobs):
                batch, routes = [], []
                for w, (proc, first, last) in enumerate(procs):
                    if not remaining[w]:
                        continue
                    before = perf_counter()
                    line = proc.stdout.readline()
                    if not line:
                        raise RuntimeError(f'Simulator {w} stopped with {remaining[w]} games remaining')
                    reply = json.loads(line)
                    stats['read_s'] += perf_counter() - before
                    # Remap local indices before any memory or trajectory lookup.
                    for item in reply['results'] + reply['batch']:
                        item['i'] += first
                        if not first <= item['i'] < last or item['i'] in results:
                            raise RuntimeError(f'Unexpected job from simulator {w}')
                    for result in reply['results']:
                        i = result['i']
                        results[i] = result
                        remaining[w] -= 1
                        targets = result.pop('targets', None)
                        for side in ('corp', 'runner'):
                            seat = (i, side)
                            memory.pop(seat, None)
                            if generators is not None:
                                generators.pop(seat, None)
                            trajectory = pending.pop(seat, None)
                            if trajectory and result.get('winner'):
                                if config['supervise']:
                                    _label(trajectory, targets[side])
                                trajectory[-1][0][3] = 1 if result['winner'] == side else -1
                                complete[seat] = trajectory
                    if not remaining[w]:
                        proc.stdin.close()
                    if reply['batch']:
                        routes.append((proc, len(batch), len(reply['batch'])))
                        batch.extend(reply['batch'])
                if generators is not None:
                    for item in batch:
                        seat = i, side = item['i'], item['side']
                        if seat not in generators:
                            key = [policy_seed, config['seed'], jobs[i]['index'], side]
                            generators[seat] = random.Random(json.dumps(key))
                if batch:
                    answers = _decide(batch, networks, memory, pending, generators, record, stats)
                    for proc, offset, size in routes:
                        _send(proc, answers[offset:offset+size])
            for proc, _, _ in procs:
                if proc.wait(timeout=10):
                    raise subprocess.CalledProcessError(proc.returncode, SIM)
        except BaseException:
            for proc, _, _ in procs:
                if proc.poll() is None:
                    proc.kill()
            raise
    if config.get('profile'):
        elapsed = perf_counter() - start
        steps = sum(g['steps'] for g in results.values())
        stats.update(seconds=elapsed, games=len(results), steps=steps, games_per_second=len(results) / elapsed,
                     steps_per_second=steps / elapsed, neural_per_second=stats['neural_steps'] / elapsed,
                     mean_batch=stats['neural_steps'] / max(1, stats['batches']))
        print(json.dumps({'arena': {k: round(v, 4) for k, v in stats.items()}}), flush=True)
    return [results[i] for i in range(len(jobs))], [complete[key] for key in sorted(complete)]
