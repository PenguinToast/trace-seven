"""E1025. Verify or restore an old private source snapshot's translations.

Run with Python 3.12 -IB from the Windows operator game directory.
--list names eligible snapshot roots. --restore NAME writes missing
translations into existing historical folders and never replaces files.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import stat
from tempfile import TemporaryDirectory
import zipfile
import zlib


ARCHIVE = 'ae729cadd4b8c02479565f41b90075b1ede3e19cfa97c2bf69555ec9fdf961e5'
INDEX = '80e77f7a157951d0e5197aa8305d01cfbd356d1c2ad5e8dc82de3bc87d90cb62'
EXTENSIONS = (
    ('languages-e1135.index.zlib', 'fef8435154417f63d539e4ca736e74a8044737754749853aff589e286d96dc7d', 29, 4),
    ('languages-nested-e1135.index.zlib', '4aeb0bcb380b23e93f5d6a706820ad395f07f358315ad33419ab6ecdc07efff0', 16, 5),
)
LANGUAGES = {k+'.json' for k in 'ca de es fr it ja ko pl pt ru zh-Hans zh-Hant'.split()}


def check(ok, message):
    if not ok:
        raise ValueError(message)


def ordinary(root, path):
    check(path.is_relative_to(root) and path.resolve(strict=True) == path, 'Unexpected location')
    while True:
        check(not path.lstat().st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT, 'Unexpected link')
        if path == root:
            return
        path = path.parent


def read(root):
    path = root/'languages-e1025.zip'
    ordinary(root, path)
    with path.open('rb') as f:
        check(sha256(f.read()).hexdigest() == ARCHIVE, 'Different archive')
        f.seek(0)
        with zipfile.ZipFile(f) as archive:
            raw = archive.read('index.json')
            check(sha256(raw).hexdigest() == INDEX, 'Changed file map')
            items = {Path(k): v for k, v in json.loads(raw).items()}
            hashes = sorted({v[3] for v in items.values()})
            check(len(items) == 1572 and len(hashes) == 36 and
                  archive.namelist() == ['index.json']+hashes, 'Incomplete archive')
            data = {k: archive.read(k) for k in hashes}
    check(all(sha256(raw).hexdigest() == key for key, raw in data.items()), 'Changed contents')
    for name, (_, _, size, key) in items.items():
        check(not name.anchor and '..' not in name.parts and not name.parts[0].startswith('cloud-')
              and name.parts[-3:-1] == ('data', 'languages') and name.name in LANGUAGES
              and len(data[key]) == size, 'Unexpected translation')
    folders = {p.parent for p in items}
    check(len(folders) == 131 and all({p.name for p in items if p.parent == k} == LANGUAGES
                                       for k in folders), 'Incomplete language set')
    return items, data


def indexed(root):
    """E1135 adds 45 disjoint sets using bytes already in the E1025 archive."""
    items, data = read(root)
    for filename, pin, count, depth in EXTENSIONS:
        path = root/filename
        if not os.path.lexists(path):
            continue
        ordinary(root, path)
        encoded = path.read_bytes()
        check(sha256(encoded).hexdigest() == pin, 'Changed snapshot index')
        extra = {Path(k): v for k, v in json.loads(zlib.decompress(encoded)).items()}
        names = {k.parts[0] for k in extra}
        check(len(extra) == count*len(LANGUAGES) and len({k.parent for k in extra}) == count
              and names.isdisjoint(k.parts[0] for k in items), 'Incomplete or overlapping extension')
        for name, (_, _, size, key) in extra.items():
            check(not name.anchor and '..' not in name.parts and not name.parts[0].startswith('cloud-')
                  and len(name.parts) == depth and name.parts[-3:-1] == ('data', 'languages')
                  and name.name in LANGUAGES and key in data and len(data[key]) == size,
                  'Unexpected secondary translation')
        items.update(extra)
    return items, data


def restore(root, items, data, snapshot):
    locations = [root/k for k in items if k.parts[0] == snapshot]
    check(locations, 'Unknown source snapshot')
    todo = []
    for p in locations:
        ordinary(root, p.parent)
        _, modified, _, key = items[p.relative_to(root)]
        if os.path.lexists(p):
            ordinary(root, p)
            check(p.is_file() and p.read_bytes() == data[key], 'Existing translation differs')
        else:
            todo.append((p, modified, key))
    with TemporaryDirectory(dir=root) as temp:
        for i, (p, modified, key) in enumerate(todo):
            src = Path(temp)/str(i)
            src.write_bytes(data[key])
            os.utime(src, ns=(modified, modified))
            check(sha256(src.read_bytes()).hexdigest() == key, 'Failed to stage copy')
            ordinary(root, p.parent)
            p.hardlink_to(src)  # Atomic create only. Temporary link goes away on exit.
    for p in locations:
        ordinary(root, p)
        check(sha256(p.read_bytes()).hexdigest() == items[p.relative_to(root)][3], 'Failed restore')
    return len(todo)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--list', action='store_true')
    mode.add_argument('--restore', metavar='NAME')
    args = cli.parse_args()
    root = Path.cwd()/'.neural'
    items, data = indexed(root)
    if args.list:
        print(*sorted({k.parts[0] for k in items}), sep='\n')
    elif args.restore is not None:
        print('Restored', restore(root, items, data, args.restore))
    else:
        print('Verified', len(items), 'translations from', len(data), 'distinct files')
