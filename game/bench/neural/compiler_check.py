"""E997. Check a candidate Linux build on new, audited Scratch trajectories.

Use compiler_check.py ATTEMPT --workers 2. Add --access for the E1007 build. Reuse only per-marker matching
receipts. No GPU, learner, policy, or active deployment is modified.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
import json
from multiprocessing import get_context
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as replay
from compiler_replay import actors
from dual_report import require
import credit_results
import tempo_results


PROFILED = '1fbdf9a63098217988ecefab06f4bf47eaf81dad2e26b37dda25dafd692fdf43'


ACCESS = '0d7135daf37b8ef3b8a401af508ed96ddd58034705c451351d5eeb73d284af20'


def check(attempt, workers, *, access=False):
    if access:
        exe, pin = Path('.neural/linux-e1007/trace7-sim'), ACCESS
        require(exe.resolve(strict=True) == exe.absolute(), 'Unexpected access actor path')
        replay.pinned(exe, pin)
    else:
        exe, pin = actors(PROFILED)['pgo']
    require(1 <= workers <= 4 and attempt.resolve(strict=True) == attempt.absolute(), 'Invalid replay scope')
    if attempt.parent.absolute() == tempo_results.plan.TARGET.absolute():
        plan = tempo_results.plan
        _, course, _ = plan._sealed(attempt.parent)
        jobs = plan.jobs()
        circuit = None
        # Paired rate learners share a parent and the same schedule per device.
        # Reauthenticate the archived strengths before checking every trajectory.
        saved = json.loads((attempt/'tempo.verified.json').read_bytes())
        require(saved == json.loads(json.dumps(tempo_results.report(attempt), allow_nan=False)),
                'Changed E983 terminal report')
        expected = {device['job']: device['archive'] for device in saved['devices']}
        config = SimpleNamespace(PARENTS={j: row['checkpoint'] for j, row in course.parents.items()},
                                 ROUNDS=plan.ROUNDS, WORKLOADS=plan.WORKLOADS,
                                 CROSSOVER=tempo_results.worker.CROSSOVER)
    else:
        config = credit_results.plan
        require(attempt.parent.absolute() == config.TARGET.absolute(), 'Expected E983 or E991')
        jobs, course, scripts = credit_results._inputs(attempt)
        circuit = credit_results, course, scripts
        expected = None
    folder = Path('.neural/compiler-e997')/attempt.parent.name
    require(folder.resolve() == folder.absolute() and len(jobs) == 2, 'Invalid receipt path or jobs')
    folder.mkdir(exist_ok=True, parents=True)
    results = []
    with ProcessPoolExecutor(workers, mp_context=get_context('spawn')) as pool:
        for job in jobs:
            row = replay.verify_job(attempt, job, exe, pin, folder, plan=config,
                                    circuit=circuit, pool=pool, workers=workers)
            if expected is not None:
                require(row['terminal'] and row['archive'] == expected[job['name']]
                        and row['updates'] == 80, 'Wrong E983 archive')
            print(json.dumps(row), flush=True)
            results.append(row)
    replay.pinned(exe, pin)
    return dict(actor=pin, jobs=results, **{k: sum(row[k] for row in results) for k in replay.FIELDS})


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--workers', type=int, choices=range(1, 5), default=2)
    cli.add_argument('--access', action='store_true', help='Verify the E1007 set-aside actor')
    args = cli.parse_args()
    print(json.dumps(check(args.attempt, args.workers, access=args.access)), flush=True)
