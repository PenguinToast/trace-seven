"""E1189. Check a response upload before publishing an R2 recovery receipt.

Run with operator Torch on CPU. The plan is the operator's local inputs.tar.gz.
Export only the checked history and tip into a new directory, never worker paths.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
from response_plan import ACTIVE, ROUNDS, digest, parents, require
import snapshot_delta as tar


LIMIT = 256 << 20
PAIRS = {f'response-{o}-{r}': (o, r) for o, rivals in ACTIVE.items() for r in rivals}


def inputs(archive, root):
    """Ignore the executable and all other training inputs on the operator."""
    from response_trial import STUDY
    prefix = '.neural/study/response/'
    wanted = {prefix+k: k for k in ('origins.json', 'schedule.json', 'a0.json', 'b1.json')}
    seen = set()
    with tarfile.open(regular(archive), 'r|gz') as package:
        for item in package:
            if item.name not in wanted:
                continue
            require(item.name not in seen and item.type in (tarfile.REGTYPE, tarfile.AREGTYPE)
                    and not item.issparse() and not item.linkname and 0 < item.size <= 64 << 20,
                    'Invalid response plan member')
            seen.add(item.name)
            with (root/wanted[item.name]).open('xb') as out:
                tar._copy(package.extractfile(item), item.size, out.write)
    require(seen == set(wanted), 'Incomplete response plan')
    raw = (root/'schedule.json').read_bytes()
    require(digest(raw) == STUDY, 'Changed response schedule')
    schedule = json.loads(raw)
    parents(root)
    for origin in ACTIVE:
        require(digest((root/(origin+'.json')).read_bytes()) == schedule['pins'][origin]['full'],
                'Changed response registrations')
    return schedule


def history(archive, name, count, folder):
    """One committed prefix. No stale weights, future records or extra paths."""
    require(name in PAIRS and type(count) is int and 1 <= count <= ROUNDS, 'Unexpected response prefix')
    members = [f'{i:04d}{suffix}' for i in range(count)
               for suffix in ('.json', '.response.json', '.choices.json', '.audit.json')]
    members.append(f'{count-1:04d}.pt')
    paths = {f'.neural/{name}/{k}': folder/k for k in members}
    paths[f'reports/{name}.log'] = None
    require(0 < regular(archive).stat().st_size <= LIMIT, 'Oversized response archive')
    with tar._input(archive) as stream:
        while (block := tar._read(stream, tar._BLOCK)) != tar._ZERO:
            item, _ = tar._header(stream, block)
            require(item.name in paths and stream.tell()+item.size <= LIMIT,
                    'Unexpected, duplicate or oversized response member')
            destination = paths.pop(item.name)
            if destination is None:
                tar._copy(stream, item.size)
            else:
                require(item.size > 0, 'Empty response receipt or weights')
                with destination.open('xb') as out:
                    tar._copy(stream, item.size, out.write)
            require(not any(tar._read(stream, -item.size % tar._BLOCK)), 'Nonzero response padding')
        tail = stream.read(tarfile.RECORDSIZE + tar._BLOCK + 1)
        require(not paths and tar._BLOCK <= len(tail) <= tarfile.RECORDSIZE + tar._BLOCK
                and len(tail) % tar._BLOCK == 0 and not any(tail) and stream.tell() <= LIMIT,
                'Incomplete or trailing response data')


def restore(archive, plan_inputs, name, count, kind, destination=None):
    from response_results import verify_prefix
    require(name in PAIRS and kind in ('complete', 'partial') and type(count) is int
            and 1 <= count <= ROUNDS and (kind == 'partial' or count == ROUNDS),
            'Wrong response assignment, count or completion state')
    if destination is not None:
        destination = destination.absolute()
        require(destination.parent.resolve(strict=True) == destination.parent and not os.path.lexists(destination),
                'Expected a fresh response destination')
    with TemporaryDirectory(dir=destination.parent if destination is not None else None) as tmp:
        root = Path(tmp).resolve(strict=True)
        folder = root/'history'
        folder.mkdir()
        history(archive, name, count, folder)
        schedule = inputs(plan_inputs, root)
        checked = verify_prefix(root, schedule, *PAIRS[name], folder, count)
        pin = digest((folder/f'{count-1:04d}.response.json').read_bytes())
        if destination is not None:
            require(not os.path.lexists(destination), 'Response destination appeared during verification')
            folder.rename(destination)
        return dict(checked, name=name, count=count, terminal=kind == 'complete', marker_sha256=pin)


if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('archive', type=Path)
    cli.add_argument('plan_inputs', type=Path)
    cli.add_argument('name', choices=PAIRS)
    cli.add_argument('count', type=int)
    cli.add_argument('kind', choices=('complete', 'partial'))
    cli.add_argument('--destination', type=Path)
    print(json.dumps(restore(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
