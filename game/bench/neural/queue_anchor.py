"""E1010. Matched historical replay with identical rollout and PPO mechanics."""
from contextlib import contextmanager
from inspect import unwrap
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import anchor_parents as parents
import anchor_registration
import anchor_rule as rule
from anchor_rule import (SEEDS, ROUNDS, MID, WORKLOADS, TREATMENT, LANES, rate,
                         checkpoint, digest, require)
import queue_tempo as paired
from queue_tempo import PAST, PAST_SHA, verify
from span_window import _bind


EXE = '.neural/progress-e1007'
SIM = '0d7135daf37b8ef3b8a401af508ed96ddd58034705c451351d5eeb73d284af20'
REFEREE = {'native_audit.py': 'c58b943cd6cd38a2d834b25186d84d6b680e64ecc4fad8ec3bc1c77693809f46'}
MODULES = (*paired.MODULES, parents, anchor_registration, rule)
# Only imported in the learner after the current module has checked all pins.
EXTRA = ('anchor_cycle.py', 'anchor_capture.py', 'anchor_memory.py',
         'anchor_refresh.py', 'anchor_overlay.py', 'anchor_codec.py')


def _fixed():
    inherited = paired._fixed()
    require(inherited['native.py'] == paired.tempo_parents.WORKER
            and inherited['native_audit.py'] == paired.REFEREE['native_audit.py'],
            'Unexpected paired worker')
    paths = [*(Path(m.__file__) for m in (parents, anchor_registration, rule)),
             *(Path(__file__).with_name(name) for name in EXTRA)]
    return inherited | REFEREE | {'native.py': parents.WORKER} | {
        path.name: digest(path.read_bytes().replace(b'\r\n', b'\n')) for path in paths}


def scripts(manifest):
    return _fixed() | {'warm_rate.py': digest(rule.binding(manifest))}


_check = _bind(paired.Gate.verify_marker, tempo_parents=parents, SEEDS=SEEDS, WORKLOADS=WORKLOADS, rate=rate)


class Gate(paired.Gate):
    def verify_marker(self, row, job, lane, i, *, smoke=False):
        tag = _check(self, row, job, lane, i, smoke=smoke)
        rule.check_history(row['log'][-1], job, LANES.index(lane), i)
        return tag

    def verify_receipt(self, path, row, *, smoke=False):
        tag = super().verify_receipt(path, row, smoke=smoke)
        i = int(path.name[:4])
        previous = paired.queue.read(path.with_name(f'{i-1:04d}.ready.json')) if i else None
        rule.check_chain(row, i, path.with_name(f'{i:04d}.audit.json').read_bytes(), previous)
        weight = path.with_name(f'{i:04d}.pt')
        # A restored sparse archive omits intermediate weights. A fresh
        # publication must still have the just-written, bounded checkpoint.
        if weight.exists() or not path.exists():
            require(weight.is_file() and weight.resolve() == weight.absolute()
                    and 0 < weight.stat().st_size <= 64 << 20, 'Unexpected replay weight size')
        return tag

    def verify_archive(self, job, files):
        evidence = super().verify_archive(job, files)
        for lane in LANES:
            previous = None
            for i in range(ROUNDS):
                stem = f'{lane}/{i:04d}'
                row = json.loads(files[stem+'.ready.json'])
                rule.check_chain(row, i, files[stem+'.audit.json'], previous)
                previous = row
        return evidence


CROSSOVER = Gate(tuple(SEEDS))
job = _bind(paired.job, SEEDS=SEEDS, EXE=EXE)
command = _bind(paired.command, SEEDS=SEEDS, rate=rate, checkpoint=checkpoint)
_summary = _bind(paired._summary, checkpoint=checkpoint, rate=rate)
_prefix = _bind(paired._prefix, SEEDS=SEEDS, WORKLOADS=WORKLOADS, checkpoint=checkpoint, rate=rate,
                circuit_parents=parents, CROSSOVER=CROSSOVER)
prefix = _bind(paired.prefix, _prefix=_prefix)
worker = contextmanager(_bind(unwrap(paired.worker), _fixed=_fixed, __file__=__file__, SEEDS=SEEDS,
                              WORKLOADS=WORKLOADS, TREATMENT=TREATMENT, job=job, prefix=prefix,
                              EXE=EXE, SIM=SIM, command=command, _summary=_summary))
main = _bind(paired.main, job=job, worker=worker)
child = _bind(paired.child, worker=worker, CROSSOVER=CROSSOVER)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[2] in ('0', '1'):
        child(Path(sys.argv[1]), int(sys.argv[2]))
    else:
        main(sys.argv[1:])
