"""E1047. Audit each registration schedule under the common chance stream."""
from contextlib import contextmanager
from functools import partial
from inspect import unwrap
import json
from pathlib import Path
import sys
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import context_parents as parents
import context_schedule as schedules
import context_rule as rule
from context_rule import (SEEDS, ROUNDS, MID, WORKLOADS, TREATMENT, LANES, rate,
                          checkpoint, digest, require)
import queue_tempo as paired
from queue_tempo import PAST, PAST_SHA, verify, curve, driver, warm, queue
from span_window import _bind

EXE = '.neural/progress-e1007'
SIM = '0d7135daf37b8ef3b8a401af508ed96ddd58034705c451351d5eeb73d284af20'
REFEREE = {'native_audit.py': 'fe1ba9542fbd9740496742a9dc17438af259670eba82f52ad65d9053335c69ca'}
MODULES = (*paired.MODULES, parents, schedules, rule)


def _fixed():
    return paired._fixed() | REFEREE | {
        Path(m.__file__).name: digest(Path(m.__file__).read_bytes().replace(b'\r\n', b'\n'))
        for m in (parents, schedules, rule)}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(rule.binding(manifest))}


class Gate(paired.Gate):
    verify_marker = _bind(paired.Gate.verify_marker, tempo_parents=parents, SEEDS=SEEDS,
                          WORKLOADS=WORKLOADS, rate=rate)


CROSSOVER = Gate(tuple(SEEDS))
job = _bind(paired.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(paired.command, SEEDS=SEEDS, rate=rate, checkpoint=checkpoint)
_summary = _bind(paired._summary, checkpoint=checkpoint, rate=rate)
_prefix = _bind(paired._prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
                circuit_parents=parents, CROSSOVER=CROSSOVER)


def prefix(adapter, lane, count, smoke):
    root = lane.parent
    sibling = LANES[1-LANES.index(lane.name)]
    rule.check_workloads(root.name, lane.name, (root/(lane.name+'-workload.json')).read_bytes(),
                         (root/(sibling+'-workload.json')).read_bytes(), smoke)
    return _prefix(adapter, lane, count, smoke)


worker = contextmanager(_bind(unwrap(paired.worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                              WORKLOADS=WORKLOADS, TREATMENT=TREATMENT, job=job, prefix=prefix,
                              EXE=EXE, SIM=SIM, command=command, _summary=_summary))
child = _bind(paired.child, worker=worker, CROSSOVER=CROSSOVER)


def prepare(setup, trial, args, options, base):
    name = args.directory.name
    config = curve.driver.SimpleNamespace
    pins = schedules.SMOKE if args.smoke else WORKLOADS
    expected = {}

    def deals(cmd):
        slot = len(expected)
        key = f'{name}-{slot}'
        require(slot < 2 and cmd[cmd.index('--seed')+1] == key
                and cmd[cmd.index('--rounds')+1] == str(args.iterations),
                'Unexpected context schedule request')
        expected[key] = pins[key]
        path = (Path(schedules.OTHER_PATH) if slot == TREATMENT[name]
                else args.trial.parent.parent/'rust/range.json')
        data = schedules.expand(key, path.read_bytes())
        if args.smoke:
            data = json.dumps(dict(rounds=json.loads(data)['rounds'][:4])).encode()
        return data

    def settings(**kw):
        return config(**dict(kw, seed=name+'-0', deals=args.deals))

    with patch.multiple(curve.driver, subprocess=SimpleNamespace(check_output=deals),
                        SimpleNamespace=settings):
        result = setup(trial, args, options, base)
    require(len(expected) == 2 and result[2]['workloads'] == expected, 'Changed paired registrations')
    return result


def main(argv):
    import group_panels
    name = job(argv)['name']
    script = Path(argv[0])
    with worker(script):
        require(queue.digest(Path(argv[5])) == warm.PARENTS[name] and queue.digest(Path(PAST)) == PAST_SHA,
                'Changed initial policy or Past')
        adapter = warm._adapter(script)
        import horizon_inputs
        require(Path(horizon_inputs.__file__).resolve() == script.with_name('horizon_inputs.py').resolve(),
                'Unexpected transfer module')
        args = driver.arguments(argv)
        summarize = curve.driver.summarize

        def checked(trial, root, specs, base, run):
            # Both independent receipts must prove the same initial optimizer
            # and chance seeds. Different legal moves need not have equal traces.
            steps = prefix(adapter, root/f"lane{run['slot']}", len(specs), args.smoke)
            diagnostics = trial.rate_diagnostics

            def endpoint(folder, saved, state, rate, count):
                warm._age(state, steps)
                return diagnostics(folder, saved, state, rate, count)

            with patch.multiple(trial, check_conversion=adapter.check_conversion, rate_diagnostics=endpoint):
                return summarize(trial, root, specs, base, run)

        with (patch.object(horizon_inputs, 'transfer', partial(adapter.stage, SEEDS[name][0])),
              patch.object(curve, 'prepare', partial(prepare, curve.prepare)),
              patch.object(curve, 'evaluate', group_panels.evaluate),
              patch.object(curve.driver, 'summarize', checked),
              patch.object(driver, 'arguments', lambda _: args)):
            return driver.main(argv)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
