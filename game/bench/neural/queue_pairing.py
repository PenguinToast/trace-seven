"""E494. Matched Scratch training with only the opponent deck assignment varied.

The original lane and the reassigned lane use the same E470 execution path.
Check the common opening update before permitting the two policies to diverge.
"""
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import re
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pairing_probe
import queue_window_curve as driver
from queue_window_curve import curve, encode, queue, ROUNDS, window_worker
from checkpoint_window import require
from pairing_settings import RATINGS, WORKLOADS, SCRIPTS


SEEDS = {'pairing-a': (701, 701), 'pairing-b': (709, 709)}
TREATMENT = {'pairing-a': 1, 'pairing-b': 0}
EXE = '.neural/progress-e489'
SIM = '578c9aa9169b1a7d4f7a1afaa7640d3e05591870ce6e6366d5249b0634a31b7c'
_original = curve.driver.command


def job(argv):
    with patch.object(driver, 'SEEDS', SEEDS):
        return driver.job(argv)


def arguments(argv):
    with (patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS)):
        return driver.arguments(argv)


def command(root, slot, seed, exe, smoke):
    require(root.name in SEEDS and slot in (0, 1) and seed == SEEDS[root.name][slot],
            'Changed pairing assignment')
    cmd = _original(root, slot, seed, exe, smoke)
    return [*cmd, *([] if smoke else ['--ordered-actor']), '--queued-ppo']


def schedules(name, raw, smoke):
    """Pin the entire rotation before selecting the four CPU pilot updates."""
    slot = TREATMENT[name]
    require(sha256(raw).hexdigest() == WORKLOADS[f'{name}-{1-slot}'], 'Changed stock rotation')
    paired = pairing_probe.transform(raw, RATINGS)
    require(sha256(paired).hexdigest() == WORKLOADS[f'{name}-{slot}'] and paired != raw,
            'Changed pairing rotation')
    lanes = (raw, paired) if slot else (paired, raw)
    if not smoke:
        return lanes
    rows = [json.loads(data)['rounds'][:4] for data in lanes]
    require(len(rows[0]) == len(rows[1]) == 4 and rows[0][0] == rows[1][0], 'Different opening')
    # native_trial validates full coverage, then plays the first and last pairs.
    # Move the same changed slot to the front in both pilots. Leave lessons last.
    for left, right in zip(rows[0][1:], rows[1][1:], strict=True):
        a, b = left['pairs'], right['pairs']
        k = next((i for i, (x, y) in enumerate(zip(a, b, strict=True)) if x != y), None)
        require(k is not None and k < 430 and a[k][0] == b[k][0] and a[-2:] == b[-2:],
                'Missing pilot reassignment')
        for pairs in (a, b):
            pairs[0], pairs[k] = pairs[k], pairs[0]
    return tuple(pairing_probe.encode(dict(rounds=r)) + b'\n' for r in rows)


def _opening(lane, marker, smoke):
    """Bind tensor contents, since the two checkpoints record distinct workloads."""
    from integrated_evidence import _tensors
    raw = (lane/'0000.pt').read_bytes()
    require(sha256(raw).hexdigest() == marker['files']['.pt'], 'Changed opening checkpoint')
    return _tensors(raw, gpu=not smoke)


def _agree(lane, marker):
    if lane.name == 'lane1':
        other = queue.read(lane.parent/'lane0'/'0000.ready.json')
        require(all(marker[k] == other[k] for k in ('opening_tensors', 'shuffle', 'cpu', 'cuda'))
                and marker['log'][-3:-1] == other['log'][-3:-1]
                and all(marker['log'][-4][k] == other['log'][-4][k]
                        for k in ('rollout_sha256', 'behavior_sha256', 'teacher_free', 'decisions')),
                'Mismatched opening update')


def _check(lane, count, smoke):
    import ordered_actor
    import ordered_submit
    segments = set()
    segment = None
    for i in range(count):
        marker = queue.read(lane/f'{i:04d}.ready.json')
        require(('opening_tensors' in marker) == (i == 0), 'Missing or duplicate opening evidence')
        if i == 0:
            digest = marker['opening_tensors']
            # E449 authenticates omitted checkpoints and their original markers.
            require(type(digest) is str and re.fullmatch('[0-9a-f]{64}', digest)
                    and (not (lane/'0000.pt').exists() or digest == _opening(lane, marker, smoke)),
                    'Changed opening tensors')
            _agree(lane, marker)
        if segment != marker['segment'] or i == 0:
            segment = marker['segment']
            require(type(segment) in (float, int) and math.isfinite(segment) and segment >= 0
                    and segment not in segments, 'Unexpected graph segment')
            segments.add(segment)
            previous = [0, 0, 0]
        ordered_submit.verify(marker['log'], True)
        proof = ordered_actor.verify(marker['log'], not smoke)
        if proof is not None:
            require(proof['before'] == previous, 'Unexpected actor counters')
            previous = [a+b for a, b in zip(previous, proof['frames'], strict=True)]


def child(folder, slot):
    info = queue.read(folder/'run.json')
    script = Path(info['script'])
    cmd = info['commands'][slot]
    lane = Path(cmd[1])
    root = lane.parent
    opts = queue.read(root/'queue.json')['args']
    request = job([script.with_name('native_trial.py').as_posix(), *opts])
    smoke = info['smoke']
    with patch.object(curve.driver, 'ROUNDS', ROUNDS), patch.object(driver, '_command', command):
        make = driver._smoke_command if smoke else command
        expected = make(root, slot, SEEDS[root.name][slot], Path(opts[8]) if smoke else opts[8], smoke)
    require(script.name == 'native.py' and root == Path(request['args'][1])
            and sha256(encode(request)).hexdigest() == os.environ['TRACE7_WINDOW_JOB_SHA256']
            and all(queue.digest(script.with_name(k)) == v for k, v in SCRIPTS.items())
            and smoke == (opts[-1] == '--smoke') and cmd == expected, 'Changed pairing child or command')
    sys.path.insert(0, str(script.resolve(strict=True).parent))
    import integrated_evidence
    import ordered_actor
    import ordered_submit
    import ordered_learner
    for module in (integrated_evidence, ordered_actor, ordered_submit, ordered_learner):
        require(Path(module.__file__).resolve() == script.with_name(module.__name__+'.py').resolve(),
                'Unexpected pairing import')
    _check(lane, info['starts'][slot], smoke)
    receipt = queue.receipt

    def commit(path, row):
        if path == lane/'0000.ready.json':
            row = dict(row, opening_tensors=_opening(lane, row, smoke))
            _agree(lane, row)
        receipt(path, row)

    with patch.object(queue, 'receipt', commit):
        return window_worker.child(folder, slot)


def main(argv):
    args = arguments(argv)
    setup, summarize = curve.prepare, curve.driver.summarize

    def paired(trial, args, options, base):
        name = args.directory.name
        label = name+'-0'
        generate = curve.driver.subprocess.check_output
        config = curve.driver.SimpleNamespace
        requests, inputs = [], None

        def deals(cmd):
            nonlocal inputs
            key, count = cmd.index('--seed')+1, cmd.index('--rounds')+1
            slot = len(requests)
            require(slot < 2 and cmd[key] == f'{name}-{slot}' and cmd[count] == str(args.iterations),
                    'Unexpected pairing request')
            request = list(cmd)
            request[key], request[count] = label, str(ROUNDS)
            if not requests:
                inputs = schedules(name, generate(request), args.smoke)
            require(not requests or request == requests[0], 'Different paired requests')
            requests.append(request)
            return inputs[slot]

        def settings(**kw):
            return config(**dict(kw, seed=label, deals=args.deals))

        with patch.multiple(curve.driver, subprocess=SimpleNamespace(check_output=deals),
                            SimpleNamespace=settings):
            result = setup(trial, args, options, base)
        workloads = result[2]['workloads']
        require(len(requests) == len(workloads) == len(set(workloads.values())) == 2,
                'Missing distinct schedules')
        return result

    def checked(trial, root, specs, base, run):
        _check(root/f"lane{run['slot']}", len(specs), args.smoke)
        if run['slot'] == 1:
            trial.check_prefix(root/'lane0', root/'lane1', 1, identical_updates=False)
        return summarize(trial, root, specs, base, run)

    with (patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS,
                         arguments=lambda _: args, _command=command),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS), patch.object(curve, 'prepare', paired),
          patch.object(window_worker, '__file__', __file__),
          patch.multiple(curve.driver, command=command, summarize=checked)):
        driver.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
