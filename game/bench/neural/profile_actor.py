"""E993. Profile the Rust simulator only on E900 training round 117.

Use a pinned llvm-profdata tool from the compiler's channel manifest.
The temporary build and profiles stay inside one local workspace.
No weights, GPU, downloads at build time, or optimizer changes.
"""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gnu_actor import TARGET, TOOLS, check, compile_actor, publish, regular, source

LLVM = '3e7a1c596a42dea6bf625ec6f006ce2fbcf5d1ff892f082828eb182a5d483b95'
TAPE = '111da65a81a1eacb657e898cd12a0241e72b9e2be76536721bc43530f08db800'
TOOL = f'llvm-tools-1.97.1-{TARGET}/llvm-tools-preview/lib/rustlib/{TARGET}/bin/llvm-profdata'


def profiler(path, tmp):
    check(sha256(regular(path)).hexdigest() == LLVM and
          LLVM in (TOOLS/'lib/rustlib/multirust-channel-manifest.toml').read_text(),
          'Wrong LLVM tools bundle')
    binary = tmp/'llvm-profdata'
    with tarfile.open(path, 'r:xz') as tar:
        item = tar.getmember(TOOL)
        check(item.isfile() and 0 < item.size < 1 << 27, 'Unexpected tool')
        binary.write_bytes(tar.extractfile(item).read())
    binary.chmod(0o700)
    return binary


def train(tmp, binary, rows):
    # A regular stdin file avoids backpressure while the child writes full
    # frames. Keep only an incremental SHA-256, never a 1+ GB stdout blob.
    for i, row in enumerate(rows):
        info = row['info']
        check(info['key'] == f'lane{i%2}/0117' and info['games'] == 432,
              'Unexpected training round')
        path = tmp/'workload.json'
        path.write_text(row['work'])
        replay = tmp/'actions'
        replay.write_bytes(bytes.fromhex(row['replies']))
        h = sha256()
        env = dict(TRACE7_POLICY_THREADS='1', LLVM_PROFILE_FILE=str(tmp/f'round-{i}.profraw'))
        with replay.open('rb') as stdin, subprocess.Popen(
                [binary, 'shadow-policy', path], stdin=stdin, stdout=subprocess.PIPE, env=env) as child:
            try:
                for chunk in iter(lambda: child.stdout.read(1 << 20), b''):
                    h.update(chunk)
                check(child.wait(timeout=10) == 0 and h.hexdigest() == row['wire']
                      and stdin.tell() == replay.stat().st_size, 'Instrumented replay changed')
            except BaseException:
                child.kill()
                raise
        print('matched', info['job'], info['key'], info['rows'], flush=True)


def build(bundle):
    files = source()
    raw = regular(Path('.neural/pgo-calibration-e993.json'))
    check(sha256(raw).hexdigest() == TAPE and len(json.loads(raw)) == 4, 'Changed calibration tape')
    with TemporaryDirectory() as temp:
        tmp = Path(temp)
        tool = profiler(bundle, tmp)
        exe = tmp/'instrumented'
        with TemporaryDirectory() as first:
            exe.write_bytes(compile_actor(Path(first), files, ['-Cprofile-generate']))
        exe.chmod(0o700)
        train(tmp, exe, json.loads(raw))
        path = tmp/'training.profdata'
        profiles = [tmp/f'round-{i}.profraw' for i in range(4)]
        subprocess.run([tool, 'merge', '-o', path, *profiles], check=True, env={'LD_LIBRARY_PATH': str(TOOLS/'lib')})
        profile = sha256(regular(path)).hexdigest()
        print('profile', profile, flush=True)
        with TemporaryDirectory() as second:
            candidate = compile_actor(Path(second), files, ['-Cprofile-use='+str(path)])
    check(source() == files, 'Changed Rust source')
    publish(Path('.neural/pgo-e993'), candidate, calibration=TAPE, profile=profile, tools=LLVM)


if __name__ == '__main__':
    build(Path(sys.argv[1]))
