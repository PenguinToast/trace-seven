"""Batch independent headless matches, keeping recurrent memory private to each seat."""
import base64
import json
import subprocess
from contextlib import ExitStack

import numpy as np
import torch

from collect import SIM
from model import Policy, batch_rows


def _decide(batch, networks, memory, pending, sample, record):
    # The simulator interleaves opponents. Return answers in its original order.
    answers = [None] * len(batch)
    for pilot in ('net', 'past'):
        indices = [i for i, request in enumerate(batch) if request['pilot'] == pilot]
        if not indices:
            continue
        net = networks[pilot]
        seats = [(batch[i]['i'], batch[i]['side']) for i in indices]
        rows = [np.frombuffer(bytearray(base64.b64decode(batch[i]['row'])), dtype='<i2') for i in indices]
        zero = torch.zeros(net.width, device=net.device)
        hidden = torch.stack([memory.get(seat, zero) for seat in seats])
        logits, values, _, next_hidden = net(*batch_rows(rows, net.device), hidden=hidden)
        memory.update(zip(seats, next_hidden.unbind()))
        if sample:
            moves = torch.multinomial(logits.softmax(dim=-1), 1).squeeze(1)
        else:
            moves = logits.argmax(dim=-1)
        if record and pilot == 'net':
            logp = logits.log_softmax(dim=-1).gather(1, moves[:, None])
            # Transfer the entire batch once, including the state *before* each move.
            saved = torch.cat((moves[:, None], logp, values[:, None], hidden), dim=1).cpu().numpy()
            for i, seat, row, step in zip(indices, seats, rows, saved):
                answers[i] = row[2] = int(step[0])
                pending.setdefault(seat, []).append((row, float(step[1]), float(step[2]), step[3:]))
        else:
            for i, move in zip(indices, moves.tolist()):
                answers[i] = move
    if None in answers:
        raise RuntimeError('Unknown neural pilot')
    return answers


@torch.inference_mode()
def play(config: dict, jobs: list[dict], networks: dict[str, Policy], sample: bool,
         record: bool = False) -> tuple[list[dict], list[list[tuple]]]:
    if config.get('file') or config.get('parallel', 0) < 1 or config.get('maxSteps', 0) < 1:
        raise ValueError('Expected arena options with positive parallel and maxSteps')
    results = {}
    memory, pending, complete = {}, {}, {}
    with ExitStack() as stack:
        for net in networks.values():
            stack.callback(net.train, net.training)
            net.eval()
        proc = stack.enter_context(subprocess.Popen(SIM, stdin=subprocess.PIPE, stdout=subprocess.PIPE))

        def send(message):
            proc.stdin.write(json.dumps(message).encode() + b'\n')
            proc.stdin.flush()

        try:
            send(dict(config, jobs=jobs))
            while len(results) < len(jobs):
                line = proc.stdout.readline()
                if not line:
                    raise RuntimeError(f'Simulator stopped after {len(results)} of {len(jobs)} games')
                reply = json.loads(line)
                for result in reply['results']:
                    i = result['i']
                    if i in results or not 0 <= i < len(jobs):
                        raise RuntimeError(f'Unexpected game result {i}')
                    results[i] = result
                    for side in ('corp', 'runner'):
                        seat = (i, side)
                        memory.pop(seat, None)
                        trajectory = pending.pop(seat, None)
                        if trajectory and result.get('winner'):
                            trajectory[-1][0][3] = 1 if result['winner'] == side else -1
                            complete[seat] = trajectory
                if reply['batch']:
                    send(_decide(reply['batch'], networks, memory, pending, sample, record))
            proc.stdin.close()
            if proc.wait(timeout=10):
                raise subprocess.CalledProcessError(proc.returncode, SIM)
        except BaseException:
            if proc.poll() is None:
                proc.kill()
            raise
    return [results[i] for i in range(len(jobs))], [complete[key] for key in sorted(complete)]
