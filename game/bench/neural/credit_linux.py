"""E964. Pin the isolated E917 CPU library for a possible overlap trial.

From operator game/, with PATH pointing at this linked script:
wsl.exe -d Ubuntu --exec /usr/bin/nice -n 15 /usr/bin/taskset -c 0 /usr/bin/python3 -IB PATH
Repeat with Ubuntu-24.04 and --check. No external packages, Torch or network.
"""
import argparse
from collections import Counter
import ctypes as ct
from hashlib import sha256
import json
from pathlib import Path
import re
from struct import pack
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from offset_linux import FLAGS, RUSTC, TARGET, VERSION, require
from peak_fusion import HERE, fuse
import stream_linux as base


REFERENCE = '79303c97fd08a392e55d89f55adef83d46843741a54693b4635742502831ae7f'
PIN = 'defc1f06849a79eaf17dc2cead4bc65552f9c4005f6ab2ee1c2cf00ce595102e'
SOURCES = base.SOURCES | {
    'compact_stream.rs': 'f89ae8483d5fe77fc1a0e5866610da41817f0f0b2e33c8c52f6c0bdbdaae8d1b',
    'union_pack.rs': 'ca5f12978e408a850f867992d8da2acef3ea1bcf1bb212d1a0a54f3150051c71',
}
EXPORTS = sorted((set(base.EXPORTS)-{'trace7_encoder_pack_v1'}) | {'trace7_inbox_peaks_v1'})
SEATS = (513, 15, 1, 16, 17, 478)


def fixture(peaks):
    """Exercise both ends of long seats and repeated senders before reducing."""
    rows = []
    for i in range(sum(SEATS)):
        b, a = 60+i%12, 1+i%11
        row = (ct.c_int16*(52+33*b+36*a))()
        row[:5] = b, a, i%a, 0, i%2
        row[9] = i
        first = peaks[0] if i == 0 else 3
        last = peaks[1] if i == sum(SEATS)-1 else 4
        for j in range(b):
            k = 52+32*j
            row[k:k+2] = (1+j%5, 22 if j == b-1 else 11)
            # Explicit and null self both contribute exactly once.
            row[k+20] = 1 if 0 < j < first else (j+1 if j%3 == 1 else 0)
            row[k+21] = 2 if j < last and j != 1 else (j+1 if j%5 == 0 else 0)
        for j in range(a):
            k = 52+32*b+36*j
            row[k:k+4] = j%3, 5, j+1, b
        row[-b:] = [-1]*b
        rows.append(row)
    return rows


def maxima(rows):
    # Independent ungrouped frequency count on each original observation.
    return [max(max(Counter(row[72+c+32*j] or j+1 for j in range(row[0])).values())
                for row in rows) for c in (0, 1)]


def tables(view, n):
    counts = [getattr(view, k) for k in base.COUNTS]
    blocks, pieces, moves, options, edges = counts
    require(blocks == sum((l+15)//16 for l in SEATS) and 0 < pieces <= n*71 and
            0 < options <= moves <= n*11 and 0 <= edges <= n*142, 'Unexpected fixture shape')
    widths = (64*(1+pieces+n), 72*(1+moves), 96*(1+n), 48*n, 128*blocks, 24*blocks,
              8*(1+pieces), 16*(1+options), 12*(1+edges), 4*n, 4*(1+moves), 12*(1+blocks))
    return [pack('<5Q', *counts)] + [ct.string_at(getattr(view, k), length)
                                      for k, length in zip(base.TABLES, widths, strict=True)]


def stage(path, rows, width, expected, *, fused, reject=False):
    lib = ct.CDLL(str(path))
    build, free = lib.trace7_compact_stream_v1, lib.trace7_compact_free_v1
    size, ptr = ct.c_size_t, ct.c_void_p
    build.argtypes = [ct.POINTER(size), size, ct.POINTER(size), size, size, ct.POINTER(base.View)]
    build.restype = ptr
    free.argtypes, free.restype = [ptr], None
    if fused:
        read = lib.trace7_inbox_peaks_v1
        read.argtypes, read.restype = [ptr, ct.POINTER(size)], ct.c_int
    desc = (size*(2*len(rows)))()
    for i, row in enumerate(rows):
        desc[2*i:2*i+2] = ct.addressof(row), len(row)
    view = base.View()
    view.blocks = 99
    out = (size*2)(99, 98)
    owner = build(desc, len(rows), (size*len(SEATS))(*SEATS), len(SEATS), width, ct.byref(view))
    try:
        if reject:
            require(not owner and bytes(view) == bytes(base.View()), 'Published a failed table')
            if fused:
                require(read(owner, out) == 0 and list(out) == [99, 98], 'Published failed peaks')
            return None
        require(owner, 'Rejected valid synthetic input')
        if fused:
            require(read(owner, out) == 1 and list(out) == expected and read(owner, None) == 0,
                    'Mismatch on original inbox peaks')
        return tables(view, len(rows))
    finally:
        free(owner)


def compare(reference, path):
    checks = []
    for expected in ([26, 27], [42, 46], [3, 4]):
        rows = fixture(expected)
        require(maxima(rows) == expected, 'Changed synthetic maxima')
        gold = stage(reference, rows, 32, expected, fused=False)
        for width in (1, 2, 32, 256):
            require(stage(path, rows, width, expected, fused=True) == gold, 'Changed grouped table')
        checks.append(dict(peaks=expected, tables=sha256(b''.join(gold)).hexdigest()))
    for target in (-1, rows[-1][0]+1):
        rows[-1][72] = target
        for candidate, fused in ((reference, False), (path, True)):
            stage(candidate, rows, 32, None, fused=fused, reject=True)
    return checks


def checked(path, pin):
    require(path.resolve(strict=True) == path and path.is_file() and path.stat().st_nlink == 1,
            'Indirect library path')
    data = path.read_bytes()
    require(sha256(data).hexdigest() == pin, 'Unexpected build '+str(path))
    return data


def run(name, check):
    require(sys.platform == 'linux' and re.fullmatch(r'credit-linux-e964[a-z]*', name),
            'Use Linux and a new credit-linux-e964 study name')
    dest = Path('.neural', name).absolute()
    require(dest.parent.resolve(strict=True) == dest.parent and dest.resolve() == dest, 'Bad output root')
    reference = dest.parent/'stream-linux-e840/linux-a/libcompact_stream.so'
    checked(reference, REFERENCE)
    base.probe(reference)
    env = dict(PATH='/usr/bin:/bin', LC_ALL='C', TMPDIR=str(dest))
    source = {k: (HERE.parent/'rust'/k).read_bytes().replace(b'\r\n', b'\n') for k in base.SOURCES}
    require({k: sha256(v).hexdigest() for k, v in source.items()} == base.SOURCES, 'Changed E807 input')
    fused = {k: v.encode() for k, v in fuse({k: v.decode() for k, v in source.items()}).items()}
    require({k: sha256(v).hexdigest() for k, v in fused.items()} == SOURCES, 'Changed E917 sources')
    compiler = [RUSTC, *FLAGS, '--crate-name', 'credit_stream']
    if not check:
        version = subprocess.check_output([RUSTC, '-vV'], env=env, text=True).splitlines()
        require(version[0] == VERSION and 'host: '+TARGET in version, 'Wrong Rust toolchain')
        dest.mkdir()
    artifacts = []
    for lane in ('linux-a', 'linux-b'):
        folder = dest/lane
        if not check:
            folder.mkdir()
            for k, value in fused.items():
                (folder/k).write_bytes(value)
            subprocess.run([*compiler, '--crate-type', 'cdylib', 'compact_stream.rs'],
                           cwd=folder, env=env, check=True)
        for k, pin in SOURCES.items():
            checked(folder/k, pin)
        path = folder/'libcredit_stream.so'
        raw = checked(path, PIN)
        symbols = subprocess.check_output(['readelf', '--dyn-syms', '--wide', path], text=True, env=env)
        exports = sorted((s[3], s[4], s[5], s[7]) for s in map(str.split, symbols.splitlines())
                         if len(s) >= 8 and s[0].endswith(':') and s[6] != 'UND' and s[4] in ('GLOBAL', 'WEAK'))
        require(exports == [('FUNC', 'GLOBAL', 'DEFAULT', k) for k in EXPORTS], 'Unexpected exports')
        base.probe(path)
        artifacts.append((raw, compare(reference, path)))
    require(artifacts[0] == artifacts[1], 'Build or table mismatch')
    info = dict(sources=SOURCES, rustc=VERSION, target=TARGET, flags=FLAGS, exports=EXPORTS, reference=REFERENCE,
                tables=base.TABLE_HASH, fixtures=artifacts[0][1], sha256=PIN, bytes=len(artifacts[0][0]))
    manifest = dest/'verified.json'
    if check:
        require(json.loads(manifest.read_bytes()) == info, 'Changed receipt')
    else:
        subprocess.run([*compiler, '--test', 'compact_stream.rs', '-o', dest/'credit_tests'],
                       cwd=dest/'linux-a', env=env, check=True)
        subprocess.run([dest/'credit_tests', '--test-threads=1'], cwd=dest, env=env, check=True)
        with manifest.open('x') as out:
            print(json.dumps(info, indent=2), file=out)
    print(json.dumps(info))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--name', default='credit-linux-e964')
    parser.add_argument('--check', action='store_true')
    run(**vars(parser.parse_args()))
