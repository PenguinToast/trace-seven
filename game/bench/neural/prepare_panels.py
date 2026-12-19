"""Prepare fresh, isolated E449 serial and paired evaluation workspaces.

From game/ use python -IB bench/neural/prepare_panels.py to rehearse in a
temporary directory, or add --keep to create .neural/panel-replay-e474.
No model deserialization, training, controller claim or GPU execution.
"""
import argparse
from hashlib import file_digest
import json
from pathlib import Path
import re
import shutil
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from index_replicates import fingerprint
import paired_panels as panels
from paired_panels import require
from segment_plan import members, read_plan
import window_plan


SOURCE = window_plan.TARGET
DEST = Path('.neural/panel-replay-e474')
TERMINALS = {'window-a': '7728908430f0a269ebe82cb68037735efb06ca19e9015dcd96ec5646f0e65361',
             'window-b': 'af10f16e45204fa516b2e9c4e96998ae162732f91b6d9e43829a1c7d48b3a620'}


def historical(root, job):
    """Select only expected filenames. The archive never controls the extraction path."""
    path, = SOURCE.glob('attempt-*/'+job+'.tar.gz')
    prefix = '.neural/'+job+'/'
    cache = '.neural/'+job+'-controls/dev/'
    keep = {*panels.PATHS.values(), *(f'{k}/{r}.{x}' for k in panels.PATHS
                                    for r in panels.RIVALS for x in ('log', 'jsonl'))}
    require(path.resolve(strict=True) == path.absolute(), 'Expected a regular archive path')
    with path.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == TERMINALS[job], 'Changed E449 terminal')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as archive:
            for entry in archive:
                key = entry.name
                if key.startswith(prefix) and key[len(prefix):] in keep:
                    keep.remove(key[len(prefix):])
                elif not (key.startswith(cache) and re.fullmatch(r'[a-f0-9]{64}[.]json', key[len(cache):])):
                    continue
                require(entry.isreg() and not entry.issparse() and 0 < entry.size < 64 << 20,
                        'Invalid replay member')
                target = root/key
                target.parent.mkdir(parents=True, exist_ok=True)
                with target.open('xb') as out:
                    shutil.copyfileobj(archive.extractfile(entry), out)
    require(not keep, 'Missing E449 replay evidence')
    old = root/prefix
    proof = panels.verify_folder(old)
    return old, proof['rows']


def prepare(folder, old):
    plan, groups, files = read_plan(SOURCE)
    require(fingerprint([plan, groups, files]) == window_plan.PLAN, 'Wrong E449 plan')
    source = panels.SOURCE.as_posix()+'/'
    take = {k for k in files if k.startswith(source)} | {panels.PAST.as_posix(), 'bun'}
    require(take <= files.keys(), 'Missing frozen inputs')
    members(SOURCE, plan, files, overlay=old, replace=files.keys()-take)
    folder.mkdir()
    shutil.copyfile(old/'bun', folder/'bun')
    (folder/'bun').chmod(0o755)
    shutil.copyfile(HERE/'paired_panels.py', folder/'paired_panels.py')
    jobs = {job: historical(old, job) for job in TERMINALS}
    # Each mode uses fresh directories. Both devices see the same immutable
    # source within one mode and have different output and cache names.
    for mode in ('serial', 'paired'):
        base = folder/mode
        shutil.copytree(old/panels.SOURCE, base/panels.SOURCE)
        (base/panels.PAST).parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(old/panels.PAST, base/panels.PAST)
        for job, (weights, _) in jobs.items():
            root = base/'.neural'/job
            for relative in panels.PATHS.values():
                dest = root/relative
                dest.parent.mkdir(exist_ok=True, parents=True)
                shutil.copyfile(weights/relative, dest)
            require(tuple(panels.file_hash(root/k) for k in panels.PATHS.values()) == panels.WEIGHTS[job],
                    'Changed replay weights')
        require(all(panels.file_hash(base/k) == files[k] for k in take-{'bun'}), 'Changed replay input')
    require(panels.file_hash(folder/'bun') == files['bun'], 'Changed runtime')
    return dict(bun=files['bun'], adapter=panels.file_hash(folder/'paired_panels.py'),
                rows={k: value[1] for k, value in jobs.items()})


def main(keep):
    require(Path.cwd() == HERE.parents[1] and SOURCE.resolve() == Path.cwd()/SOURCE
            and DEST.resolve() == Path.cwd()/DEST, 'Expected game/ and local folders')
    if keep:
        require(not DEST.exists(), 'Output directory already exists')
    with tempfile.TemporaryDirectory(dir=DEST.parent.resolve()) as temp:
        staged = Path(temp)/'replay'
        pins = prepare(staged, Path(temp)/'original')
        if keep:
            staged.rename(DEST)
        return pins


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--keep', action='store_true')
    print(json.dumps(main(parser.parse_args().keep)))
