"""Build the static training simulator with the operator's offline E97 toolchain.

From game/ on Windows use python -IB bench/neural/linux_actor.py e550.
By default snapshot the working tree. Supply --commit FULL_SHA for an
archived tree. --check verifies both the normalized source and artifact.
From the primary operator game directory, a linked script requires
TRACE7_OPERATOR_GAME, a shared repository, and an explicit commit.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile


FIXED = ('bench/rust/Cargo.toml', 'bench/rust/Cargo.lock', 'bench/rust/preview.json',
         'bench/rust/reactions_registry.json', 'bench/rust/compact_titles.json',
         'data/cards.json', 'data/decks.json')
SOURCE = 'bench/rust/src'
TARGET = 'x86_64-unknown-linux-musl'
VERSION = 'rustc 1.97.0 (2d8144b78 2026-07-07)'


def check(ok, message):
    if not ok:
        raise ValueError(message)


def regular(path):
    check(path.resolve(strict=True) == path.absolute() and path.is_file(), f'Expected regular file {path}')
    return path.read_bytes()


def inputs(commit):
    """Use Cargo inputs only. Do not copy credentials, developer config, caches or profiles."""
    if commit:
        check(re.fullmatch('[0-9a-f]{40}', commit), 'Expected a full Git commit')
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith('GIT_')}
        tar = subprocess.check_output(['git', 'archive', '--format=tar', commit, '--', SOURCE, *FIXED], env=env)
        raw = {}
        with tarfile.open(fileobj=BytesIO(tar), mode='r:') as archive:
            for item in archive:
                if item.isdir() or item.name not in FIXED and not item.name.endswith('.rs'):
                    continue
                check(item.isreg() and item.name not in raw, 'Unexpected source archive member')
                raw[item.name] = archive.extractfile(item).read()
    else:
        paths = [*FIXED, *(p.as_posix() for p in Path(SOURCE).rglob('*.rs'))]
        raw = {k: regular(Path(k)) for k in paths}
    check(set(FIXED) <= raw.keys() and SOURCE+'/main.rs' in raw, 'Incomplete source snapshot')
    for name in raw.keys()-set(FIXED):
        check(re.fullmatch(r'bench/rust/src/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+\.rs', name),
              f'Unexpected Rust path {name}')
    return {k: v.replace(b'\r\n', b'\n') for k, v in raw.items()}


def stamp(files):
    pins = {k: sha256(data).hexdigest() for k, data in files.items()}
    digest = sha256(json.dumps(pins, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
    return dict(files=pins, source=digest, rustc=VERSION, target=TARGET, strip='symbols')


def compile_actor(folder, files, audit):
    tools = Path('.neural/linux-e97').absolute()
    std = tools/('rust-std-1.97.0-'+TARGET)/('rust-std-'+TARGET)
    check(std.resolve(strict=True) == std and os.name == 'nt', 'Missing offline target or wrong operator')
    rust = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
    rustc = rust/'bin/rustc.exe'
    check(subprocess.check_output([rustc, '--version'], text=True).strip() == VERSION, 'Unexpected compiler')
    src = folder/'src'
    for name, data in files.items():
        path = src/name
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(data)
    home = folder/'home-training'
    shutil.copytree(tools/'home/registry', home/'registry')
    tmp, build = folder/'temp', folder/'build-training'
    tmp.mkdir()
    env = {k: v for k, v in os.environ.items() if not k.startswith(('CARGO_', 'RUSTC_', 'RUSTFLAGS'))}
    remap = [(tools, '/build'), (rust, '/rust'), (src, '/game'), (folder, '/work'), (Path.home()/'.cargo', '/cargo')]
    flags = [f'--sysroot={std}', '-Clinker-flavor=ld.lld', '-Clink-self-contained=yes',
             *(f'--remap-path-prefix={k}={v}' for k, v in remap)]
    # ThinLTO adds path-dependent suffixes to private symbols even with
    # file name remapping. Exclude those symbols from the deployed binary.
    env.update(TMP=str(tmp), TEMP=str(tmp), CARGO_HOME=str(home), RUSTC=str(rustc),
               CARGO_PROFILE_RELEASE_STRIP='symbols', CARGO_ENCODED_RUSTFLAGS='\x1f'.join(flags),
               CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=str(
                   rust/'lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe'))
    cmd = [rust/'bin/cargo.exe', 'build', '--manifest-path', src/'bench/rust/Cargo.toml',
           '--target-dir', build, '--target', TARGET, '--offline', '--locked', '--release', '-j', '2',
           '--bin', 'trace7-sim']
    if audit:
        cmd += ['--features', 'listener-audit']
    subprocess.run(cmd, env=env, cwd=folder, check=True)
    data = regular(build/TARGET/'release/trace7-sim')
    check(data.startswith(b'\x7fELF\x02\x01') and data[18:20] == b'\x3e\x00', 'Expected Linux x86-64 ELF')
    return data


def run(study, *, commit=None, audit=False, verify=False, expected=None):
    source = Path(__file__).resolve()
    if Path.cwd() != source.parents[2]:
        sys.path.insert(0, str(source.parent))
        from relay_plan import operator_directory
        check(commit and operator_directory(source.parents[2], Path.cwd()),
              'A linked build requires the authorized operator and an explicit commit')
    check(re.fullmatch('e[0-9]+[a-z]*', study), 'Use a study name such as e550')
    root = Path('.neural').absolute()
    dest = root/('linux-'+study)
    check(root.resolve(strict=True) == root and dest.resolve() == dest, 'Expected local study path')
    name = 'trace7-audit' if audit else 'trace7-sim'
    manifest = dest/('audit-sources.json' if audit else 'sources.json')
    path = dest/name
    files = inputs(commit)
    info = stamp(files)
    if verify:
        data = regular(path)
    else:
        check(not os.path.lexists(path) and not os.path.lexists(manifest), 'Existing study output')
        with tempfile.TemporaryDirectory(dir=root, prefix='actor-') as temp:
            data = compile_actor(Path(temp), files, audit)
        check(commit or inputs(None) == files, 'The working tree changed during compilation')
    info.update(binary=name, sha256=sha256(data).hexdigest(), bytes=len(data))
    check(expected is None or expected == info['sha256'], f"Unexpected simulator digest {info['sha256']}")
    if verify:
        check(json.loads(regular(manifest)) == info, 'Changed inputs, features or binary')
    else:
        dest.mkdir(exist_ok=True)
        with path.open('xb') as out:
            out.write(data)
        with manifest.open('xb') as out:
            out.write((json.dumps(info, sort_keys=True, indent=2)+'\n').encode())
    return dict(info, files=len(files))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('study')
    parser.add_argument('--commit')
    parser.add_argument('--audit', action='store_true')
    parser.add_argument('--check', action='store_true', dest='verify')
    parser.add_argument('--expected', help='Require this exact binary SHA-256 before publishing')
    print(json.dumps(run(**vars(parser.parse_args()))))
