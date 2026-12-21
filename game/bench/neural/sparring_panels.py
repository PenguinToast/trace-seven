"""Follow E1189 then E1205 from the trusted operator using CPU only.

The two immutable selections must already exist. Read completed, verified
local publications. Never touch lease state or start remote work.
"""
from argparse import ArgumentParser
import json
import os
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from async_snapshot import _claim
from checkpoint_window import regular
import mixed_field
import mixed_grid
import response_controls as controls
import response_deploy
import response_field
from response_plan import ACTIVE, ROUNDS, canonical, digest, require


STUDIES = {
    'response': (response_deploy, '51693796cde1a49dff23ea32ee95437725d08191cb94ec2890321ecfe9ee7c40'),
    'mixed': (mixed_field.plan, '9fa025dd3a8d78e0a04fc997bbdfa495946ec872cb33a42c3e2bfce5e532a8ad'),
}


def setup():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Hide CUDA for local evaluation')
    controls.reference()
    raw = regular(controls.ROOT/'controls.json').read_bytes()
    require(digest(raw) == mixed_grid.CONTROLS, 'Changed E1187 controls')
    old = json.loads(raw)
    for name in ACTIVE:
        require(old[name]['spec'] == controls.inputs(name), 'Wrong original policies or runtime')
        for key, pin in old[name]['cells'].items():
            record = response_field.grid._read(controls.ROOT/name/(key+'.json'), pin)
            response_field.grid._cell(old[name]['spec'], tuple(key.split('-vs-')), record)
    attempts = {}
    for group, (plan, pin) in STUDIES.items():
        attempt, = plan.TARGET.absolute().glob('attempt-*')
        require(digest(regular(attempt/'selection.json').read_bytes()) == pin, 'Wrong deployment')
        attempts[group] = attempt
    return attempts


def receipt(group, attempt):
    plan, pin = STUDIES[group]
    require(attempt.parent == plan.TARGET.absolute() and
            digest(regular(attempt/'selection.json').read_bytes()) == pin, 'Changed deployment')
    raw = regular(attempt/(group+'.verified.json')).read_bytes()
    proof = json.loads(raw)
    jobs = {j['name'] for j in plan.jobs()}
    require(proof['plan'] == plan.LAUNCH and proof['controls'] == mixed_grid.CONTROLS and
            proof['games'] == 4*ROUNDS*432 and set(proof['learners']) == jobs and len(jobs) == 4,
            'Incomplete deployment')
    for name, item in proof['learners'].items():
        require(item['name'] == name and item['count'] == ROUNDS and item['terminal'] is True and
                digest(regular(attempt/(name+'.tar.gz')).read_bytes()) == item['archive'],
                'Invalid final archive')
    return digest(raw)


def follow(attempts):
    parent = mixed_field.ROOT
    require(parent.resolve() == parent.absolute(), 'Linked output')
    parent.mkdir(exist_ok=True)
    with _claim(parent):
        original = None
        for group, attempt in attempts.items():
            print('Waiting for verified', group, flush=True)
            while not (attempt/(group+'.verified.json')).exists():
                time.sleep(30)
            pin = receipt(group, attempt)
            if group == 'response':
                result = response_field.from_archive(attempt, mixed_grid.CONTROLS)
                original = result['manifest_sha256']
                require(original == digest(regular(controls.ROOT/'grid.json').read_bytes()), 'Changed original')
            else:
                result = mixed_field.from_archive(attempt, original)
                require(result['original']['manifest_sha256'] == original, 'Different pairing')
            require(receipt(group, attempt) == pin, 'Deployment changed during play')
            output = dict(publication=pin, result=result)
            controls.fixed_file(parent/(group+'-score.json'), output)
            print('Verified', group, result['manifest_sha256'], digest(canonical(output)), flush=True)


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('--follow', action='store_true', help='Wait and play after each verified training report')
    options = parser.parse_args()
    selected = setup()
    print('Verified fixed opening controls and both selections', flush=True)
    if options.follow:
        follow(selected)
