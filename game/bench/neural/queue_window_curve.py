"""E449. E428's two ordered learners, with authenticated sparse checkpoint recovery."""
from contextlib import nullcontext
from functools import cache
from hashlib import sha256
import os
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import checkpoint_window as window
import duplex_worker
import queue_ordered_curve as prior
from queue_ordered_curve import curve, queue, ROUNDS, SCRIPTS
from window_archive import encode
import window_worker

SEEDS = {'window-a': (619, 631), 'window-b': (641, 643)}
EXE = '.neural/progress-e448'
SIM = 'a033342043ededf391fa624aece931b67d9d4e43d235cc48bdc9d89370a633c9'
WORKLOADS = {
    'window-a-0': 'cc3f1a96b74fd441f5f9f5b42a749d251e882b4924f4959debf1a9e576908d40',
    'window-a-1': 'f1a368d6aac2f82ad5d0b577d614f5a669f7506c57888ccdd50c6264e1c07e09',
    'window-b-0': 'e6321066d8e085267b537ecc4b2931b0891d02ebd4d71c276fcdf1b8b1adb517',
    'window-b-1': '4b0c89dd1ca426985c0e4877307be54f5e28eecb31285ec7d2da7348f666b571',
}


def job(argv):
    args = argv[:-1] if argv[-1:] == ['--smoke'] else argv
    window.require(len(args) == 10 and args[2:5] == ['--window-curve', '40', '--scratch']
                   and args[6::2] == ['--past', '--exe'] and args[1] in {'.neural/'+k for k in SEEDS},
                   'Expected a canonical window job')
    return dict(name=Path(args[1]).name, args=args, outputs=[args[1], args[1]+'-controls'])


def arguments(argv):
    job(argv)
    with patch.multiple(prior, SEEDS=SEEDS, EXE=EXE, SIM=SIM):
        args = prior.arguments([*argv[:2], '--ordered-curve', *argv[3:]])
    if args.smoke:
        args.iterations = 4
    return args


def _smoke_config(**kw):
    window.require(kw['smoke'] and kw['iterations'] == 2, 'Changed E398 pilot schedule')
    return SimpleNamespace(**dict(kw, iterations=4))


_command = curve.driver.command


def _smoke_command(root, slot, seed, exe, smoke):
    cmd = _command(root, slot, seed, exe, smoke)
    pos = cmd.index('--iterations')+1
    window.require(smoke and cmd[pos] == '2', 'Changed E398 pilot command')
    cmd[pos] = '4'
    return cmd


def _smoke_plan(commands, smoke):
    """The two-round E398 pilot is too short to exercise checkpoint omission."""
    root = Path(commands[0][1]).parent
    opts = queue.read(root/'queue.json')['args']
    window.require(smoke and opts[-1] == '--smoke' and (root/'experiment.json').is_file()
                   and root.parent == Path('.neural') and root.resolve() == Path.cwd()/root
                   and commands == [_smoke_command(root, i, seed, Path(opts[-2]), True)
                                    for i, seed in enumerate(SEEDS[root.name])], 'Changed pilot commands')
    starts = []
    for cmd in commands:
        folder = Path(cmd[1])
        marks = sorted(folder.glob('*.ready.json'))
        window.require(not folder.is_symlink() and len(marks) <= 4 and all(
            not m.is_symlink() and m.name == f'{i:04d}.ready.json' for i, m in enumerate(marks)),
            'Invalid pilot prefix')
        starts.append(len(marks))
    window.require(starts[0]-starts[1] in (0, 1), 'Invalid pilot recovery order')
    return starts, 4


def main(argv):
    args = arguments(argv)
    root, mid = args.directory, 1 if args.smoke else 16
    sha = sha256(encode(job(argv))).hexdigest()
    pin = os.environ.get('TRACE7_WINDOW_SHA256')
    window_worker.restored(root, pin, sha, rounds=args.iterations, mid=mid)

    @cache
    def reviewer():
        # Re-read the original authenticated manifest *after* both workers exit.
        return window.reviewer(root, pin, rounds=args.iterations, mid=mid, job_sha256=sha)

    hooks = {} if pin is None else {'_round': lambda *a: reviewer()(*a)}
    driver = {}
    if args.smoke:
        hooks['_plan'] = _smoke_plan
        driver.update(SimpleNamespace=_smoke_config, command=_smoke_command)
    with (patch.dict(os.environ, TRACE7_WINDOW_JOB_SHA256=sha),
          patch.object(duplex_worker, '__file__', window_worker.__file__),
          patch.multiple(prior, SEEDS=SEEDS, WORKLOADS=WORKLOADS, arguments=lambda _: args),
          patch.multiple(curve, **hooks) if hooks else nullcontext(),
          patch.multiple(curve.driver, **driver) if driver else nullcontext()):
        prior.main(argv)


if __name__ == '__main__':
    main(sys.argv[1:])
