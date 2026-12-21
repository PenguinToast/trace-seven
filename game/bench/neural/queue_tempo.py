"""E983. Paired rates on the E859 two-pass learner with E968 direct verification."""
from contextlib import contextmanager
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_gate import _adapt
import completed_gate
import forecast_registration
import queue_circuit as circuit
import queue_relay as prior
import queue_span
from queue_warm import curve, driver, queue, window_worker
import queue_warm as warm
from queue_relay import PAST, PAST_SHA
from span_window import _bind
import stock_gate
import stride_gate
import tempo_parents
import tempo_registration
import tempo_rule
from tempo_rule import (BASE, SEEDS, MID, ROUNDS, WORKLOADS, TREATMENT, LANES, rate,
                        checkpoint, digest, require)


EXE = '.neural/progress-e979'
SIM = 'bf19e245303c1623d1e8f5353ee16790c75f6414e307941f79e673179b1fb302'
REFEREE = {'native_audit.py': 'e271a8b1011fd2c2d01070b42bdaf57958124ccfc386a0d2392454452bc747d3'}
MODULES = (tempo_parents.original, tempo_rule.pair, forecast_registration,
           tempo_parents, tempo_registration, tempo_rule)


def _fixed():
    inherited = prior._fixed()
    del inherited['warm_rate.py']
    require(digest(tempo_parents.canonical(inherited)) ==
            'bf28838196be8067ff2dcca674089bcc031e86332515e21ca65c46cc6765d33b', 'Changed E859 learner')
    return inherited | REFEREE | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n')) for m in MODULES}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(tempo_rule.binding(manifest))}


class Gate(stride_gate.Gate):
    """Require direct attestations for the same lane-0 chance stream on both arms."""
    verify_archive = stock_gate.Crossover.verify_archive

    def verify_marker(self, row, job, lane, i, *, smoke=False):
        require(type(i) is int and 0 <= i < (4 if smoke else ROUNDS), 'Unknown tempo update')
        marker = _adapt(stride_gate.Gate.verify_marker, '{stock_gate.LANES.index(lane)}', '0')
        with patch.object(stride_gate, 'direct', completed_gate.carry):
            tag = marker(self, row, job, lane, i, smoke=smoke)
        identity, timer = row['identity'], row['log'][-1]
        record = timer['warm_rate']
        slot = LANES.index(lane)
        require(identity['worker'] == tempo_parents.WORKER and identity['initial'] == record['parent']['checkpoint']
                and identity['workload'] == record['workload'] and record['seed'] == SEEDS[job][slot]
                and (smoke or record['workload'] == WORKLOADS[f'{job}-{slot}'])
                and record['rate'] == timer['effective_lr'] == rate(job, slot)
                and record['parent']['rate'] == BASE and 'forecast' not in record
                and timer['shared']['device'] == ('cpu' if smoke else 'cuda'), 'Wrong tempo assignment')
        return tag

    @contextmanager
    def install(self, folder, slot, queue):
        with patch.object(completed_gate, 'ROUNDS', ROUNDS), super().install(folder, slot, queue):
            yield


CROSSOVER = Gate(tuple(SEEDS))
job = _bind(queue_span.job, SEEDS=SEEDS, ROUNDS=ROUNDS, EXE=EXE)
command = _bind(circuit.command, checkpoint=checkpoint, SEEDS=SEEDS, rate=rate, ROUNDS=ROUNDS)
_summary = _bind(circuit._summary, checkpoint=checkpoint, rate=rate)


def verify(log):
    import shared_epoch
    import stream_epoch
    # The exact arm is checked by the assignment, prefix and marker readers.
    checker = _adapt(shared_epoch.verify, "warm['rate'] == 3e-6", "warm['rate'] in (3e-6, 6e-6)")
    with patch.object(shared_epoch, 'verify', checker):
        return stream_epoch.verify(log)


_prefix = _bind(circuit.prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
                circuit_parents=tempo_parents, CROSSOVER=CROSSOVER, verify=verify, ROUNDS=ROUNDS)


def prefix(adapter, lane, count, smoke):
    root = lane.parent
    require(queue.digest(root/'lane0-workload.json') == queue.digest(root/'lane1-workload.json'),
            'Mismatched paired schedules')
    return _prefix(adapter, lane, count, smoke)


@contextmanager
def worker(script):
    pins = queue.read(script.with_name('circuit_pins.json'))
    require(pins == _fixed() | {'warm_rate.py': pins['warm_rate.py']}, 'Changed tempo pins')
    with (patch.multiple(warm, __file__=__file__, SEEDS=SEEDS, SCRIPTS=pins, WORKLOADS=WORKLOADS,
                         job=job, _prefix=prefix),
          patch.multiple(warm.pair, EXE=EXE, SIM=SIM),
          patch.multiple(driver, SEEDS=SEEDS, EXE=EXE, SIM=SIM, WORKLOADS=WORKLOADS, _smoke_command=command),
          patch.multiple(curve.driver, command=command, summarize=_summary()),
          patch.object(driver.prior, 'SCRIPTS', pins),
          patch.object(window_worker, '__file__', __file__)):
        module = warm._adapter(script)
        import ordered_learner
        import shared_epoch
        import stream_epoch
        for item in (ordered_learner, shared_epoch, stream_epoch):
            require(Path(item.__file__).resolve() == script.with_name(item.__name__+'.py').resolve(),
                    'Unexpected tempo learner module')
        require(queue.digest(stock_gate.LIBRARY) == '1a780cb0d4cfff8008eba0bf5d09c8eb567d10ae8aa737346d71b2c774c88d0f'
                and queue.digest(Path('.neural/libcompact_stream.so')) == stream_epoch.LIBRARIES['cuda']
                and queue.digest(prior.completed_gate.LIBRARY) == prior.completed_gate.PIN
                and module.SEEDS == SEEDS and module.WORKLOADS == WORKLOADS
                and module.TREATMENT == TREATMENT and module.verify is stream_epoch.verify, 'Changed tempo package')
        parents = {name: value['checkpoint'] for name, value in module.course.parents.items()}
        with patch.object(warm, 'PARENTS', parents), patch.object(ordered_learner, 'verify', verify):
            yield


def main(argv):
    import group_panels
    job(argv)
    with worker(Path(argv[0])), patch.object(curve, 'evaluate', group_panels.evaluate):
        return warm.main(argv)


def child(folder, slot):
    info = queue.read(folder/'run.json')
    require(type(info['smoke']) is bool and info['rounds'] == (4 if info['smoke'] else ROUNDS),
            'Changed tempo length')
    with worker(Path(info['script'])), CROSSOVER.install(folder, slot, queue):
        return warm.child(folder, slot)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
