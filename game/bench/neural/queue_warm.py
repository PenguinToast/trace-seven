"""E475. Matched rate forks from two authenticated E428 AdamW endpoints.

Keep the E455 paired-deal wrapper, E449 sparse commits and E428 panels.
The initial compact model is a byte copy of the corresponding parent. The
effective rate is a step hook; both arms always save the original group LR.
"""
from functools import partial
from hashlib import sha256
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_tail as pair
from queue_tail import EXE, ROUNDS, SIM, curve, driver, encode, queue, require, window_worker


SEEDS = {'warm-a': (673, 673), 'warm-b': (677, 677)}
TREATMENT = {'warm-a': 1, 'warm-b': 0}
PARENTS = {
    'warm-a': '533bc5eaeca449635b1c77c62099def4cdeaeb30a2789c36ab28ec5cbbb9c8f3',
    'warm-b': '0cb293c5e5a99ccf68f69ddd1619b5d36ac365aec5bd9ab08ca1224171fc6571',
}
PAST = '.neural/long-d/horizon-past.pt'
PAST_SHA = '0b732a7a920840653e977a30841ddc324bcd57efba395a6b07f01dea85b8a32b'
SCRIPTS = driver.SCRIPTS | {
    'native.py': '1ea4832c7ca2a1de740f90a2f4eff5f473b72ed61eb7be7b5ef28325e3f34015',
    'warm_rate.py': '660b8259c7091cfa923591a446a5e6171a9e9207eca1fe60054bdaf9fc34ce58',
    'native_resume.py': '2f869405424d83a22ab580cbb77a3f0ba82adffd79dc09e854ceab1d4123f71b',
    'native_schedule.py': 'aeae7c8b817feaa5189a836a4f94493741507a3182c6268ea40ece2bc917c24e',
    'horizon_inputs.py': '738ee115f7e88b2ba8ce933ac15aade518b28f2ef8300157c019f7e7f839da3d',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('warm-a', '8a042d3a87d64e7cec83ed53b565f0bb904ceb6402c40ef8751272f02f4b7c41'),
    ('warm-b', 'ce4558f9e67968fa61275b307af736f8a4ee9579266b795fff17e574cb3bb0a0'),
) for i in (0, 1)}


def job(argv):
    with patch.object(driver, 'SEEDS', SEEDS):
        request = driver.job(argv)
    require(argv[5] == f".neural/study/{request['name']}/parent.pt" and argv[7] == PAST,
            'Expected the named warm parent and held-out Past')
    return request


def _adapter(script):
    require(all(queue.digest(script.with_name(k)) == v for k, v in SCRIPTS.items()),
            'Changed warm learner')
    sys.path.insert(0, str(script.resolve(strict=True).parent))
    import warm_rate
    require(Path(warm_rate.__file__).resolve() == script.with_name('warm_rate.py').resolve(),
            'Unexpected warm adapter')
    return warm_rate


def _prefix(adapter, lane, count, smoke):
    """Bind all old timers, including omitted files, to one arm and optimizer age."""
    from ordered_learner import verify
    name = lane.parent.name
    slot = ('lane0', 'lane1').index(lane.name)
    workload = queue.digest(lane.parent/(lane.name+'-workload.json'))
    record = adapter.assignment(SEEDS[name][slot], lane.name, workload)
    require((smoke or workload == WORKLOADS[f'{name}-{slot}'])
            and record['parent']['checkpoint'] == PARENTS[name] == queue.digest(lane.parent/'scratch.pt')
            and record['rate'] == (adapter.LOWER if TREATMENT[name] == slot else adapter.BASE),
            'Changed warm assignment')
    steps = record['parent']['adam_steps']
    for i in range(count):
        log = queue.read(lane/f'{i:04d}.ready.json')['log']
        coverage = verify(log)
        require(log[-1].get('warm_rate') == record and log[-1]['effective_lr'] == record['rate'],
                'Wrong warm timer in prefix')
        steps += sum(p['backward'] for p in coverage['passes'])
    return steps


def _age(state, steps):
    slots = state['optimizer']['state']
    require(slots and all(s['step'].item() == steps for s in slots.values()),
            'Changed AdamW age across warm updates')


def child(folder, slot):
    info = queue.read(folder/'run.json')
    script = Path(info['script'])
    cmd = info['commands'][slot]
    lane = Path(cmd[1])
    root = lane.parent
    opts = queue.read(root/'queue.json')['args']
    request = job([script.with_name('native_trial.py').as_posix(), *opts])
    smoke = info['smoke']
    with patch.object(curve.driver, 'ROUNDS', ROUNDS):
        command = driver._smoke_command if smoke else curve.driver.command
        expected = command(root, slot, SEEDS[root.name][slot], Path(opts[8]) if smoke else opts[8], smoke)
    require(script.name == 'native.py' and root == Path(request['args'][1])
            and sha256(encode(request)).hexdigest() == os.environ['TRACE7_WINDOW_JOB_SHA256']
            and smoke == (opts[-1] == '--smoke') and cmd == expected,
            'Changed warm child or command')
    adapter = _adapter(script)
    steps = _prefix(adapter, lane, info['starts'][slot], smoke)
    restore = adapter.restore

    def checked(model, opt, state, args, record):
        _age(state, steps)
        restore(model, opt, state, args, record)

    with patch.object(adapter, 'restore', checked):
        return window_worker.child(folder, slot)


def main(argv):
    name = job(argv)['name']
    script = Path(argv[0])
    require(queue.digest(Path(argv[5])) == PARENTS[name] and queue.digest(Path(PAST)) == PAST_SHA,
            'Changed initial policy or Past')
    adapter = _adapter(script)
    import horizon_inputs
    require(Path(horizon_inputs.__file__).resolve() == script.with_name('horizon_inputs.py').resolve(),
            'Unexpected transfer module')
    summarize = curve.driver.summarize

    def checked(trial, root, specs, base, run):
        lane = root/f"lane{run['slot']}"
        steps = _prefix(adapter, lane, len(specs), len(specs) == 4)
        diagnostics = trial.rate_diagnostics

        def endpoint(folder, saved, state, rate, count):
            _age(state, steps)
            return diagnostics(folder, saved, state, rate, count)

        with patch.multiple(trial, check_conversion=adapter.check_conversion, rate_diagnostics=endpoint):
            result = summarize(trial, root, specs, base, run)
        if run['slot'] == 1:
            trial.check_prefix(root/'lane0', root/'lane1', 1, identical_updates=False)
        return result

    with (patch.object(horizon_inputs, 'transfer', partial(adapter.stage, SEEDS[name][0])),
          patch.object(curve.driver, 'summarize', checked),
          patch.multiple(pair, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, WORKLOADS=WORKLOADS)):
        pair.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
