"""Verify E1001's early diagnostics or copy one original to a fresh path.

Run from the operator game directory with Python 3.12 and zstandard.
The default is a streaming verification. --restore NAME copies only that
named file to the operator's .neural directory without overwriting.
"""
import argparse
from hashlib import file_digest
import json
from pathlib import Path
import re
import sys
import tarfile
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import archive_tensors as tapes


MANIFEST = 'afd2b59674566b4fd1ccc8d01396fa8a7ba0c20991b94401d76454e4d976ce21'
PROOF = '1d3aeee94d96fe90908042478caa661d1f4fefcb6a8397c0cf0fe44a4d9fd341'


def checked(root, suffix, expected):
    path = root/('early-diagnostics-e1001'+suffix)
    tapes.stamp(path)
    with path.open('rb') as f:
        tapes.require(file_digest(f, 'sha256').hexdigest() == expected, 'Changed '+path.name)
    return path


def stream(path, records, name, output):
    import zstandard
    with path.open('rb') as raw, zstandard.ZstdDecompressor().stream_reader(raw) as src:
        with tarfile.open(mode='r|', fileobj=src, bufsize=1 << 20) as archive:
            for entry, row in zip(archive, records, strict=True):
                tapes.require(entry.isfile() and entry.name == row['name'] and entry.size == row['size'],
                              'Unexpected archive member')
                with archive.extractfile(entry) as member:
                    result = tapes.copy_hash(member, output if entry.name == name else None)
                tapes.require(result == dict(bytes=row['size'], sha256=row['sha256']), 'Wrong diagnostic hash')
        tapes.require(not src.read().strip(b'\0'), 'Unexpected trailing data')


def verify(root, restore=None):
    tapes.require(root.resolve(strict=True) == root == tapes.ROOT, 'Expected the operator .neural directory')
    rows = json.loads(checked(root, '.json', MANIFEST).read_bytes())
    proof = json.loads(checked(root, '.checked.json', PROOF).read_bytes())
    tapes.require(proof['manifest'] == MANIFEST and len(rows) == 900 and len(proof['archives']) == 2,
                  'Changed diagnostics inventory')
    if restore is not None:
        tapes.require(re.fullmatch(r'[A-Za-z0-9_-]+\.(exe|jsonl)', restore)
                      and sum(r['name'] == restore for r in rows) == 1, 'Unknown diagnostic')
    for kind, saved in zip(('exe', 'jsonl'), proof['archives'], strict=True):
        if restore is not None and not restore.endswith('.'+kind):
            continue
        records = [row for row in rows if row['name'].endswith('.'+kind)]
        path = checked(root, '-'+kind+'.tar.zst', saved['sha256'])
        tapes.require(len(records) == saved['members'] and path.name == saved['file'], 'Changed collection')
        if restore is None:
            stream(path, records, None, None)
            print('Verified', len(records), kind)
            continue
        # Never extract a path from tar or touch an existing copy. Publish
        # only after the entire collection has checked out, including its tail.
        with TemporaryDirectory(dir=root) as work:
            temp = Path(work)/'copy'
            with temp.open('xb') as output:
                stream(path, records, restore, output)
            (root/restore).hardlink_to(temp)
        print('Restored', restore)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--restore', metavar='NAME')
    args = parser.parse_args()
    tapes.ROOT = Path.cwd()/'.neural'
    verify(tapes.ROOT, args.restore)
