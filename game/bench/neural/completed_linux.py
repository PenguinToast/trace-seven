"""E856. Reproduce and check the E854 completed-game PPO library offline.

From game/ build with E840's compiler and recheck in the replay environment.
wsl.exe -d Ubuntu --exec /usr/bin/python3 -IB bench/neural/completed_linux.py
wsl.exe -d Ubuntu-24.04 --exec /usr/bin/python3 -IB bench/neural/completed_linux.py --check
Supply --name completed-linux-e856b to repeat in a fresh directory.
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
import stream_linux as original


SOURCES = original.SOURCES | {
    'completed_stream.rs': '4bca7f3cbef9b57b6e24d4cca234d5d3335ab3e22ec26e45eb839b2294089036',
}
PIN = 'bad46bf2465e10ef58b61b17ef44fb4a55f3c1c9cf19a53858a2248115f5a403'
EXPORTS = sorted(original.EXPORTS + ['trace7_completed_build_v1', 'trace7_completed_join_v1'])


def probe(path):
    """Produce E840's pinned tables via two shards completed in reverse order."""
    dll = ct.CDLL(str(path))
    build, join = dll.trace7_completed_build_v1, dll.trace7_completed_join_v1
    free = dll.trace7_compact_free_v1
    size, ptr = ct.c_size_t, ct.c_void_p
    build.argtypes = [ct.POINTER(size), size, ct.POINTER(size), size, ct.POINTER(size)]
    join.argtypes = [ct.POINTER(ptr), size, ct.POINTER(original.View)]
    build.restype = join.restype = ptr
    free.argtypes, free.restype = [ptr], None

    shards = (ptr * 2)()
    view = original.View()
    owner = None
    try:
        try:
            for slot, start, seats in [(1, 513, (15, 1)), (0, 0, (513,))]:
                n, width = sum(seats), 52 + 33*2 + 36*2
                rows = ((ct.c_int16 * width) * n)()
                descriptors = (size * (2*n))()
                for i, row in enumerate(rows):
                    row[:3] = (2, 2, (start+i) % 2)
                    row[9] = start+i
                    row[53], row[72], row[85] = 11, 2, 22
                    row[117:120], row[153:156] = (5, 1, 2), (7, 2, 1)
                    row[-2:] = (-1, -1)
                    descriptors[2*i:2*i+2] = (ct.addressof(row), width)
                peaks = (size * 2)()
                lengths = (size * len(seats))(*seats)
                shards[slot] = build(descriptors, n, lengths, len(seats), peaks)
                require(shards[slot] and list(peaks) == [2, 1], 'Wrong shard or inbox peaks')
                ct.memset(rows, 0, ct.sizeof(rows))  # The shard must own its data.
            duplicate = (ptr * 2)(shards[0], shards[0])
            view.blocks = 1
            require(not join(duplicate, 2, ct.byref(view)) and bytes(view) == bytes(original.View()),
                    'Duplicate shard published tables')
            owner = join(shards, 2, ct.byref(view))
            require(owner, 'Valid completed seats rejected')
        finally:
            for handle in shards:
                free(handle)

        counts = [getattr(view, k) for k in original.COUNTS]
        require(counts == [35, 70, 1058, 70, 35], 'Changed joined layout')
        blocks, pieces, moves, options, edges = counts
        n = 513 + 15 + 1
        widths = (64*(1+pieces+n), 72*(1+moves), 96*(1+n), 48*n, 128*blocks, 24*blocks,
                  8*(1+pieces), 16*(1+options), 12*(1+edges), 4*n, 4*(1+moves), 12*(1+blocks))
        digest = sha256(pack('<5Q', *counts))
        for name, length in zip(original.TABLES, widths, strict=True):
            require(getattr(view, name), 'Missing joined table')
            digest.update(ct.string_at(getattr(view, name), length))
        require(digest.hexdigest() == original.TABLE_HASH, 'Joined tables differ from E807')
    finally:
        free(owner)


def run(name, check):
    require(Path.cwd() == Path(__file__).resolve().parents[2] and re.fullmatch(r'completed-linux-e[0-9]+[a-z]*', name),
            'Use game/ and a completed-linux-e study directory')
    dest = Path('.neural', name).absolute()
    require(dest.parent.resolve(strict=True) == dest.parent and dest.resolve() == dest, 'Unexpected output root')
    env = dict(PATH='/usr/bin:/bin', LC_ALL='C', TMPDIR=str(dest))
    sources = {k: Path('bench/rust', k).read_bytes().replace(b'\r\n', b'\n') for k in SOURCES}
    require({k: sha256(v).hexdigest() for k, v in sources.items()} == SOURCES, 'Changed staging sources')
    source = sources['compact_stream.rs'] + b'\n' + sources['completed_stream.rs']
    compiler = [RUSTC, *FLAGS, '--crate-name', 'completed_stream']
    if not check:
        version = subprocess.check_output([RUSTC, '-vV'], text=True, env=env).splitlines()
        require(version[0] == VERSION and 'host: '+TARGET in version, 'Unexpected Linux toolchain')
        dest.mkdir()
    binaries = []
    for lane in ('linux-a', 'linux-b'):
        folder = dest/lane
        if not check:
            folder.mkdir()
            for module in ('row_scatter.rs', 'union_pack.rs'):
                (folder/module).write_bytes(sources[module])
            subprocess.run([*compiler, '--crate-type', 'cdylib', '-'], input=source, cwd=folder, env=env, check=True)
        path = folder/'libcompleted_stream.so'
        require(path.resolve(strict=True) == path, 'Unexpected library path')
        binaries.append(path.read_bytes())
        require(sha256(binaries[-1]).hexdigest() == PIN, 'Different Linux binary from E854')
        symbols = subprocess.check_output(['readelf', '--dyn-syms', '--wide', path], text=True, env=env)
        exports = sorted((s[3], s[4], s[5], s[7]) for s in map(str.split, symbols.splitlines())
                         if len(s) >= 8 and s[0].endswith(':') and s[6] != 'UND' and s[4] in ('GLOBAL', 'WEAK'))
        require(exports == [('FUNC', 'GLOBAL', 'DEFAULT', k) for k in EXPORTS], 'Unexpected exports')
        original.probe(path)
        probe(path)
    require(binaries[0] == binaries[1], 'Different completed libraries')
    info = dict(sources=SOURCES, rustc=VERSION, target=TARGET, flags=FLAGS, exports=EXPORTS,
                tables=original.TABLE_HASH, sha256=PIN, bytes=len(binaries[0]))
    manifest = dest/'verified.json'
    if check:
        require(json.loads(manifest.read_bytes()) == info, 'Changed build receipt')
    else:
        subprocess.run([*compiler, '--test', '-o', dest/'completed_tests', '-'],
                       input=source, cwd=dest/'linux-a', env=env, check=True)
        subprocess.run([dest/'completed_tests', '--test-threads=1'], cwd=dest, env=env, check=True)
        manifest.write_text(json.dumps(info, indent=2)+'\n')
    print(json.dumps(info))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--name', default='completed-linux-e856')
    parser.add_argument('--check', action='store_true')
    run(**vars(parser.parse_args()))
