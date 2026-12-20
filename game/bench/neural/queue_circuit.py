"""E851. Four independent 240-update Scratch streams with offline evaluation."""
from contextlib import contextmanager
import inspect
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_parents
import circuit_registration
import circuit_rule
from circuit_gate import CROSSOVER, verify
from circuit_rule import SEEDS, ROUNDS, MID, WORKLOADS, LANES, checkpoint, rate, digest, require
import queue_frontier
import queue_span as span
from queue_span import PAST, PAST_SHA, curve, driver, warm, queue
from stock_gate import LIBRARY


EXE = '.neural/progress-e850'
SIM = '03165bdaa6427e7a51180549d5147eddcfec22c9ca6c46edcf587e37b8cfe0ab'


def _fixed():
    return queue_frontier.SCRIPTS | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n'))
        for m in (circuit_parents, circuit_registration, circuit_rule)}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(circuit_rule.binding(manifest))}


def job(argv):
    with patch.multiple(span, SEEDS=SEEDS, EXE=EXE):
        return span.job(argv)


def command(root, slot, seed, exe, smoke):
    parent = checkpoint(root, slot)
    require(seed == SEEDS[root.name][slot] and type(smoke) is bool, 'Wrong circuit command')
    with patch.object(curve.driver, 'ROUNDS', ROUNDS):
        cmd = driver._command(root, slot, seed, exe, smoke)
    cmd[cmd.index('--checkpoint')+1] = str(parent)
    cmd[cmd.index('--lr')+1] = str(rate(root.name, slot))
    if smoke:
        cmd[cmd.index('--iterations')+1] = '4'
    return cmd


def prefix(adapter, lane, count, smoke):
    """Reconstruct the AdamW age from both passes including retired updates."""
    root = lane.parent
    slot = LANES.index(lane.name)
    require(type(smoke) is bool and type(count) is int and 0 <= count <= (4 if smoke else ROUNDS),
            'Wrong circuit prefix')
    workload = queue.digest(root/(lane.name+'-workload.json'))
    record = adapter.assignment(SEEDS[root.name][slot], lane.name, workload)
    parent = record['parent']['checkpoint']
    require((smoke or workload == WORKLOADS[f'{root.name}-{slot}'])
            and parent == queue.digest(checkpoint(root, slot)) and record['rate'] == rate(root.name, slot),
            'Changed circuit assignment')
    steps = record['parent']['adam_steps']
    for i in range(count):
        path = lane/f'{i:04d}.ready.json'
        row = queue.read(path)
        identity, timer = row['identity'], row['log'][-1]
        require(identity['worker'] == circuit_parents.WORKER and identity['initial'] == parent
                and identity['workload'] == workload and timer['warm_rate'] == record
                and timer['shared']['device'] == ('cpu' if smoke else 'cuda'), 'Changed circuit prefix')
        CROSSOVER.verify_receipt(path, row, smoke=smoke)
        steps += sum(p['backward'] for p in verify(row['log'])['passes'])
    return steps


def _summary():
    # E348 assumed one initial digest and one LR. Look up the independent
    # assignment here too, never accept those values from a worker's args.
    fn = curve.driver.summarize
    source = inspect.getsource(fn)
    for old, new in (("root/'scratch.pt'", "expected_parent(root, run['slot'])"),
                     ("3e-6", "expected_rate(root.name, run['slot'])")):
        require(source.count(old) == 1, 'Changed duplex summary')
        source = source.replace(old, new)
    namespace = dict(vars(curve.driver), expected_parent=checkpoint, expected_rate=rate)
    exec(compile(source, fn.__code__.co_filename, 'exec'), namespace)
    return namespace['summarize']


@contextmanager
def worker(script, smoke):
    import span_window
    pins = queue.read(script.with_name('circuit_pins.json'))
    require(pins == _fixed() | {'warm_rate.py': pins['warm_rate.py']}, 'Changed circuit learner pins')
    with (patch.multiple(span, __file__=__file__, SEEDS=SEEDS, EXE=EXE, SIM=SIM,
                         SCRIPTS=pins, WORKLOADS=WORKLOADS),
          patch.object(span_window, 'NAMES', tuple(SEEDS)), span._worker(smoke)):
        module = warm._adapter(script)
        import ordered_learner
        import shared_epoch
        import stream_epoch
        for item in (ordered_learner, shared_epoch, stream_epoch):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected circuit learner module')
        require(queue.digest(LIBRARY) == '1a780cb0d4cfff8008eba0bf5d09c8eb567d10ae8aa737346d71b2c774c88d0f'
                and queue.digest(Path('.neural/libcompact_stream.so')) == stream_epoch.LIBRARIES['cuda']
                and module.SEEDS == SEEDS and module.WORKLOADS == WORKLOADS
                and module.verify is stream_epoch.verify, 'Changed circuit learner or libraries')
        parents = {name: pair['lane0']['checkpoint'] for name, pair in module.course.parents.items()}
        with (patch.multiple(warm, PARENTS=parents, TREATMENT=circuit_rule.TREATMENT, _prefix=prefix),
              patch.object(ordered_learner, 'verify', verify),
              patch.object(driver, '_smoke_command', command),
              patch.multiple(curve.driver, command=command, summarize=_summary()),
              patch.object(curve, 'evaluate', lambda trial, args, initial: ([], {}))):
            yield


def child(folder, slot):
    info = queue.read(folder/'run.json')
    smoke = info['smoke']
    require(type(smoke) is bool and info['rounds'] == (4 if smoke else ROUNDS), 'Changed circuit length')
    with worker(Path(info['script']), smoke), CROSSOVER.install(folder, slot, queue):
        return warm.child(folder, slot)


def main(argv):
    job(argv)
    with worker(Path(argv[0]), argv[-1] == '--smoke'):
        independent = span._adapt(warm.main,
            "trial.check_prefix(root/'lane0', root/'lane1', 1, identical_updates=False)",
            "require(queue.digest(root/'lane0-workload.json') != queue.digest(root/'lane1-workload.json'), "
            "'Repeated circuit workload')")
        with patch.object(warm.pair, 'main', driver.main):
            return independent(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
