"""E1457. Replay archived neural choices locally, with one verifier snapshot at a time."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tarfile


def pinned(data, expected):
    if sha256(data).hexdigest() != expected:
        raise ValueError('Unexpected Ascent fixture')
    return json.loads(data)


def fixture():
    root = Path('.neural/verify-e1401')
    work = 'fac8e9cb2f0ef359e5092469547e3849bb2ffb4e5ebad801d91bc4b8874019ae'
    spec = pinned((root/'work.json').read_bytes(), work)
    cuts = pinned((root/'cuts.json').read_bytes(), '08db6b7f54b0414dd01b27fdeea6e03f9e5a0d1b2fa7a76af225d2db4325415f')
    archive, = Path('.neural/cloud-ascent-e1268').glob('attempt-*/ascent-a.tar.gz')
    wanted = {
        '.json': work,
        '.choices.json': '46bb3f87182aa41afec84e1613151fcffa8097c60d90e9d8c7d3b51af96fd70e',
        '.audit.json': '6cf4e786661c3e52397875fde8e71ea2cfef19d8bffcd3b2710f69e7c96e5307',
    }
    files = {}
    with tarfile.open(archive, 'r|gz') as source:
        for entry in source:
            suffix = entry.name.removeprefix('.neural/ascent-a/lane0/0000')
            if suffix == entry.name or suffix not in wanted:
                continue
            if not entry.isfile() or entry.size > 2_000_000 or suffix in files:
                raise ValueError('Invalid archive member')
            files[suffix] = pinned(source.extractfile(entry).read(), wanted[suffix])
            if files.keys() == wanted.keys():
                break
    if files.keys() != wanted.keys() or files['.json'] != spec:
        raise ValueError('Incomplete or unrelated Ascent schedule')
    return dict(spec=spec, cuts=cuts, ordinary=files['.choices.json'], checked=files['.audit.json']['checked'])


if __name__ == '__main__':
    server = Path(__file__).resolve().parent/'offline/fork_saved.ts'
    run = subprocess.run(['bun', str(server)], input=json.dumps(fixture()).encode(), stdout=subprocess.PIPE, check=True)
    result = json.loads(run.stdout)
    if (result['games'], result['matched'], result['rejected']) != (432, 420, [2, 97, 113, 399]):
        raise ValueError('Unexpected opening coverage')
    print(json.dumps(result))
