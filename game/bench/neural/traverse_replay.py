"""E1385. Replay accepted Traverse actions on the E1384 Linux training binary.

From the operator game/ use python3 -IB traverse_replay.py ATTEMPT.
Add --fixed for the E1390 repair and a fresh receipt directory.
After a partial publication, rerun to extend verified receipts through
both terminal archives. A successful partial run is not a promotion.
"""
from argparse import ArgumentParser
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as replay
from dual_report import require
import traverse_results as study


BINARY = Path('.neural/linux-e1384/trace7-sim')
PIN = '266cceef3184a62d8b5cc680f54c52724516625aeb301fed5c5c71b2c59c6a73'
PROOFS = Path('.neural/replay-e1385/verified')


FIXED = (Path('.neural/linux-e1390/trace7-sim'),
         '564180e43382d8bd84a043d7d62341254457536536241e9241d10613e9a309f2',
         Path('.neural/replay-e1392/verified'))


def verify(attempt, *, fixed=False):
    binary, pin, proofs = FIXED if fixed else (BINARY, PIN, PROOFS)
    require(attempt.resolve(strict=True) == attempt.absolute()
            and attempt.parent.absolute() == study.plan.TARGET.absolute()
            and binary.resolve(strict=True) == binary.absolute()
            and proofs.resolve() == proofs.absolute(), 'Unexpected replay paths')
    replay.pinned(binary, pin)
    jobs, course, scripts = study._inputs(attempt)
    require(tuple(j['name'] for j in jobs) == tuple(study.plan.SEEDS), 'Changed Traverse devices')
    proofs.mkdir(exist_ok=True, parents=True)
    results = []
    for job in jobs:
        row = replay.verify_job(attempt, job, binary, pin, proofs, plan=study.plan,
                                circuit=(study, course, scripts))
        require(row['full_catalog'] and row['verifier'] == replay.identity(pin)
                and (not row['terminal'] or row['updates'] == 2*study.plan.ROUNDS),
                'Incomplete catalogue, changed verifier or truncated terminal')
        print(json.dumps(row), flush=True)
        results.append(row)
    replay.pinned(binary, pin)
    return dict(actor=pin, complete=all(row['terminal'] for row in results), jobs=results,
                **{k: sum(row[k] for row in results) for k in replay.FIELDS})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--fixed', action='store_true')
    print(json.dumps(verify(**vars(cli.parse_args())), allow_nan=False), flush=True)
