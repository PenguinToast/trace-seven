"""Clear stale Cargo debug caches from isolated simulator experiments.

Dry run by default. Keep top-level simulator executables, release profiles,
sources, cloud queues and every training artifact. Use between local builds.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import stat
import time


ROOT = Path(__file__).resolve().parents[2] / '.neural'
TAG = b'Signature: 8a477f597d28d172789f06886806bc55'
CACHES = {'.fingerprint', 'build', 'deps', 'incremental'}
LOOSE = {'trace7_sim.pdb', 'libtrace7_sim.rlib'}
SUFFIXES = {'', '.o', '.rmeta', '.rlib', '.lock', '.bin', '.pdb', '.exe',
            '.dll', '.exp', '.lib', '.d', '.json', '.timestamp', '.rs'}


def plain(path, *, directory=False):
    info = path.lstat()
    return (not getattr(info, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
            and (stat.S_ISDIR if directory else stat.S_ISREG)(info.st_mode))


def explore(root):
    for folder, dirs, _ in os.walk(root):
        parent = Path(folder)
        dirs[:] = [d for d in dirs if not d.startswith('cloud-') and d not in ('release', '.git', 'node_modules')
                   and plain(parent / d, directory=True)]
        if 'debug' not in dirs:
            continue
        dirs.remove('debug')
        tag = parent / 'CACHEDIR.TAG'
        if (tag.exists() and plain(tag) and tag.read_bytes().startswith(TAG)
                and (parent / '.rustc_info.json').is_file()
                and (parent / 'debug' / '.cargo-lock').is_file()):
            yield parent / 'debug'


def plan(root, folder, cutoff):
    """Conservatively skip an entire profile on unrecognized content or recent writes."""
    if (folder.resolve(strict=True) != folder or not folder.is_relative_to(root)
            or folder.stat().st_mtime > cutoff):
        return
    fingerprints = folder / '.fingerprint'
    if not fingerprints.exists() or not plain(fingerprints, directory=True) or not any(
            fingerprints.glob('trace7-sim-*')):
        return
    entries = []
    for parent, dirs, files in os.walk(folder):
        top = Path(parent)
        if top == folder:
            dirs[:] = [d for d in dirs if d in CACHES]
        for name in dirs:
            path = top / name
            if not plain(path, directory=True) or path.stat().st_mtime > cutoff:
                return
        for name in files:
            path = top / name
            if not plain(path) or path.stat().st_mtime > cutoff:
                return
            if top == folder and name not in LOOSE:
                continue
            if path.suffix not in SUFFIXES or (path.suffix == '.rs' and 'out' not in path.relative_to(folder).parts):
                return
            entries.append((path, path.stat()))
    if entries:
        return entries


def prune(root, hours, apply=False):
    if not plain(root, directory=True) or root.resolve(strict=True) != root or root.name != '.neural':
        raise ValueError('Expected the local research directory')
    if not hours >= .5:
        raise ValueError('Keep at least 30 minutes of recent build output')
    cutoff = time.time() - 3600 * hours
    before = shutil.disk_usage(root).free
    count, size, kinds = 0, 0, Counter()
    for folder in explore(root):
        items = plan(root, folder, cutoff)
        if not items:
            continue
        if apply:
            for path, info in items:
                current = path.lstat()
                if (not os.path.samestat(info, current) or current.st_mtime_ns != info.st_mtime_ns
                        or current.st_size != info.st_size or path.resolve(strict=True) != path):
                    raise RuntimeError('Build changed during cleanup')
                path.unlink()
        count += 1
        for path, info in items:
            kinds[path.relative_to(folder).parts[0]] += info.st_size
            size += info.st_size
    return dict(applied=apply, profiles=count, logical_bytes=size, by_kind=dict(kinds),
                free_before=before, free_after=shutil.disk_usage(root).free)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--hours', type=float, default=1.)
    parser.add_argument('--apply', action='store_true')
    args = parser.parse_args()
    print(json.dumps(prune(ROOT, args.hours, args.apply)))
