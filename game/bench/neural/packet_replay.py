"""E1493. Differential replay for printed damage and bioroid click breaks.

Run packet_replay.py EXE on the operator CPU with Bun 1.4.4 and the
offline cargo --features catalog-probe build. Discard generated tapes.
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
from capacity_replay import EXPECTED, HERE, NEW, prior, require, stage, tables

PACKETS = '39f52e3c0824558b7e2e6deebdabbe179070502eb41e01458939c66e6b6e2109'
DECKS = '87e2805a390cab961c516c6695a87f07ac210d754ef6bc6404ca80548975106f'
FIXTURE = 'b77b5a4ae808c3d04b5d4b4e6c060d82537f1eab5d7a53b5c2e10fbfdc92e1bf'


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
            return subprocess.check_output([*base, HERE/'offline/packet_ice.ts', game, *args], timeout=180).strip()

        raw = oracle('--catalog')
        require(sha256(raw).hexdigest() == PACKETS, 'Changed damage or click-break registry')
        files.append(path/'packet_ice.json')
        files[-1].write_bytes(raw)

        fixture, decks = oracle('--tapes'), oracle('--decks')
        require(sha256(fixture).hexdigest() == FIXTURE and sha256(decks).hexdigest() == DECKS,
                'Different packet fixtures')
        data, spec = json.loads(fixture), json.loads(decks)
        require(data['workload'] == spec and spec['games'] == 28, 'Different registrations')
        scripted = prior.scripted(exe, path, data, files, 28)
        playing = prior.ordinary(exe, path, spec, files, base, game, oracle, 'packet-e1493')

        changed = raw.replace(b'"click":true', b'"click":false', 1)
        require(changed != raw, 'Missing bioroid')
        files[-1].write_bytes(changed)
        refusal = subprocess.run([exe, 'catalog-replay', path/'workload.json', path/'seeds.json', *files],
                                 input=b'', capture_output=True, timeout=10)
        require(refusal.returncode and not refusal.stdout and b'Unverified packet registry' in refusal.stderr,
                'Changed click-break permission accepted')
        return dict(revision=NEW, scripted=scripted, ordinary=playing)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('exe', type=Path)
    print(json.dumps(run(cli.parse_args().exe.resolve(strict=True)), sort_keys=True))
