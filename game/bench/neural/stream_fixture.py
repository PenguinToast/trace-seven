"""E573. Prepare a local fixed-work stream experiment from the sealed E470 inputs.

Only the neural worker sources, printed data, one teacher-free parent and
four fully audited E428 rollouts are required. No model has to be loaded.
"""
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import tarfile


PACKAGE = Path('.neural/cloud-integrated-e470/inputs.tar.gz')
SOURCE = '.neural/bounded-ab-source/'
WEIGHTS = '.neural/study/integrated-e470/scratch.pt'
ARCHIVE = Path('.neural/replay-e453c')
INPUTS = '7d784f774d4dfa8d300317c02ea85624b7d79749d58cedf799d392e2b394be43'
PARENT = '5bf66678dd7cb15d7ea410abc8376f41cb47396deba8b77e3b4d7a2d71b9667c'
# First round. Each tuple binds the RNG seed, approved training marker
# and digest of the original 401 CUDA parameter and optimizer stores.
PINS = {
    'a0': (601, 'b4d63b52b2c87fb0cef1fbd5f2b90e526c8b5c174d10612d88edb3cf668ed3f5',
           'df4c8cb1399a6db6a070767795d241c1043d586e7d76b8665ab825aa450f2510'),
    'a1': (607, '3b07d076b1c28fa1c98f383087d7a585232acbd0a1135bf3a2400e62da09d297',
           '46a4563aaf61c21af8368c812a350b76e05dc0e3cf88ea6732e793755d3d72d2'),
    'b0': (613, '36df86b554134e143a051da96fa10cc8faba4d063810dd8abdc951b6ddb31fda',
           '2b0e1aafe2f1a3013b60f8c34727f5efae013616eda4549589552748750eaa55'),
    'b1': (617, 'ae1c613c73b827b3699bb6c0f53b6e3d7854b0dbf21927809bb98c5a1d645f1e',
           'c24d98fa6c15a8370ac34d8e123ed38497ba4c9675fb84cb17ef52244d03fd00'),
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def checked(path, pin):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size < 64 << 20,
            'Invalid replay input')
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == pin, 'Changed '+path.name)
    return raw


def tape(folder, tag, dest=None):
    seed, pin, _ = PINS[tag]
    stem = tag+'-0000'
    receipt = checked(folder/(stem+'.ready.json'), pin)
    marker = json.loads(receipt)
    log = marker['log']
    require(marker['identity']['initial'] == PARENT and log[-4]['teacher_free'] is True
            and log[-4]['iteration'] == 0 and log[0]['verified'] == 432
            and not log[0]['replayed'] and not log[0]['disputed'], 'Wrong E428 parent or recovery')
    for ext in ('.ready.json', '.json', '.choices.json', '.audit.json'):
        raw = receipt if ext == '.ready.json' else checked(folder/(stem+ext), marker['files'][ext])
        if dest is not None:
            with (dest/(stem+ext)).open('xb') as sink:
                sink.write(raw)
    return folder/(stem+'.json'), seed, marker


def prepare(folder):
    """Require a fresh directory. Write only enumerated regular archive members."""
    folder.mkdir()
    with PACKAGE.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == INPUTS, 'Changed E470 archive')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as archive:
            for member in archive:
                name = member.name
                if name == WEIGHTS:
                    relative = 'scratch.pt'
                elif name.startswith(SOURCE) and re.fullmatch(
                        r'data/cards\.json|bench/neural/\w+\.py', name[len(SOURCE):]):
                    relative = name[len(SOURCE):]
                else:
                    continue
                require(member.isfile() and 0 < member.size < 64 << 20, 'Wrong frozen source')
                path = folder/relative
                path.parent.mkdir(exist_ok=True, parents=True)
                with path.open('xb') as out:
                    out.write(archive.extractfile(member).read())
    checked(folder/'scratch.pt', PARENT)
    for tag in PINS:
        tape(ARCHIVE, tag, folder)
    return folder/'bench/neural'


TREE = '1788a7e5863ec3a74ceecfb4d98ae8502c5feca42c6ffe5b94d6bcbb30632d6e'


def stage(compact, folder):
    """Copy the 153 exact E470/E428 inputs before any worker imports.

    Transfer just the result of prepare() to the remote package. Never put
    a user-supplied folder on the interpreter's import path.
    """
    items = {}
    remaining = 16_817_912
    for path in compact.rglob('*'):
        name = path.relative_to(compact).as_posix()
        require(not path.is_symlink(), 'Unexpected link')
        if path.is_dir():
            require(name in ('bench', 'bench/neural', 'data'), 'Extra directory')
            continue
        require(path.is_file() and re.fullmatch(
                r'(?:bench/neural/\w+\.py|scratch\.pt|data/cards\.json|[ab][01]-0000(?:\.\w+)?\.json)', name)
                and path.stat().st_size <= remaining and len(items) < 153, 'Extra input')
        items[name] = path.read_bytes()
        remaining -= len(items[name])
    hashes = {k: sha256(v).hexdigest() for k, v in items.items()}
    require(sha256(json.dumps(hashes, sort_keys=True).encode()).hexdigest() == TREE,
            'Changed compact E573 inputs')
    folder.mkdir()
    for k, data in items.items():
        dst = folder/k
        dst.parent.mkdir(parents=True, exist_ok=True)
        with dst.open('xb') as sink:
            sink.write(data)


if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    print(prepare(parser.parse_args().output))
