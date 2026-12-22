"""E1447. Replay the remaining accepted games once each planning wave closes.

Run fork_actor_finish.py from operator game/ under Ubuntu for a read-only
preflight. --follow waits for each final report then uses E1413's incremental
actor replay. This is an additional check on the next actor, independent of
the mandatory TypeScript checks before training. It cannot admit training.
"""
import argparse
import json
import os
from pathlib import Path
import sys
from time import sleep

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import digest, regular, require
import fork_actor_check as actor


ROOT = Path('.neural/replay-e1413')


def targets():
    require(ROOT.resolve(strict=True) == ROOT.absolute(), 'Wrong proof directory')
    binary, pin, _ = actor.traverse_replay.FIXED
    actor.replay.pinned(regular(binary), pin)
    paths = []
    for wave, group in enumerate(actor.fork_plan.GROUPS):
        folder, = actor.fork_plan.TARGETS[wave].absolute().glob('attempt-*')
        require(folder.resolve(strict=True) == folder and
                digest(regular(folder/'selection.json')) == actor.SELECTION[wave],
                'Unexpected planning selection')
        paths.append(folder/(group+'.verified.json'))
    return paths


def compare(wave, terminal, result):
    require(wave in (0, 1) and result['wave'] == wave and result['complete'] is True
            and result['actor'] == actor.traverse_replay.FIXED[1]
            and result['games'] == terminal['games'] == 414720
            and len(result['jobs']) == len(terminal['devices']) == 2, 'Incomplete planning wave')
    for name, job, source in zip(('traverse-a', 'traverse-b'), result['jobs'], terminal['devices'], strict=True):
        require(job['job'] == source['job'] == name and job['terminal'] is True
                and job['archive'] == source['archive'] and job['updates'] == 480
                and job['games'] == source['games'] == 207360 and job['full_catalog'] is True
                and job['recovered'] == source['replays'], 'Different terminal job')


def follow():
    os.nice(10)
    with _claim(ROOT):
        for wave, path in enumerate(targets()):
            print('Waiting for', path.name, flush=True)
            while not path.is_file():
                sleep(30)
            require(targets()[wave] == path, 'Changed planning attempts')
            before = regular(path).read_bytes()
            result = actor.check(wave)
            compare(wave, json.loads(before), result)
            require(regular(path).read_bytes() == before, 'Changed terminal during replay')
            print(json.dumps(result, sort_keys=True, allow_nan=False), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--follow', action='store_true')
    if cli.parse_args().follow:
        follow()
    else:
        for report in targets():
            print(report.name, report.is_file())
