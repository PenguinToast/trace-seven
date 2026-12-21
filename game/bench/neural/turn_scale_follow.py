"""Follow E1201 locally, after each full development panel has been published.

No cloud access, lease changes or optimizer steps. Check each observer
against the corresponding training archive before reading its weights.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
import circuit_panels as panels
from checkpoint_window import regular, require
from peer_follow import save
from turn_scale import START, run
from turn_scale_score import report


SELECTED = '6e591f7c83acf300d49f79328ae99c4ac2b0fd4f16ef30141aa2c1c98e7a8441'
BASE = dict(a='5920b9f1f5ce7236a12a77af7f32a7860cf71b5f06fac758b1173e6359ed4975',
            b='aa0b43c58274eb1beead7e0b8398e1a8f99edffbecfc272628bb433fefa162bc')


def check(field, attempt, age):
    require(age in (0, 120, 240) and attempt.parent == field.plan.TARGET.absolute()
            and attempt.resolve(strict=True) == attempt
            and sha256(regular(attempt/'selection.json').read_bytes()).hexdigest() == SELECTED,
            'Wrong Grow course')
    directory = field.root.parent
    for g, expected in BASE.items():
        raw = regular(directory/f'turn-scale-e1209-0-{g}').read_bytes()
        require(sha256(raw).hexdigest() == expected, 'Wrong starting replay')
    raw = regular(field.root/f'through-{age}.json').read_bytes()
    pin = sha256(raw).hexdigest()
    require(age or pin == START, 'Changed development baseline')
    data = json.loads(raw)
    require(data['reference'] == field.reference() and data['linux_reference'] == field.plan.REFERENCE,
            'Changed reference')
    points, _ = panels.weights(attempt, age, field)
    for (job, lane, when), (_, digest) in points.items():
        require(data['panels'][job][f'{lane}-{when}']['sha'] == digest, 'Unverified observer')
    return pin


def follow(attempt):
    require(os.getenv('CUDA_VISIBLE_DEVICES') == '-1', 'CPU only')
    field = panels.study(grow=True)
    directory = field.root.parent
    lock = directory/'turn-scale-e1209'
    lock.mkdir(exist_ok=True)
    require(lock.absolute() == lock.resolve(strict=True), 'Unexpected output directory')
    with _claim(lock):
        for age in (0, 120, 240):
            print('Waiting for Grow panel', age, flush=True)
            target = field.root/f'through-{age}.json'
            while not target.exists():
                time.sleep(30)
            pin = check(field, attempt, age)
            for grid in BASE:
                output = directory/f'turn-scale-e1209-{age}-{grid}'
                if not output.exists():
                    run(grid, age, pin, output)
            print('Verified observer inputs', age, pin, flush=True)
            while not all((directory/f'turn-actual-e1206-{grid}/result-3.json').exists() for grid in BASE):
                time.sleep(30)
            value = report(directory, age, pin)
            path = lock/f'through-{age}.json'
            if not path.exists():
                save(path, value, exclusive=True)
            require(json.loads(regular(path).read_bytes()) == value, 'Changed scale comparison')
            print('Scored Grow observer', age, sha256(path.read_bytes()).hexdigest(), flush=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    follow(cli.parse_args().attempt.resolve(strict=True))
