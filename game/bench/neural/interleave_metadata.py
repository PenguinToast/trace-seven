"""Derive E312's in-process checkpoint signature from a trusted E310 receipt.

E310 received '--device cuda' via sys.argv. E312 passed a Python literal
which shares identity with the 'cuda' key in the RNG dictionary. Protocol
2 memoizes by object identity. Inspect opcodes only, never load a pickle.
"""
from hashlib import file_digest
from io import BytesIO
import json
from pathlib import Path
import pickletools
import re
import sys
import tarfile
from zipfile import ZipFile, ZIP_STORED

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_interleave as ni
from native_interleave import require


def _alias(data):
    ops = [(op.name, value, pos) for op, value, pos in pickletools.genops(data)]
    hits = [i for i, (name, value, _) in enumerate(ops) if name == 'BINUNICODE' and value == 'cuda']
    require(ops[0][:2] == ('PROTO', 2) and ops[-1] == ('STOP', None, len(data)-1)
            and len(hits) == 2, 'Expected two explicit CUDA strings in protocol 2')
    first, second = hits
    require(first >= 2 and first + 5 < second < len(ops)-2
            and [ops[first+k][:2] for k in (-2, 2, 5)] ==
                [('BINUNICODE', key) for key in ('device', 'bf16', 'rng')]
            and ops[first+1][0] == ops[second+1][0] == 'LONG_BINPUT'
            and any(name == 'BINUNICODE' and value == 'cpu' for name, value, _ in ops[first+6:second]),
            'Missing device or RNG memo')
    device, removed = ops[first+1][1], ops[second+1][1]
    require(device < removed, 'Unexpected memo order')
    # Omit the second string and its memo slot. Renumber only subsequent
    # assignments and their references. No tensor or other value changes.
    shifted = bytearray(data)
    for name, value, pos in ops[second+2:]:
        if name in ('LONG_BINPUT', 'LONG_BINGET'):
            require(value != removed, 'Unexpected reuse of the deleted memo slot')
            if value > removed:
                shifted[pos+1:pos+5] = (value-1).to_bytes(4, 'little')
    return data[:ops[second][2]] + b'j' + device.to_bytes(4, 'little') + shifted[ops[second+2][2]:]


def _checkpoint(data):
    """Return an in-memory ZIP view for the unchanged ni.signatures reader."""
    output = BytesIO()
    with ZipFile(BytesIO(data)) as z, ZipFile(output, 'w') as out:
        names = z.namelist()
        targets = [name for name in names if name.endswith('/data.pkl')]
        require(len(names) == len(set(names)) <= 512 and len(targets) == 1
                and z.getinfo(targets[0]).file_size <= 256 * 1024
                and all(x.compress_type == ZIP_STORED for x in z.infolist())
                and sum(x.file_size for x in z.infolist()) <= 32 << 20, 'Unexpected checkpoint layout')
        for name in names:
            raw = z.read(name)
            out.writestr(name, _alias(raw) if name == targets[0] else raw)
    return output.getvalue()


class _Member(BytesIO):
    def read_bytes(self):
        return self.getvalue()


class _Arm:
    def __init__(self, files, key):
        self.files, self.key = files, key

    def __truediv__(self, stem):
        return _Arm(self.files, self.key + '/' + stem)

    def with_suffix(self, suffix):
        return _Member(self.files[self.key + suffix])


def _read(path, expected):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 256 << 20,
            'Expected bounded regular E310 result')
    files = {}
    with path.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == expected, 'Untrusted E310 archive digest')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as tar:
            members = iter(tar)
            log = next(members, None)
            require(log is not None, 'Empty E310 archive')
            match = re.fullmatch(r'reports/(referee-[ab]-scratch)\.log', log.name)
            require(match and log.isreg() and not log.issparse() and 0 < log.size <= 1 << 20,
                    'Unexpected E310 prefix')
            job = match[1]
            prefix = f'.neural/{job}/'
            wanted = {'comparison.json', '0.log', '1.log', '0/args.json', '1/args.json'}
            wanted.update(f'{slot}/{i:04d}{ext}' for slot in (0, 1) for i in range(4)
                          for ext in ('.pt', '.json', '.audit.json', '.choices.json'))
            for m in members:
                key = m.name.removeprefix(prefix)
                require(m.name.startswith(prefix) and key in wanted and m.isreg() and not m.issparse()
                        and 0 < m.size <= (32 << 20 if key.endswith('.pt') else 1 << 20),
                        'Unexpected E310 archive member')
                wanted.remove(key)
                files[key] = tar.extractfile(m).read()
                # queue_pack writes each checkpoint directory before its
                # sibling log. Keep only one arm of the E310 pair in RAM.
                if key.endswith('.log'):
                    require(len(files) == 18 and all(k.startswith(key[0]) for k in files),
                            'Mixed E310 arm members')
                    yield job, key[0], files
                    files.clear()
            require(not wanted, 'Missing E310 evidence')


def derive(path: Path, expected_sha: str) -> dict:
    """Verify both original arms and return the exact aliased E312 signature."""
    results, stores = [], []
    for job, slot, files in _read(path, expected_sha):
        arm = _Arm(files, slot)
        rows = [json.loads(line) for line in files[slot+'.log'].splitlines() if line.startswith(b'{')]
        referee = 'audit_fast.ts' if (slot == '1') == (job == 'referee-a-scratch') else 'audit.ts'
        require([r['referee'] for r in rows if 'referee' in r] == [referee]*4, 'Wrong E310 arm')
        keys = [f'{slot}/{i:04d}.pt' for i in range(4)]
        views = [_checkpoint(files[k]) for k in keys]
        require(ni.signatures(arm, rows, False) == ni.REFERENCE, 'E310 original proof mismatch')
        before = [ni.evidence(BytesIO(files[k])) for k in keys]
        files.update(zip(keys, views, strict=True))
        del views
        after = [ni.evidence(BytesIO(files[k])) for k in keys]
        require(all(a[0] == b[0] and a[1] != b[1] for a, b in zip(before, after, strict=True)),
                'Unexpected checkpoint tensor or metadata change')
        stores.append((before, after))
        results.append(ni.signatures(arm, rows, False))
    require(stores[0] == stores[1] and results[0] == results[1]
            and results[0]['historical'] == ni.REFERENCE['historical'], 'E310 arms disagree')
    return results[0]
