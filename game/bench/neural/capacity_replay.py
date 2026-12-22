"""E1422. Check the expanded capacity manifest against both TS execution modes.

From operator game/ run capacity_replay.py EXE with CUDA hidden and Bun
1.4.4 on PATH. Use the separate cargo --features catalog-probe target.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import income_replay as prior
from checkpoint_window import require
from catalog_revision import EXPECTED, HERE, NEW, stage

CAPACITY = '7d8f1690a1316d9c26d9e83e93a82ee1bcbba05f943bd71fa1add6db4d871542'
DECKS = '62ad82c7112c331f22324162af422d02ee9e80e24c01cbdaa40d264f063ef191'
SUSPENSION = '72b86285ddf9365d34a40c0b8c71157f60d7adf3128226a670275780922bf38a'
FIXTURE = 'e31efc5dfa99d044c655a36678b41d242858bd6bac9c4d6791979f37cfbd0253'


def tables(bun, game, path):
    files = prior.replay.tables(bun, game, path, False, True)
    for script, pin in [('income_scope', prior.INCOME), ('income_order', prior.CONDITIONAL),
                        ('income_draw', prior.DRAW), ('capacity', CAPACITY)]:
        raw = subprocess.check_output([bun, '--no-install', '--no-env-file',
                                       HERE/'offline'/f'{script}.ts', game, '--catalog'], timeout=180).strip()
        require(sha256(raw).hexdigest() == pin, 'Changed registry ' + script)
        files.append(path/f'{script}.json')
        files[-1].write_bytes(raw)
    return files


def run(exe):
    bun = shutil.which('bun')
    require(bun and subprocess.check_output([bun, '--version']).strip() == b'1.4.4', 'Unexpected runtime')
    base = [bun, '--no-install', '--no-env-file']
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        game = path/NEW
        require(stage(game, NEW) == EXPECTED[NEW], 'Different game archive')
        files = tables(bun, game, path)

        def oracle(*args):
            return subprocess.check_output([*base, HERE/'offline/capacity.ts', game, *args], timeout=180).strip()

        suspended = oracle('--suspension')
        require(sha256(suspended).hexdigest() == SUSPENSION, 'Different identity suspension traces')
        branches = prior.scripted(exe, path, json.loads(suspended), files, 2)

        fixture, decks = oracle('--tapes'), oracle('--decks')
        require(sha256(fixture).hexdigest() == FIXTURE and sha256(decks).hexdigest() == DECKS,
                'Different capacity fixtures')
        data, spec = json.loads(fixture), json.loads(decks)
        require(data['workload'] == spec and spec['games'] == 12, 'Different registrations')
        (path/'seeds.json').write_text(json.dumps(data['seeds']))
        for threads in (1, 4):
            prior.replay.replay(exe, path, data, threads, spec['games'], files)
        playing = prior.ordinary(exe, path, spec, files, base, game, oracle, 'capacity-e1422')

        raw = files[-1].read_bytes()
        changed = raw.replace(b'"mu":2', b'"mu":1', 1)
        require(changed != raw, 'Missing MU modifier')
        files[-1].write_bytes(changed)
        refusal = subprocess.run([exe, 'catalog-replay', path/'workload.json', path/'seeds.json', *files],
                                 input=b'', capture_output=True, timeout=10)
        require(refusal.returncode and not refusal.stdout and b'Unverified capacity registry' in refusal.stderr,
                'Changed memory allowance accepted')
        return dict(revision=NEW, suspension=branches, scripted=prior.result(data['checked']), ordinary=playing)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    print(json.dumps(run(cli.parse_args().exe.resolve(strict=True)), sort_keys=True))
