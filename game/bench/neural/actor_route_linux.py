"""E1112. Rebuild the E1105 compact routing library twice on the offline operator.

From game/, run wsl.exe -d Ubuntu --exec /usr/bin/python3 -IB PATH/actor_route_linux.py
to create the private library, then append --check to verify it without writes.
"""
import argparse
import ctypes as c
from hashlib import sha256
import json
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from offset_linux import FLAGS, RUSTC, TARGET, VERSION, require


LIBRARY = Path('.neural/route-e1112/libactor_route.so')
SHA256 = '4a693f4581cfe3b5902aeb84fd3510b3a797d9add22910a38bdc661decde4845'
SOURCES = {
    'neural/actor_route.rs': 'a817555696a0896bf19e65cf6b73eca5a9b54e1c8a7a214e198f79783cdf971f',
    'rust/frame_offsets.rs': '819ec427d71400cda9767db962deb5e28df952ef3e8fbe4712faae15e8357ca8',
}
OPTIONS = [*FLAGS, '--cfg', 'actor_prehashed']
ENV = dict(PATH='/usr/bin:/bin', LC_ALL='C')


def functions(path):
    require(sha256(path.read_bytes()).hexdigest() == SHA256, 'Changed actor library')
    lib = c.CDLL(str(path.resolve(strict=True)))
    decode, size, route = lib.frame_offsets_v1, lib.actor_route_work_bytes_v1, lib.actor_route_v1
    ptr, n, u = c.c_void_p, c.c_size_t, c.c_uint32
    decode.argtypes, decode.restype = [c.c_char_p, n, u, u, u, ptr, u], c.c_int32
    size.argtypes, size.restype = [], n
    route.argtypes, route.restype = [c.c_char_p, n, ptr, n, n, ptr, n, ptr, n, ptr, n], c.c_int32
    require(size() == 706560, 'Changed actor workspace')
    return decode, (c.c_uint64 * (size()//8))(), route


def verify_abi(path):
    symbols = subprocess.check_output(['readelf', '--dyn-syms', '--wide', path], text=True, env=ENV)
    exports = sorted((s[3], s[4], s[5], s[7]) for s in map(str.split, symbols.splitlines())
                     if len(s) >= 8 and s[0].endswith(':') and s[6] != 'UND' and s[4] in ('GLOBAL', 'WEAK'))
    names = ['actor_route_v1', 'actor_route_work_bytes_v1', 'frame_offsets_v1']
    require(exports == [('FUNC', 'GLOBAL', 'DEFAULT', name) for name in names], 'Unexpected exports')
    decode, work, route = functions(path)
    rows = (c.c_int32 * 16)()
    inverse, plan = (c.c_int32 * 640)(), (c.c_int32 * 480)()

    def row(deal, seat, links):
        count = len(links)
        data = [count, 1, -1, 0, seat] + [0]*47
        for a, b in links:
            data.extend([1, 3] + [0]*18 + [a, b] + [0]*10)
        data.extend([0, 1] + [0]*34 + [-1]*count)
        return struct.pack(f'<II{len(data)}h', deal, len(data), *data)

    def apply(body, count=2, dense=640, size=c.sizeof(work)):
        return route(body, len(body), rows, count, 160, work, size, inverse, dense, plan, dense//4)

    # One retirement, two compact rows. A sender and both targets stay
    # private even though all other copies share the first representative.
    links = [(0, 0), (4, 3), (0, 0), (0, 0), (0, 0)]
    body = struct.pack('<4I', 1, 2, 3, 1) + row(0, 1, links) + row(2, 0, links)
    require(decode(body, len(body), 2, 1, 3, rows, 2) == 2
            and list(rows) == [0, 1, 12, 5, 1, 253, 2, 2, 2, 0, 269, 5, 1, 253, 2, 2], 'Changed descriptors')
    require(apply(body) == 7 and list(inverse) == [0, 1, 2, 3, 0] + [159]*155 + [0, 4, 5, 6, 0] + [159]*475
            and list(plan) == [0, 0, 0, 1, 4, 3, 2, 0, 0, 3, 0, 0, 161, 7, 6, 162, 0, 0, 163, 0, 0]
            + [5, 0, 0]*153, 'Changed links or padding')
    before = bytes(inverse), bytes(plan)
    original = bytes(rows)
    require(decode(body, len(body)-1, 2, 1, 3, rows, 2) == -1 and bytes(rows) == original
            and apply(body[:-1]) == apply(body, size=c.sizeof(work)-1) == -1
            and (bytes(inverse), bytes(plan)) == before, 'Invalid input published outputs')
    full = row(0, 0, [(1, 0)]*40)
    require(decode(full, len(full), 1, 0, 1, rows, 2) == 1 and apply(full, 1, 160) == 0
            and (bytes(inverse), bytes(plan)) == before, 'Dense fallback changed maps')
    return names


def build(check):
    dest = LIBRARY.absolute()
    require(dest.parent.parent.resolve(strict=True) == dest.parent.parent, 'Unexpected private root')
    version = subprocess.check_output([RUSTC, '-vV'], text=True, env=ENV).splitlines()
    require(version[0] == VERSION and 'host: '+TARGET in version, 'Wrong offline compiler')
    builds = []
    for run in range(2):
        with TemporaryDirectory() as tmp:
            for name, pin in SOURCES.items():
                data = (HERE.parent/name).read_bytes().replace(b'\r\n', b'\n')
                require(sha256(data).hexdigest() == pin, 'Changed '+name)
                copy = Path(tmp)/name
                copy.parent.mkdir()
                copy.write_bytes(data)
            folder = Path(tmp)/'neural'
            args = [RUSTC, 'actor_route.rs', *OPTIONS]
            if not run:
                subprocess.run([*args, '--test', '-o', 'tests'], cwd=folder, env=ENV, check=True)
                subprocess.run([folder/'tests', '--test-threads=1'], cwd=folder, env=ENV, check=True)
            subprocess.run([*args, '--crate-type', 'cdylib'], cwd=folder, env=ENV, check=True)
            exports = verify_abi(folder/dest.name)
            builds.append((folder/dest.name).read_bytes())
    require(builds[0] == builds[1], 'Non-reproducible build')
    if not check:
        dest.parent.mkdir()
        with dest.open('xb') as f:
            f.write(builds[0])
    require(dest.resolve(strict=True) == dest and dest.read_bytes() == builds[0], 'Changed published library')
    return dict(files=SOURCES, rustc=VERSION, target=TARGET, flags=OPTIONS, exports=exports,
                sha256=SHA256, bytes=len(builds[0]))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(**vars(parser.parse_args()))))
