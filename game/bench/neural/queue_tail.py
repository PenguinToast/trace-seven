"""E455. Compare ordinary self-play and bounded exploration within each E449 pair.

The two copies of a workload have distinct paths and receipt keys. They
have the same bytes, initial transfer, chance streams and learner seed.
Only the native training child enables the tail, never a scoring panel.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_window_curve as driver
from queue_window_curve import curve, encode, queue, ROUNDS, window_worker
from checkpoint_window import require


SEEDS = {'tail-a': (647, 647), 'tail-b': (653, 653)}
TREATMENT = {'tail-a': 1, 'tail-b': 0}
EXE = '.neural/progress-e459'
SIM = '2296c4bc7dec6e2eccee0839484f624833cb5275fff93721d9ada8f3d1d050a9'
SCRIPTS = driver.SCRIPTS | {
    'tail_policy.py': 'e5ce98372d89d04629b9f0adb3e44a2ff2d79414cc73204c5fbd673e17757241',
    'arena.py': 'b512dad487cacae8e73c9c282190d666baf1d1d28c0dfd908ff790f6375ab506',
    'learning.py': '027692c36ce27c0b947a4c4ed261011227cb6c9a2f64f175a5703e0d60543381',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('tail-a', 'b981ff13112314f4fac6fdbb7cc55cccf5525b804a58153c860dad48f36bdba0'),
    ('tail-b', '2303d295e9825703a01e35081445935b571d339af9ff4564edd67652448ee05f'),
) for i in (0, 1)}


def job(argv):
    with patch.object(driver, 'SEEDS', SEEDS):
        return driver.job(argv)


def arguments(argv):
    with (patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS)):
        return driver.arguments(argv)


def verify_timer(timer, enabled):
    calls = timer.get('tail_calls')
    require(type(enabled) is bool and timer.get('tail_policy') is enabled
            and type(calls) is list and len(calls) == 3
            and all(type(n) is int and n >= 0 for n in calls), 'Changed tail assignment')
    require((calls[0] > 0 and min(calls[1:]) > 0 and
             calls[1:] == [p['forward'] for p in timer['ordered_ppo']['passes']])
            if enabled else calls == [0, 0, 0], 'Incomplete tail coverage')


class _Calls:
    """Count dispatches on the host. No CUDA status read or extra log rows."""
    def __init__(self, enabled, log_probs):
        self.enabled, self.log_probs = enabled, log_probs
        self.count, self.finished = 0, []

    def score(self, scores):
        require(self.enabled and scores.requires_grad == bool(self.finished), 'Wrong tail phase')
        self.count += 1
        return self.log_probs(scores)

    def annotate(self, line):
        row = json.loads(line)
        if 'iteration' in row or 'ppo' in row:
            self.finished.append(self.count)
            self.count = 0
        if 'total_s' not in row:
            return line
        require(not self.count and not {'tail_policy', 'tail_calls'} & row.keys(), 'Unexpected tail timer')
        row.update(tail_policy=self.enabled, tail_calls=self.finished)
        verify_timer(row, self.enabled)
        self.finished = []
        return json.dumps(row, allow_nan=False)


def child(folder, slot):
    info = queue.read(folder/'run.json')
    script = Path(info['script'])
    lane = Path(info['commands'][slot][1])
    root = lane.parent
    request = job([script.with_name('native_trial.py').as_posix(), *queue.read(root/'queue.json')['args']])
    require(lane == Path(request['args'][1])/f'lane{slot}' and script.name == 'native.py'
            and sha256(encode(request)).hexdigest() == os.environ['TRACE7_WINDOW_JOB_SHA256']
            and all(queue.digest(script.with_name(k)) == v for k, v in SCRIPTS.items()),
            'Changed tail job or child code')
    enabled = TREATMENT[root.name] == slot
    for i in range(info['starts'][slot]):
        verify_timer(queue.read(lane/f'{i:04d}.ready.json')['log'][-1], enabled)
    sys.path.insert(0, str(script.resolve(strict=True).parent))
    import tail_policy
    require(Path(tail_policy.__file__).resolve() == script.with_name('tail_policy.py').resolve(),
            'Unexpected tail import')
    calls = _Calls(enabled, tail_policy.log_probs)
    run_path = queue.runpy.run_path

    def launch(path, *, run_name, init_globals):
        # Annotate before queue_native emits and commits the very same
        # record. Replayed prefix timers already have their original counts.
        emit = init_globals['print']

        def record(line, **kw):
            emit(calls.annotate(line), **kw)

        return run_path(path, run_name=run_name, init_globals=dict(init_globals, print=record))

    with (tail_policy.training(enabled=enabled), patch.object(tail_policy, 'log_probs', calls.score),
          patch.object(queue, 'runpy', SimpleNamespace(run_path=launch))):
        return window_worker.child(folder, slot)


def main(argv):
    args = arguments(argv)
    setup = curve.prepare

    def paired(trial, args, options, base):
        # Generate once, then run the complete E367 registration checks on
        # each copy under its actual common TS deal namespace.
        label = args.directory.name+'-0'
        generate = curve.driver.subprocess.check_output
        config = curve.driver.SimpleNamespace
        requests, raw = [], None

        def deals(cmd):
            nonlocal raw
            key = cmd.index('--seed')+1
            require(cmd[key] == f'{args.directory.name}-{len(requests)}', 'Unexpected lane seed')
            request = [*cmd[:key], label, *cmd[key+1:]]
            if not requests:
                raw = generate(request)
            require(not requests or request == requests[0], 'Different paired requests')
            requests.append(request)
            return raw

        def settings(**kw):
            return config(**dict(kw, seed=label, deals=args.deals))

        with patch.multiple(curve.driver, subprocess=SimpleNamespace(check_output=deals),
                            SimpleNamespace=settings):
            result = setup(trial, args, options, base)
        workloads = result[2]['workloads']
        require(len(requests) == 2 and len(workloads) == 2 and len(set(workloads.values())) == 1,
                'Different paired schedules')
        return result

    with (patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS, arguments=lambda _: args),
          patch.object(driver.prior, 'SCRIPTS', SCRIPTS), patch.object(curve, 'prepare', paired),
          patch.object(window_worker, '__file__', __file__)):
        driver.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
