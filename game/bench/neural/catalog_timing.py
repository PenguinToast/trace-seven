"""E1470. Measure timing-12 compatibility on both matched populations.

Run catalog_timing.py from the operator game/ with Bun 1.4.4 and no CUDA.
Results are independent of subsequent training and cached by full input hash.
"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_rivals as study
from catalog_rivals import _bind, _claim, field, game, regular, require

AFTER = '7ae73f0e1f21e03f19bb518222091f7965f548ab'
ROSTER = (674, 'f882e1bb59dcccee8fe3dfb28ac109ff988eff5f186ab37202fadefe8c57633f')
OUTPUT = Path('.neural/catalog-timing-e1470')
PINS = {
    study.wide: ('22e7ecb6f0ce113cb8a205b61ea887751f698d533467be67a13918cbc00a0bec',
                 '5f6a94757b6e0013184c9a2d2539fa725c2ae5b7477ed99ee719dac8eb3f79c5'),
    study.classic: ('2acbfb3ec450b239aa17bdabec39615a3d416bffc53afc22bbd85f50fc8623cb',
                    'f1083a0806ccb788a7fb01d253e6c115464e6486dcfb633f9936ff29deb3adf7'),
}


def confirm(bun, evidence, roots, arm, i):
    path = arm.folder(i)
    tape = regular(path/'games.json')
    original = tape.read_bytes()
    data = json.loads(original)
    seal = json.loads(regular(path/'verified.json').read_bytes())
    receipt = seal['receipt']
    require(seal['sha256'] == PINS[arm][i] == sha256(regular(path/'child.pt').read_bytes()).hexdigest()
            and receipt['parent'] == study.wide.ORIGIN and receipt['teacher_free'] and receipt['round'] == i
            and receipt['revision'] == field.NEW and receipt['rules'] == field.EXPECTED[field.NEW][1]
            and receipt['tape'] == game.hash_json(data) and receipt['audit'] == game.hash_json(data['ends'])
            and len(data['pairs']) == len(data['choices']) == len(data['ends']) == 102, 'Invalid source')
    key = dict(evidence, tape=sha256(original).hexdigest(), checkpoint=seal['sha256'])
    destination = OUTPUT/(path.name+'.json')
    if destination.exists():
        stored = json.loads(regular(destination).read_bytes())
    else:
        raw = subprocess.check_output([bun, '--no-install', '--no-env-file', study.HERE/'offline/catalog_drift.ts',
                                       *roots, tape.absolute()], cwd=study.HERE.parents[2], timeout=1200)
        result = json.loads(raw)
        require(tape.read_bytes() == original, 'Changed source during comparison')
        stored = dict(key=key, result=result, digest=game.hash_json([key,result]))
    result = stored['result']
    # Track the observation disagreement independently of legal-key drift.
    # A pass here measures the known difference. It cannot certify equivalence.
    changed = [23] if arm is study.wide and i == 1 else []
    require(stored['key'] == key and game.hash_json([key,result]) == stored['digest']
            and result['games'] == 102 and result['same'] == [d for d in range(102) if d not in changed]
            and result['changed'] == changed and not result['winsChanged'] and result['steps'] == receipt['steps'],
            'Incomplete replay or unexpected observation, move or result')
    replacements = []
    for row in result['differences']:
        for d in row['changes']:
            require('stop' not in row and d['old'] == d['now'] and d['i'] == d['j']
                    and d['added'] == d['removed'] == [['ability','glenn_station']],
                    'Unclassified legal change')
            replacements.append(row['deal'])
    expected = ([72]*17 if i == 0 else [101]*11) if arm is study.wide else []
    require(replacements == expected, 'Unexpected legal-key changes')
    if not destination.exists():
        game.store(destination, stored)
    require(json.loads(regular(destination).read_bytes()) == stored, 'Changed cached report')
    return dict(tape=path.name, steps=result['steps'], menus=len(replacements), deals=sorted(set(replacements)),
                unchanged=len(result['same']), changed=changed,
                observations=receipt['steps']-receipt['skipped'], digest=stored['digest'])


def run():
    bun = shutil.which('bun')
    version = study.wide.software(bun)
    stage = _bind(field.stage, OLD=field.NEW, NEW=AFTER)
    require(OUTPUT.resolve() == OUTPUT.absolute(), 'Linked comparison')
    OUTPUT.mkdir(exist_ok=True)
    with _claim(OUTPUT), TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=4) as pool:
        roots = [Path(tmp).resolve()/r for r in (field.NEW, AFTER)]
        require([stage(p,p.name) for p in roots] == [field.EXPECTED[field.NEW], ROSTER], 'Wrong release')
        probe = study.HERE/'offline/catalog_hosted.ts'
        print(subprocess.check_output([bun, '--no-install', '--no-env-file', probe, roots[1]], timeout=90)
              .decode().strip(), flush=True)
        key = dict(engine=[field.NEW, AFTER], rules=[field.EXPECTED[field.NEW][1], ROSTER[1]],
                   runtime=version['bun'], code=version['sources'], reference=version['reference'],
                   comparison=sha256(regular(study.HERE/'offline/catalog_drift.ts').read_bytes()).hexdigest())
        tasks = [pool.submit(confirm, bun, key, roots, arm, i) for arm in PINS for i in (0,1)]
        for task in tasks:
            print(json.dumps(task.result(),sort_keys=True),flush=True)


if __name__ == '__main__':
    run()
