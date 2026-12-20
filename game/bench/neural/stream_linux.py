"""E840. Reproduce the E807 grouped PPO staging library for x86-64 Linux.

From game/ use python -IB bench/neural/stream_linux.py --reference to
verify the Windows E807 result. For the offline Linux build run
wsl.exe -d Ubuntu --exec /usr/bin/python3 -IB bench/neural/stream_linux.py
"""
import argparse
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


SOURCES = {
    'compact_stream.rs': 'bf76a7a60b73c7a42bc87e4ec85821a9e252fe86f27eb1a7e0941b3a29919367',
    'row_scatter.rs': 'f4ae426554ccee51fa631793d6115253bdbeba540e8ff7efe734bc65fdeff826',
    'union_pack.rs': 'a609aebf04a074c897f6f9060fbe34d66cc574f447af05b7733b43c35bbd4d06',
}
WINDOWS = 'a8efb3d47952ea4c9c9920dd8ea3ee4f799ee5f7907ad838d59bbf9f74eef880'
TABLE_HASH = '7c1a2590f1a25f86d0b2dbd72ab4abb006bfeda94cf1f98a360b762a4bbed1fa'
EXPORTS = ['trace7_'+k+'_v1' for k in ('compact_free', 'compact_stream', 'encoder_pack', 'row_scatter', 'union_pack')]
COUNTS = 'blocks pieces moves options edges'.split()
TABLES = 'board actions states info indices shapes representatives menus links prior back offsets'.split()


class View(ct.Structure):
    _fields_ = [(k, ct.c_size_t) for k in COUNTS] + [(k, ct.c_void_p) for k in TABLES]


def probe(path):
    """Exercise the same ABI as streaming_resident with a seat crossing the 32-block cut."""
    dll = ct.PyDLL(str(path.resolve(strict=True)))
    run, free = dll.trace7_compact_stream_v1, dll.trace7_compact_free_v1
    size = ct.c_size_t
    run.argtypes = [ct.POINTER(size), size, ct.POINTER(size), size, size, ct.POINTER(View)]
    run.restype = ct.c_void_p
    free.argtypes, free.restype = [ct.c_void_p], None
    lengths = (size * 3)(513, 15, 1)
    n, width = sum(lengths), 52 + 33*2 + 36*2
    rows = ((ct.c_int16 * width) * n)()
    descriptors = (size * (2*n))()
    for i, row in enumerate(rows):
        row[:3] = (2, 2, i % 2)
        row[9] = i
        row[53], row[72], row[85] = 11, 2, 22
        row[117:120], row[153:156] = (5, 1, 2), (7, 2, 1)
        row[-2:] = (-1, -1)
        descriptors[2*i:2*i+2] = (ct.addressof(row), width)
    v = View()
    handle = run(descriptors, n, lengths, len(lengths), 32, ct.byref(v))
    require(handle, 'Valid PPO rows rejected')
    try:
        counts = [getattr(v, k) for k in COUNTS]
        require(counts == [35, 70, 1058, 70, 35], 'Changed PPO layout')
        blocks, pieces, moves, options, edges = counts
        widths = (64*(1+pieces+n), 72*(1+moves), 96*(1+n), 48*n, 128*blocks, 24*blocks,
                  8*(1+pieces), 16*(1+options), 12*(1+edges), 4*n, 4*(1+moves), 12*(1+blocks))
        digest = sha256(pack('<5Q', *counts))
        for name, length in zip(TABLES, widths, strict=True):
            require(getattr(v, name), 'Missing staged table')
            digest.update(ct.string_at(getattr(v, name), length))
    finally:
        free(handle)
    descriptors[-1] -= 1
    handle = run(descriptors, n, lengths, len(lengths), 32, ct.byref(v))
    require(not handle and bytes(v) == bytes(View()), 'Failed chunk published data')
    require(digest.hexdigest() == TABLE_HASH, 'Different PPO tables from E807')


def build(name):
    require(Path.cwd() == Path(__file__).resolve().parents[2] and re.fullmatch(r'stream-linux-e[0-9]+[a-z]*', name),
            'Use game/ and a stream-linux-e study directory')
    dest = Path('.neural', name).absolute()
    require(dest.parent.resolve(strict=True) == dest.parent, 'Unexpected output root')
    env = dict(PATH='/usr/bin:/bin', LC_ALL='C', TMPDIR=str(dest))
    version = subprocess.check_output([RUSTC, '-vV'], text=True, env=env).splitlines()
    require(version[0] == VERSION and 'host: '+TARGET in version, 'Unexpected Linux toolchain')
    sources = {k: Path('bench/rust', k).read_bytes().replace(b'\r\n', b'\n') for k in SOURCES}
    require({k: sha256(v).hexdigest() for k, v in sources.items()} == SOURCES, 'Changed staging sources')
    dest.mkdir()
    binaries = []
    for lane in ('linux-a', 'linux-b'):
        folder = dest/lane
        folder.mkdir()
        for filename, content in sources.items():
            (folder/filename).write_bytes(content)
        subprocess.run([RUSTC, *FLAGS, '--crate-type', 'cdylib', 'compact_stream.rs'], cwd=folder, env=env, check=True)
        path = folder/'libcompact_stream.so'
        symbols = subprocess.check_output(['readelf', '--dyn-syms', '--wide', path], text=True, env=env)
        exports = sorted((s[3], s[4], s[5], s[7]) for s in map(str.split, symbols.splitlines())
                         if len(s) >= 8 and s[0].endswith(':') and s[6] != 'UND' and s[4] in ('GLOBAL', 'WEAK'))
        require(exports == [('FUNC', 'GLOBAL', 'DEFAULT', k) for k in EXPORTS], 'Unexpected exports')
        probe(path)
        binaries.append(path.read_bytes())
    require(binaries[0] == binaries[1], 'Different Linux staging libraries')
    subprocess.run([RUSTC, *FLAGS, '--test', 'compact_stream.rs', '-o', dest/'stream_tests'],
                   cwd=dest/'linux-a', env=env, check=True)
    subprocess.run([dest/'stream_tests', '--test-threads=1'], cwd=dest, env=env, check=True)
    info = dict(sources=SOURCES, rustc=VERSION, target=TARGET, flags=FLAGS, exports=EXPORTS, tables=TABLE_HASH,
                sha256=sha256(binaries[0]).hexdigest(), bytes=len(binaries[0]))
    (dest/'verified.json').write_text(json.dumps(info, indent=2)+'\n')
    print(json.dumps(info))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--name', default='stream-linux-e840')
    parser.add_argument('--reference', action='store_true')
    args = parser.parse_args()
    if args.reference:
        path = Path('.neural/compact-e807/compact_stream.dll')
        require(sha256(path.read_bytes()).hexdigest() == WINDOWS, 'Wrong E807 build')
        probe(path)
        print(TABLE_HASH)
    else:
        build(args.name)
