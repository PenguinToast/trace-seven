"""E484. Fit the same signed critic targets with either squared or soft log loss.

Both learners execute the same pinned code. Bind the arm to the literal
native command and require evidence from both backward passes on resume.
"""
from hashlib import sha256
import os
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_tail as pair
from queue_tail import ROUNDS, curve, driver, encode, queue, require, window_worker


SEEDS = {'soft-a': (683, 683), 'soft-b': (691, 691)}
TREATMENT = {'soft-a': 1, 'soft-b': 0}
EXE = '.neural/progress-e481'
SIM = '5eaf0f28260b7375d3faf438868827dbd224ba43c0352fee88ebb8ef2a2e4206'
SCRIPTS = driver.SCRIPTS | {
    'native.py': '744f6e2e563e56780b53e020286d3b7199a5535d735f4b38cfc2ffe42076f1ca',
    'model.py': '6b4a118780d1be6f12d6a04c1be40ed983dd6122f361c54c46f0aedfab308f96',
    'learning.py': 'c3f836eeb5a505b395eabca21d9c0af3deb399f0d25a9f2fd2abfa74df3eff5e',
}
WORKLOADS = {f'{name}-{i}': sha for name, sha in (
    ('soft-a', 'e9332ab0e223d532a72c90e0bf8eb109de82d8a532acfc5a4606bb22053afcf6'),
    ('soft-b', '7cbb3aaddd04f687434ee131dbbf8440b632d243b72872937fc5c7b6e797f0b7'),
) for i in (0, 1)}
_original = curve.driver.command


def job(argv):
    with patch.object(driver, 'SEEDS', SEEDS):
        return driver.job(argv)


def command(root, slot, seed, exe, smoke):
    require(root.name in SEEDS and slot in (0, 1) and seed == SEEDS[root.name][slot], 'Changed soft assignment')
    args = _original(root, slot, seed, exe, smoke)
    return args + (['--critic-loss', 'soft'] if slot == TREATMENT[root.name] else [])


def assignment(settings, soft):
    require(settings.get('critic_loss') == ('soft' if soft else None)
            and ('critic_loss' in settings) == soft, 'Changed critic loss')


def verify_passes(log, soft):
    from ordered_learner import verify
    passes = verify(log)['passes']
    for counts, row in zip(passes, log[-3:-1], strict=True):
        expected = counts['backward'] if soft else 0
        for key in ('soft_forward', 'soft_backward'):
            value = row['ppo'].get(key)
            require(type(value) is int and value == expected, 'Missing critic pass evidence')
    return sum(p['backward'] for p in passes)


def measured(learning, soft):
    """Count only learning.py's unreduced log loss. No tensor readback."""
    epoch = learning.epoch
    functional = learning.F

    class Observe:
        forward = backward = 0

        def __getattr__(self, name):
            return getattr(functional, name)

        def binary_cross_entropy_with_logits(self, logits, labels, *, reduction):
            require(soft and reduction == 'none' and logits.ndim == 1 and logits.shape == labels.shape
                    and logits.requires_grad, 'Unexpected log loss')
            loss = functional.binary_cross_entropy_with_logits(logits, labels, reduction=reduction)
            self.forward += 1
            loss.register_hook(self.received)
            return loss

        def received(self, grad):
            self.backward += 1

    def run(net, opt, seq, args, rng, **kw):
        assignment(vars(args), soft)
        count = Observe()
        with patch.object(learning, 'F', count):
            metrics = epoch(net, opt, seq, args, rng, **kw)
        require(count.forward == count.backward and (count.forward > 0) == soft, 'Missing critic gradients')
        return dict(metrics, soft_forward=count.forward, soft_backward=count.backward)

    return run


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
            and smoke == (opts[-1] == '--smoke') and cmd == expected, 'Changed soft child or command')
    sys.path.insert(0, str(script.resolve(strict=True).parent))
    import learning
    import model
    import ordered_learner
    for module in (learning, model, ordered_learner):
        require(Path(module.__file__).resolve() == script.with_name(module.__name__+'.py').resolve(),
                'Wrong training module')
    soft = slot == TREATMENT[root.name]
    start = info['starts'][slot]
    for i in range(start):
        verify_passes(queue.read(lane/f'{i:04d}.ready.json')['log'], soft)
    load = model.load

    def checked(path, spec, device):
        net, state = load(path, spec, device)
        if Path(path).parent == lane:
            require(start > 0 and Path(path).name == f'{start-1:04d}.pt', 'Wrong restored checkpoint')
            assignment(state['metadata'], soft)
        elif Path(path) == root/'scratch.pt':
            assignment(state['metadata'], False)
        return net, state

    with patch.object(model, 'load', checked), patch.object(learning, 'epoch', measured(learning, soft)):
        return window_worker.child(folder, slot)


def main(argv):
    job(argv)
    summarize = curve.driver.summarize

    def checked(trial, root, specs, base, run):
        soft = run['slot'] == TREATMENT[root.name]
        lane = root/f"lane{run['slot']}"
        for i in range(len(specs)):
            verify_passes(queue.read(lane/f'{i:04d}.ready.json')['log'], soft)
        conversion = trial.check_conversion

        def endpoint(folder, saved, meta, n, schedule):
            assignment(saved, soft)
            assignment(meta, soft)
            conversion(folder, saved, meta, n, schedule)

        with patch.object(trial, 'check_conversion', endpoint):
            return summarize(trial, root, specs, base, run)

    with (patch.multiple(curve.driver, command=command, summarize=checked),
          patch.object(driver, '_command', command),
          patch.multiple(pair, __file__=__file__, SEEDS=SEEDS, SCRIPTS=SCRIPTS, WORKLOADS=WORKLOADS,
                         EXE=EXE, SIM=SIM)):
        pair.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
