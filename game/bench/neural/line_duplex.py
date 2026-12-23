"""Exercise the sealed E1534 training worker and an uneven two-lane restart on CPU."""
from contextlib import chdir
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import circuit_rehearsal
import forecast_rehearsal as pilot
import line_plan as plan
from span_window import _bind
import voyage_window


def run(folder, job, pin=None):
    # Local --smoke uses an absolute Windows executable in place of the
    # pinned Linux path used to route Voyage and Line on the worker.
    with patch.object(pilot.cloud_queue, 'harness_for', lambda _: 'queue_line.py'):
        pilot.run(folder, job, pin)


def inspect(folder, job, course):
    root = Path(job['outputs'][0])
    info = []
    with chdir(folder):
        for lane in plan.adapter.LANES:
            steps = plan.worker.prefix(course, root/lane, 4, True)
            proof = [json.loads((root/lane/f'{i:04d}.ready.json').read_bytes())['line'] for i in range(4)]
            info.append((steps, proof))
    return info


def rehearse(devices=(0, 1)):
    require(os.name == 'nt' and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU worker only')
    exe = regular(plan.HERE.parent/'rust/target/release/trace7-sim.exe')
    require(sha256(exe.read_bytes()).hexdigest() ==
            '932476e76a13e91887078f55fcdb36592c222d44fcd81fb40a2b310ebdb84737', 'Wrong CPU binary')
    _, course, _ = plan._sealed(plan.TARGET)
    frozen = pilot.workers(plan.TARGET, plan.LAUNCH)
    pack = _bind(circuit_rehearsal.pack, windows=voyage_window)
    resume = _bind(circuit_rehearsal.resume, plan=plan, pack=pack, run=run)
    compare = _bind(circuit_rehearsal.compare, circuit_gate=plan.worker)
    for device in devices:
        with TemporaryDirectory(dir=Path('.neural').resolve()) as tmp:
            full, second = Path(tmp)/'full', Path(tmp)/'resumed'
            job = pilot.deploy(plan, plan.TARGET, full, exe, device, frozen)
            name = job['name']
            parents = tuple(course.parents[name][lane]['checkpoint'] for lane in plan.adapter.LANES)
            print('Starting', name, flush=True)
            run(full, job)
            proof = inspect(full, job, course)
            _, before = pack(full, job, 8, True, parents)
            require(job == pilot.deploy(plan, plan.TARGET, second, exe, device, frozen), 'Different restart')
            doc = resume(full, second, job, 5, parents)
            compare(full/job['outputs'][0], second/job['outputs'][0], doc)
            _, after = pack(second, job, 8, True, parents)
            require(before['omitted'] == after['omitted'] and inspect(second, job, course) == proof,
                    'Different labels, passes or optimizer age')
            for steps, rows in proof:
                print(name, rows[0]['learner'], steps,
                      {k: sum(p[k] for p in rows) for k in ('games', 'roots', 'later', 'following', 'changed')},
                      flush=True)


if __name__ == '__main__':
    rehearse()
