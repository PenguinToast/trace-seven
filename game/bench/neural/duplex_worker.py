"""One GPU, two independent Scratch learners, one collector and one PPO at a time.

The caller pins the native sources, transfers the common parent, and supplies
two native CLI argument lists (without the interpreter or script). Only the
ordinary queue_catalogue receipts survive a restart. Gates and timing logs
are per invocation and never serve as recovery evidence.
"""
import json
import math
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch


ACTOR, LEARNER = .26, .66
PHASES = ('rollout', 'collected', 'learning', 'saved')


def _require(ok, message):
    if not ok:
        raise ValueError(message)


def _plan(commands, smoke):
    _require(len(commands) == 2, 'Expected two native commands')
    rounds = 2 if smoke else 4
    starts, seeds, options = [], [], []
    folders = [Path(c[1]) for c in commands]
    for slot, (argv, folder) in enumerate(zip(commands, folders)):
        _require(folder.parent == folders[0].parent and folder.name == f'lane{slot}'
                 and not folder.is_symlink() and (folder.parent / 'experiment.json').is_file(),
                 'Expected sibling lane0 and lane1 in the experiment')
        flags = argv[2:].copy()

        def value(flag):
            _require(flags.count(flag) == 1 and flags[-1] != flag, 'Expected ' + flag)
            return flags[flags.index(flag) + 1]

        _require(value('--device') == ('cpu' if smoke else 'cuda') and int(value('--iterations')) == rounds
                 and value('--epochs') == '2' and int(value('--audit-workers')) > 0
                 and all(flags.count(k) == 1 for k in ('--stream-audit', '--repair-mismatches',
                         '--resident', '--ppo-no-prefill', '--catalogue-padding', '--checkpoint'))
                 and not {'--resume', '--resumable', '--transfer', '--audit-chunk'} & set(flags),
                 'Expected audited two-pass resident training')
        seeds.append(int(value('--seed')))
        flags[flags.index('--seed') + 1] = ''
        options.append(flags)
        marks = sorted(p.name for p in folder.glob('*.ready.json'))
        _require(len(marks) <= rounds and marks == [f'{i:04d}.ready.json' for i in range(len(marks))],
                 'Noncontiguous ready markers')
        starts.append(len(marks))
    _require(options[0] == options[1] and seeds[0] != seeds[1] and commands[0][0] != commands[1][0],
             'Expected matching settings but distinct workloads and seeds')
    _require(starts[0] - starts[1] in (0, 1), 'Invalid duplex recovery order')
    return starts, rounds


class _Gate:
    def __init__(self, folder, slot, starts, serial, deadline, cuda):
        self.folder, self.slot, self.serial, self.deadline = folder, slot, serial, deadline
        self.first = sum(starts)
        self.index = 2 * starts[slot] + slot
        self.step = 0
        self.cuda = cuda
        self.trace = folder / f'{slot}.jsonl'
        self.trace.touch(exist_ok=False)

    def signal(self, key):
        (self.folder / key).touch(exist_ok=False)

    def wait(self, key):
        if self.serial:
            return 0.
        start = time.monotonic()
        while not (self.folder / key).is_file():
            if time.monotonic() >= self.deadline:
                raise TimeoutError('Duplex handoff expired')
            time.sleep(.005)
        return time.monotonic() - start

    def event(self, name):
        _require(PHASES[self.step] == name, 'Out-of-order duplex phase')
        clock = time.monotonic
        cuda = self.cuda
        if cuda:
            cuda.synchronize()
            if name in ('collected', 'saved'):
                cuda.empty_cache()
                cuda.set_per_process_memory_fraction(ACTOR)
        waited = 0.
        if self.index > self.first and name in ('rollout', 'learning'):
            prior = 'collected' if name == 'rollout' else 'saved'
            waited = self.wait(f'{prior}-{self.index-1}')
        reserved = cuda.memory_reserved() if cuda else 0
        if cuda:
            _require(reserved <= ACTOR * cuda.get_device_properties(0).total_memory,
                     'Lost actor memory headroom')
            if name == 'learning':
                cuda.set_per_process_memory_fraction(LEARNER)
        with self.trace.open('a') as out:
            print(json.dumps(dict(event=name, index=self.index, clock=clock(),
                                  reserved=reserved, wait_s=waited)), file=out)
        if name in ('collected', 'saved'):
            self.signal(f'{name}-{self.index}')
        if name == 'saved':
            self.index += 2
        self.step = (self.step + 1) % len(PHASES)


def _child(folder, slot):
    # The embedded Windows CPU interpreter omits the entrypoint directory.
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import queue_catalogue as catalogue
    info = json.loads((folder / 'run.json').read_bytes())
    argv = info['commands'][slot]
    script = Path(info['script'])
    sys.path.insert(0, str(script.resolve(strict=True).parent))
    import native_audit
    import resident
    import torch

    cuda = None if info['smoke'] else torch.cuda
    if cuda:
        _require(cuda.device_count() == 1 and '4090' in cuda.get_device_name(), 'Expected one 4090')
        cuda.set_per_process_memory_fraction(ACTOR)
    gate = _Gate(folder, slot, info['starts'], info['serial'], info['deadline'], cuda)
    queue = catalogue.queue
    prefix, receipt = queue.prefix, queue.receipt
    audit, stage = native_audit.StreamAudit, resident.Resident

    def checked(*a):
        # Check both prefixes, including AdamW checkpoint hashes and any
        # repair artifacts, before admitting the first new collector.
        rows = prefix(*a)
        _require(len(rows) == info['starts'][slot], 'Changed duplex prefix')
        gate.signal(f'checked-{slot}')
        gate.wait(f'checked-{1-slot}')
        return rows

    def begin(*a, **kw):
        gate.event('rollout')
        return audit(*a, **kw)

    def learn(*a, **kw):
        gate.event('collected')
        gate.event('learning')
        return stage(*a, **kw)

    def commit(path, row):
        _require(gate.step == 3 and path == Path(argv[1]) / f'{gate.index//2:04d}.ready.json',
                 'Unexpected duplex commit')
        receipt(path, row)
        gate.event('saved')

    with patch.multiple(queue, prefix=checked, receipt=commit), patch.object(native_audit, 'StreamAudit', begin), \
            patch.object(resident, 'Resident', learn):
        catalogue.worker(script, argv, info['start'])
    _require(gate.step == 0 and gate.index == 2 * info['rounds'] + slot, 'Incomplete duplex worker')


def _timing(info, runs, end, unix_end):
    spans = {}
    for slot, run in enumerate(runs):
        previous = spawn = run.pop('spawn')
        finished = run.pop('finished')
        events = run['events']
        first, count = info['starts'][slot], info['rounds']
        _require([(e['index'], e['event']) for e in events] ==
                 [(2*i+slot, p) for i in range(first, count) for p in PHASES], 'Incomplete duplex timeline')
        for e in events:
            _require(previous <= e['clock'] <= finished and
                     0 <= e['wait_s'] <= e['clock'] - previous, 'Impossible duplex timing')
            previous = e['clock']
            spans.setdefault(e['index'], []).append(previous)
        begin = finished if not events else events[0]['clock'] - events[0]['wait_s']
        run.update(slot=slot, start_iteration=first, end_iteration=count, startup_s=begin-spawn,
                   finish_s=finished - previous if events else 0.,
                   wait_s=sum(e['wait_s'] for e in events))
    if info['serial']:
        if runs[0]['events'] and runs[1]['events']:
            _require(runs[0]['events'][-1]['clock'] <= runs[1]['events'][0]['clock'], 'Not serial')
    else:
        for i in range(sum(info['starts']) + 1, 2 * info['rounds']):
            _require(spans[i-1][1] <= spans[i][0] and spans[i-1][3] <= spans[i][2],
                     'Concurrent collectors or learners')
    common = sum(max(0., min(a[3], b[1]) - max(a[2], b[0])) for a in spans.values() for b in spans.values())
    rollout = sum(c-r for r, c, _, _ in spans.values())
    learning = sum(s-p for _, _, p, s in spans.values())
    seconds = end - info['start']
    return dict(mode='serial' if info['serial'] else 'overlap', runs=runs, start=info['start'], end=end,
                unix_start=info['unix_start'], unix_end=unix_end, seconds=seconds, overlap_s=common,
                rollout_s=rollout, learning_s=learning, outside_s=seconds+common-rollout-learning)


def run(script, commands, *, smoke=False, timeout=1500, serial=False):
    """Run two pinned native argv lists, or serialize a CPU smoke for replay comparison."""
    _require(math.isfinite(timeout) and timeout > 0 and (not serial or smoke), 'Invalid duplex settings')
    commands = [list(map(str, c)) for c in commands]
    starts, rounds = _plan(commands, smoke)
    env = os.environ.copy()
    if smoke:
        env['CUDA_VISIBLE_DEVICES'] = '-1'
    env.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    with tempfile.TemporaryDirectory(prefix='duplex-') as tmp:
        folder = Path(tmp)
        start = time.monotonic()
        info = dict(start=start, unix_start=time.time(), deadline=start+timeout, smoke=smoke, serial=serial,
                    starts=starts, rounds=rounds, commands=commands, script=str(script))
        (folder / 'run.json').write_text(json.dumps(info))
        procs, runs = [], []

        def wait():
            while True:
                for p, data in zip(procs, runs, strict=True):
                    code = p.poll()
                    if code is not None:
                        data.setdefault('finished', time.monotonic())
                        if code:
                            raise RuntimeError(f'Duplex worker failed with status {code}')
                if all('finished' in data for data in runs):
                    return
                if time.monotonic() >= info['deadline']:
                    raise TimeoutError('Duplex training deadline exceeded')
                time.sleep(.02)

        try:
            for slot, command in enumerate(commands):
                log = Path(command[1]).with_suffix('.log')
                _require(not log.is_symlink(), 'Unexpected duplex log link')
                if log.is_file():
                    log.rename(log.with_suffix(f'.{time.time_ns()}.partial'))
                with log.open('xb') as out:
                    runs.append(dict(spawn=time.monotonic()))
                    procs.append(subprocess.Popen([sys.executable, '-B', '-u', __file__, tmp, str(slot)],
                                                  stdout=out, env=env, start_new_session=os.name == 'posix'))
                if serial:
                    wait()
            wait()
            end, unix_end = time.monotonic(), time.time()
        finally:
            for proc in procs:
                if proc.poll() is None:
                    if os.name == 'posix':
                        try:
                            os.killpg(proc.pid, signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                    else:
                        proc.kill()
                proc.wait()
        for slot, data in enumerate(runs):
            data['events'] = [json.loads(x) for x in (folder / f'{slot}.jsonl').read_bytes().splitlines()]
        return _timing(info, runs, end, unix_end)


if __name__ == '__main__':
    _child(Path(sys.argv[1]), int(sys.argv[2]))
