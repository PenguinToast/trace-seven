"""E829. Reproduce the compact actor decoder from game/ in Ubuntu WSL.

wsl.exe -d Ubuntu --exec /usr/bin/python3 -IB bench/neural/offset_linux.py

Use the installed Linux rustc directly, without rustup or Cargo. Each
invocation needs a fresh output directory below .neural.
"""
import argparse
import ctypes as c
from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import subprocess


TARGET = 'x86_64-unknown-linux-gnu'
RUSTC = Path.home()/('.rustup/toolchains/stable-'+TARGET)/'bin/rustc'
VERSION = 'rustc 1.97.1 (8bab26f4f 2026-07-14)'
SOURCE = Path('bench/rust/frame_offsets.rs')
FLAGS = ['--edition', '2024', '-O', '-C', 'codegen-units=1', '-C', 'strip=symbols']


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def verify_abi(path, env):
    symbols = subprocess.check_output(['readelf', '--dyn-syms', '--wide', path], text=True, env=env)
    exports = [(s[3], s[4], s[5], s[7]) for s in map(str.split, symbols.splitlines())
               if len(s) >= 8 and s[0].endswith(':') and s[6] != 'UND' and s[4] in ('GLOBAL', 'WEAK')]
    require(exports == [('FUNC', 'GLOBAL', 'DEFAULT', 'frame_offsets_v1')], 'Unexpected exports')

    # Exercise the actual shared object through frame_offsets.Index's ctypes ABI.
    decode = c.CDLL(str(path)).frame_offsets_v1
    decode.argtypes = [c.c_char_p, c.c_size_t, c.c_uint32, c.c_uint32, c.c_uint32, c.c_void_p, c.c_uint32]
    decode.restype = c.c_int32
    row = [1, 1, -1, 0, 1] + [0]*47 + [0, 3] + [0]*30 + [0, 1] + [0]*34 + [-1]
    body = struct.pack('<II121h', 0, len(row), *row)
    out = (c.c_int32 * 8)()
    require(decode(body, len(body), 1, 0, 1, out, 1) == 1
            and list(out) == [0, 1, 4, 1, 1, 121, 1, 0], 'Wrong compact row')
    before = bytes(out)
    require(decode(body, len(body)-1, 1, 0, 1, out, 1) == -1 and bytes(out) == before,
            'Truncated input changed output')
    return exports


def build(name):
    require(Path.cwd() == Path(__file__).resolve().parents[2] and re.fullmatch(r'offset-linux-e[0-9]+[a-z]*', name),
            'Use game/ and an offset-linux-e study directory')
    dest = Path('.neural', name).absolute()
    require(dest.parent.resolve(strict=True) == dest.parent, 'Unexpected output root')
    env = dict(PATH='/usr/bin:/bin', LC_ALL='C', TMPDIR=str(dest))
    version = subprocess.check_output([RUSTC, '-vV'], text=True, env=env).splitlines()
    require(version[0] == VERSION and 'host: '+TARGET in version, 'Unexpected Linux toolchain')
    source = SOURCE.read_bytes().replace(b'\r\n', b'\n')
    dest.mkdir()
    binaries = []
    for lane in ('linux-a', 'linux-b'):
        folder = dest/lane
        folder.mkdir()
        (folder/SOURCE.name).write_bytes(source)
        subprocess.run([RUSTC, *FLAGS, '--crate-type', 'cdylib', SOURCE.name], cwd=folder, env=env, check=True)
        library = folder/'libframe_offsets.so'
        exports = verify_abi(library, env)
        binaries.append(library.read_bytes())
    require(binaries[0] == binaries[1], 'Linux decoder differed across builds')
    subprocess.run([RUSTC, *FLAGS, '--test', SOURCE.name, '-o', dest/'offset_tests'],
                   cwd=dest/'linux-a', env=env, check=True)
    subprocess.run([dest/'offset_tests', '--test-threads=1'], cwd=dest, env=env, check=True)
    require(source == SOURCE.read_bytes().replace(b'\r\n', b'\n'), 'Changed source during build')
    info = dict(source=sha256(source).hexdigest(), rustc=VERSION, target=TARGET, flags=FLAGS, exports=exports,
                sha256=sha256(binaries[0]).hexdigest(), bytes=len(binaries[0]))
    (dest/'verified.json').write_text(json.dumps(info, indent=2)+'\n')
    print(json.dumps(info))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--name', default='offset-linux-e829')
    build(parser.parse_args().name)
