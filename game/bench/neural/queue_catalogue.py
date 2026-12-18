"""Resume a pinned Catalogue C trial at completed, audited update boundaries.

Keep native_trial's training, exact arm comparisons and panel validation.
Partial queue archives exclude panels and the shared controls directory, so
both evaluations rerun against the same cache (including any controls from
an already finished lane). An interrupted persistent arm starts a new
referee pool. Inspect timing_segments before comparing wall time.
"""
from pathlib import Path
import subprocess
import sys
import time
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_native as queue

WORKER = 'a88a0929b936235d9299e959addbd0957024215bcf9d534f7b70e82c88179536'
TRIAL = '96bb5fab9420ecf07c974b30b5b08f52ef5b98a314d2ff9e84bfe2c895e5c11c'
ARMS = ('control', 'control-persistent', 'embedding', 'embedding-persistent')


def worker(script, argv, start):
    """Use the pinned CLI, capturing additional evidence for its repair protocol."""
    import model

    artifacts, receipt, load = queue.artifacts, queue.receipt, model.load

    def files(folder, i):
        hashes = artifacts(folder, i)
        hashes['args.json'] = queue.digest(folder / 'args.json')
        for tag in ('retry', 'referee', 'combined'):
            path = folder / f'{i:04d}.{tag}.json'
            if path.exists():
                hashes[path.name] = queue.digest(path)
        return hashes

    def restore(*a, **kw):
        net, state = load(*a, **kw)
        # torch.load loses the interned AdamW 'step' key shared with the
        # outer checkpoint. Restore that alias so torch.save produces the
        # same bytes, keeping native_trial's exact hash comparison intact.
        if 'optimizer' in state:
            slots = state['optimizer']['state']
            for index, slot in slots.items():
                slots[index] = {sys.intern(k): v for k, v in slot.items()}
        return net, state

    def commit(path, row):
        receipt(path, dict(row, segment=start))

    with (patch.object(queue, 'artifacts', files), patch.object(queue, 'receipt', commit),
          patch.object(model, 'load', restore)):
        queue.worker(script, argv, start)


def run(script, argv):
    import native_trial as trial
    import numpy
    import torch

    args = trial.arguments(argv)
    root = args.directory
    if not getattr(args, 'catalogue', None) or args.validate or root.is_symlink():
        raise ValueError('Expected a catalogue training job')
    parent = getattr(args, args.catalogue)
    device = torch.cuda.get_device_name() if args.device == 'cuda' else args.device
    identity = dict(args=argv, trial=TRIAL, worker=WORKER, parent=queue.digest(parent),
                    past=queue.digest(args.past), simulator=queue.digest(args.exe),
                    torch=str(torch.__version__), numpy=numpy.__version__, device=device)
    root.mkdir(parents=True, exist_ok=True)
    tag = root / 'queue.json'
    if not any(root.iterdir()):
        queue.receipt(tag, identity)
    if queue.read(tag) != identity:
        raise ValueError('Changed queued catalogue job')

    transfer, summary = trial.transfer, trial.summary

    def initialize(source, path, *a):
        # Regenerate the compact anchor from the frozen full checkpoint and
        # compare actual bytes, even if all four training arms are complete.
        temp = path.with_suffix('.partial')
        transfer(source, temp, *a)
        if path.exists() and queue.digest(path) != queue.digest(temp):
            raise ValueError('Changed transferred catalogue policy')
        temp.replace(path)

    def launch(cmd, **kwargs):
        folder = Path(cmd[5])
        if (Path(cmd[3]).resolve() != script.with_name('native.py').resolve()
                or folder.parent != root or folder.name not in ARMS):
            raise ValueError('Unexpected catalogue subprocess')
        return subprocess.run([*cmd[:3], __file__, '--arm', str(time.monotonic()), *cmd[3:]], **kwargs)

    def summarize(folder, rounds, lane, elapsed, *rest):
        # Count active segments, excluding rental downtime and uncommitted
        # work. Keep startup and restore overhead for a restarted worker.
        markers = [queue.read(folder / f'{i:04d}.ready.json') for i in range(len(rounds))]
        segments = len({m['segment'] for m in markers})
        if folder in restored:
            past = restored[folder]
            elapsed = markers[past-1]['wall_s'] + (0 if past == len(rounds) else elapsed)
        return dict(summary(folder, rounds, lane, elapsed, *rest), timing_segments=segments)

    restored = {}
    for arm in ARMS:
        folder = root / arm
        done = len(list(folder.glob('*.ready.json')))
        if done:
            restored[folder] = done
        log = folder.with_suffix('.log')
        if log.exists():
            log.replace(log.with_suffix('.log.partial'))
    proxy = SimpleNamespace(check_output=subprocess.check_output, run=launch)
    with (queue.allow_folder(root), patch.object(trial, 'transfer', initialize),
          patch.object(trial, 'summary', summarize), patch.object(trial, 'subprocess', proxy)):
        trial.run(args)


def main(argv):
    arm = argv[0] == '--arm'
    script = Path(argv[2] if arm else argv[0])
    if (script.name != ('native.py' if arm else 'native_trial.py')
            or queue.digest(script.with_name('native.py')) != WORKER
            or queue.digest(script.with_name('native_trial.py')) != TRIAL):
        raise ValueError('Unknown Catalogue C snapshot')
    sys.path.insert(0, str(script.resolve().parent))
    if arm:
        worker(script, argv[3:], float(argv[1]))
    else:
        run(script, argv[1:])


if __name__ == '__main__':
    main(sys.argv[1:])
