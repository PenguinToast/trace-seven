"""E1385. Replay accepted Traverse actions on the E1384 Linux training binary.

From the operator game/ use python3 -IB traverse_replay.py ATTEMPT.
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


def verify(attempt):
    require(attempt.resolve(strict=True) == attempt.absolute()
            and attempt.parent.absolute() == study.plan.TARGET.absolute()
            and BINARY.resolve(strict=True) == BINARY.absolute()
            and PROOFS.resolve() == PROOFS.absolute(), 'Unexpected replay paths')
    replay.pinned(BINARY, PIN)
    jobs, course, scripts = study._inputs(attempt)
    require(tuple(j['name'] for j in jobs) == tuple(study.plan.SEEDS), 'Changed Traverse devices')
    PROOFS.mkdir(exist_ok=True, parents=True)
    results = []
    for job in jobs:
        row = replay.verify_job(attempt, job, BINARY, PIN, PROOFS, plan=study.plan,
                                circuit=(study, course, scripts))
        require(row['full_catalog'] and row['verifier'] == replay.identity(PIN)
                and (not row['terminal'] or row['updates'] == 2*study.plan.ROUNDS),
                'Incomplete catalogue, changed verifier or truncated terminal')
        print(json.dumps(row), flush=True)
        results.append(row)
    replay.pinned(BINARY, PIN)
    return dict(actor=PIN, complete=all(row['terminal'] for row in results), jobs=results,
                **{k: sum(row[k] for row in results) for k in replay.FIELDS})


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    print(json.dumps(verify(cli.parse_args().attempt), allow_nan=False), flush=True)
