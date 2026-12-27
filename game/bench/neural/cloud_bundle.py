"""Check archived training sources. Rebuild historical bundles from fc21b43f7."""
import argparse
import ast
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import posixpath
import re
import subprocess
import sys
import tarfile
import tempfile

from collect import require_script


GAME = Path(__file__).resolve().parents[2]
LOCAL_BUN = GAME / '.neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe'
TS_ROOTS = ('bench/neural/sim.ts', 'bench/rust/policy.ts', 'bench/rust/audit.ts')
TS_AREAS = ('engine/', 'ai/', 'heist/', 'puzzles/', 'story/', 'bench/neural/', 'bench/rust/')
TS_FILES = {name + '.ts' for name in (
    'ai cardAnimations cardCounters catalog decisionLabels engine formatHistory lists mediaUrl outcomes policyRoll '
    'programInstall protocol reboot registry stableJSON types bench/guarded').split()}
ASSETS = {'data/' + name + '.json' for name in (
    'advancedSparring archetypes banLists belief cards challengers decks eternalSparring formatHistory '
    'historicalCards historicalRules historicalStandard openBelief originalDecks rebootCards rebootPools rebootPreconstructed setIndex '
    'sparringCorp sparringRunner worlds').split()} | {
        'bench/worlds2026/swiss.json', 'bench/rust/preview.json', 'bench/rust/reactions_registry.json', 'engine/cardPool2026.json'}
TRAINER = set(('arena collect hazard inference learning milestones model native native_audit '
               'native_cohorts native_forward native_resume resident routes styles wire workers').split())
# Share only the Rust random stream and deal logic. Leave the native server
# and Rust decision-signing code out of training archives.
CARGO = ('bench/rust/Cargo.lock', 'bench/rust/Cargo.toml', 'rust/entropy/chance/Cargo.toml')
CHANCE = ('rust/entropy/chance/src/lib.rs', 'rust/entropy/chance/src/deal.rs')

# Read one source at a time through stdin. The scanner never imports or
# executes game code, and never opens paths returned by the transpiler.
SCAN = """
import { createInterface } from 'node:readline'
const transpiler = new Bun.Transpiler({loader: 'ts'})
for await (const line of createInterface({input: process.stdin})) {
  const paths = transpiler.scanImports(JSON.parse(line)).map(item => item.path)
  console.log(JSON.stringify(paths))
}
"""


def allowed(name):
    if not re.fullmatch(r'(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_]+\.[A-Za-z]+', name):
        return False
    if name.endswith('.ts'):
        return name in TS_FILES or name.startswith(TS_AREAS)
    if name.endswith('.py'):
        return name.startswith('bench/neural/') and name[len('bench/neural/'):-3] in TRAINER
    if name.endswith('.rs'):
        return name in CHANCE or name.startswith('bench/rust/src/')
    return name in ASSETS or name in CARGO


def read(name):
    if not allowed(name):
        raise ValueError('Unexpected training dependency: ' + name)
    path = GAME / name
    if path.resolve(strict=True) != path or not path.is_file():
        raise ValueError('Expected a regular in-tree source: ' + name)
    return path.read_bytes()


def relative(name, path):
    return posixpath.normpath(posixpath.join(posixpath.dirname(name), path))


def python_deps(source):
    # Walk imports inside functions too, e.g. resume, stream audit and
    # disputed-game replacement. Do not load torch on the controller.
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, ast.ImportFrom):
            if node.level:
                raise ValueError('Unexpected package-relative training import')
            modules = [node.module]
        elif isinstance(node, ast.Import):
            modules = [item.name for item in node.names]
        else:
            continue
        for module in modules:
            top = module.split('.')[0]
            if top not in sys.stdlib_module_names and top not in ('numpy', 'torch'):
                yield f'bench/neural/{module}.py'


def rust_deps(name, source):
    # This crate uses ordinary file-backed modules and static JSON assets.
    if '#[path' in source or 'include!(' in source:
        raise ValueError('Review new Rust path directive in ' + name)
    stem = name[:-3]
    directory = posixpath.dirname(name) if posixpath.basename(stem) in ('lib', 'main', 'mod') else stem
    for module in re.findall(r'^(?:pub(?:\((?:crate|super)\))? )?mod (\w+);', source, re.M):
        yield directory + '/' + module + '.rs'
    for asset in re.findall(r'include_(?:str|bytes)!\("([^"]+)"\)', source):
        yield relative(name, asset)


def check_referee(path):
    """A resumed worker must carry its own full referee before renting compute."""
    with tarfile.open(path, 'r:gz') as archive:
        files = {item.name for item in archive if item.isreg() and item.size}
    if not files.issuperset(TS_ROOTS):
        raise ValueError('Incomplete archived referee. Supply the original source.tar.gz for this experiment.')


def sources(bun):
    for name in TS_ROOTS:
        require_script(GAME / name)
    pending = [*CARGO, *CHANCE, 'bench/rust/src/lib.rs', 'bench/rust/src/main.rs', 'bench/neural/native.py', *TS_ROOTS]
    files = {}
    command = [bun, '--no-env-file', '--no-install', '-e', SCAN]
    env = {k: os.environ[k] for k in ('PATH', 'SystemRoot', 'PATHEXT') if k in os.environ}
    env['BUN_RUNTIME_TRANSPILER_CACHE_PATH'] = '0'
    with subprocess.Popen(command, cwd=GAME, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        try:
            while pending:
                name = pending.pop()
                if name in files:
                    continue
                files[name] = data = read(name)
                if name.endswith('.ts'):
                    proc.stdin.write(json.dumps(data.decode('utf8')).encode() + b'\n')
                    proc.stdin.flush()
                    for path in json.loads(proc.stdout.readline()):
                        if path.startswith('node:'):
                            continue
                        if not path.startswith(('./', '../')):
                            raise ValueError('Unexpected external TypeScript import: ' + path)
                        pending.append(relative(name, path))
                elif name.endswith('.py'):
                    pending.extend(python_deps(data))
                elif name.endswith('.rs'):
                    pending.extend(rust_deps(name, data.decode('utf8')))
            proc.stdin.close()
            if proc.wait(timeout=10):
                raise RuntimeError('Bun import scanner failed')
        finally:
            if proc.poll() is None:
                proc.kill()
    return files


def pack(files, output):
    # No absolute paths, local timestamps, file ownership or host permissions.
    with gzip.GzipFile(filename='', fileobj=output, mode='wb', mtime=0, compresslevel=6) as compressed:
        with tarfile.open(fileobj=compressed, mode='w', format=tarfile.USTAR_FORMAT) as tar:
            for name in sorted(files):
                if not allowed(name):
                    raise ValueError('Unsafe archive member: ' + name)
                member = tarfile.TarInfo(name)
                member.size = len(files[name])
                member.mode = 0o644
                tar.addfile(member, io.BytesIO(files[name]))


def build(output, bun):
    output = Path(output).absolute()
    if (not output.name.endswith('.tar.gz') or not output.resolve().is_relative_to(GAME / '.neural')
            or output.is_symlink()):
        raise ValueError('Choose a .tar.gz under game/.neural/')
    files = sources(bun)
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=output.parent, delete=False) as tmp:
        path = Path(tmp.name)
    try:
        with path.open('wb') as stream:
            pack(files, stream)
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        os.replace(path, output)
    finally:
        path.unlink(missing_ok=True)
    return dict(path=str(output), sha256=digest, files=len(files), size=output.stat().st_size)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('output', type=Path)
    p.add_argument('--bun', default=str(LOCAL_BUN) if LOCAL_BUN.is_file() else 'bun')
    args = p.parse_args()
    print(json.dumps(build(args.output, args.bun)))
