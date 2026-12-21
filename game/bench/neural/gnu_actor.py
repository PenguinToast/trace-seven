"""E993. Same E979 Rust source, local GNU target. No change to the live executable.

Run on Linux from operator game/ with the source checkout's bench/neural
on disk. Use the E97 Cargo cache offline. Never send this experimental
executable to a trainer until the separate qualification passes.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import linux_actor as original
from linux_actor import check, regular

SOURCE = 'f48051eaa6ff9fd58da7171a3da1e8c911ac1e69c7a3aa607f1c8523b8c8781e'
ORIGINAL = 'bf19e245303c1623d1e8f5353ee16790c75f6414e307941f79e673179b1fb302'
TARGET = 'x86_64-unknown-linux-gnu'
VERSION = 'rustc 1.97.1 (8bab26f4f 2026-07-14)'
GNU = Path('.neural/gnu-e993')
STOCK = Path('.neural/linux-e979/trace7-sim')
TOOLS = Path.home()/'.rustup/toolchains'/('stable-'+TARGET)
EXE = 'trace7-sim'


def source():
    cwd = Path.cwd()
    try:
        os.chdir(HERE.parents[1])
        files = original.inputs(None)
    finally:
        os.chdir(cwd)
    check(original.stamp(files)['source'] == SOURCE
          and sha256(regular(STOCK)).hexdigest() == ORIGINAL, 'Changed E979 sources or actor')
    return files


def compile_actor(tmp, files, extra=()):
    rust = TOOLS/'bin'
    check(subprocess.check_output([rust/'rustc', '--version'], text=True).strip() == VERSION,
          'Unexpected compiler')
    src = tmp/'game'
    for name, raw in files.items():
        dest = src/name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(raw)
    deps = tmp/'cargo'
    # No credentials or operator compiler settings.
    shutil.copytree('.neural/linux-e97/home/registry', deps/'registry')
    flags = [f'--remap-path-prefix={tmp}=/work', f'--remap-path-prefix={TOOLS}=/rust', *extra]
    env = dict(PATH='/usr/bin:/bin', HOME=str(tmp), CARGO_HOME=str(deps), RUSTC=str(rust/'rustc'),
               CARGO_PROFILE_RELEASE_STRIP='symbols', CARGO_ENCODED_RUSTFLAGS='\x1f'.join(flags))
    cmd = [rust/'cargo', 'build', '--frozen', '--offline', '--jobs', '2', '--release', '--target', TARGET,
           '--manifest-path', src/'bench/rust/Cargo.toml', '--target-dir', tmp/'build', '--bin', EXE]
    subprocess.run(cmd, env=env, cwd=src, check=True)
    path = tmp/'build'/TARGET/'release'/EXE
    return regular(path)


def publish(folder, raw, **extra):
    root = Path('.neural').resolve(strict=True)
    check(folder.parent.absolute() == root and folder.name in ('gnu-e993', 'pgo-e993'),
          'Unexpected study directory')
    stamp = dict(sha256=sha256(raw).hexdigest(), bytes=len(raw), source=SOURCE, target=TARGET,
                 rustc=VERSION, **extra)
    if not folder.exists():
        folder.mkdir()
        with (folder/EXE).open('xb') as fp:
            fp.write(raw)
        (folder/EXE).chmod(0o700)
        with (folder/'build.json').open('x') as fp:
            json.dump(stamp, fp, sort_keys=True)
    check(regular(folder/EXE) == raw and json.loads(regular(folder/'build.json')) == stamp,
          'Different repeated build')
    print(json.dumps(stamp), flush=True)


def build():
    files = source()
    with TemporaryDirectory() as tmp:
        raw = compile_actor(Path(tmp), files)
    check(source() == files, 'Concurrent source change')
    publish(GNU, raw)


if __name__ == '__main__':
    build()
