"""E1413. Replay new planning policies on the E1392 Linux candidate actor.

Run from the operator game/ directory on Linux with a wave number.
Read only published ordinary games, never the auxiliary lines. A partial
report is not evidence for an entire wave. Rerunning checks each original
marker and launches Rust only for previously unseen receipts.
"""
import argparse
import json
from pathlib import Path
import sys
from time import sleep
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as replay
from async_snapshot import _claim
from checkpoint_window import digest, regular, require
import fork_plan
import traverse_replay


SELECTION = ('992be366bc8e5d571777909dc60fdb752ebee02cfb1dc586b77f44d3a95ff2db',
             'd7bb3f726e6bb3403a660876cbd99fe7abb9e56981a9ac3b93aff5b7ffbe5b9a')


def check(wave):
    binary, pin, _ = traverse_replay.FIXED
    reader = fork_plan.readers(wave)
    plan = reader.plan
    attempt, = plan.TARGET.absolute().glob('attempt-*')
    require(binary.resolve(strict=True) == binary.absolute() and attempt.resolve(strict=True) == attempt,
            'Unexpected replay path')
    selection = regular(attempt/'selection.json')
    deploy = json.loads(regular(attempt/'deployed.json').read_bytes())
    require(digest(selection) == SELECTION[wave] and deploy['key'] == plan.LAUNCH
            and deploy['attempt'] == attempt.name, 'Changed planning deployment')
    replay.pinned(binary, pin)
    jobs, course, scripts = reader.inputs(attempt)
    require(tuple(j['name'] for j in jobs) == tuple(plan.SEEDS), 'Wrong planning devices')
    source = SimpleNamespace(_review=reader.review, worker=reader.worker)
    proofs = Path('.neural/replay-e1413')/f'wave{wave}'
    proofs.mkdir(parents=True, exist_ok=True)
    require(proofs.resolve() == proofs.absolute(), 'Unexpected receipt directory')
    results = []
    with _claim(proofs):
        for job in jobs:
            # Do not rerun the already checked device when the other
            # publication changes under the reader.
            for delay in (0, 10, 30, 60):
                if delay:
                    sleep(delay)
                try:
                    row = replay.verify_job(attempt, job, binary, pin, proofs, plan=plan,
                                            circuit=(source, course, scripts))
                    break
                except ValueError as exc:
                    if delay == 60 or str(exc) not in ('Unpublished snapshot', 'Snapshot changed while reading'):
                        raise
            require(row['full_catalog'] and row['verifier'] == replay.identity(pin)
                    and (not row['terminal'] or row['updates'] == 2*plan.ROUNDS),
                    'Wrong print coverage, verifier or endpoint')
            print(json.dumps(row), flush=True)
            results.append(row)
        replay.pinned(binary, pin)
        return dict(wave=wave, actor=pin, complete=all(r['terminal'] for r in results), jobs=results,
                    **{k: sum(r[k] for r in results) for k in replay.FIELDS})


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('wave', type=int, choices=(0, 1))
    print(json.dumps(check(cli.parse_args().wave), allow_nan=False), flush=True)
