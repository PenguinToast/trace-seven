"""Optional E851 handoff. Reuse four inert byte strings from the E849 worker.

The only authority for their contents is the operator's sealed target input.
The temporary base exists just for input_delta. It is never installed or run.
"""
from hashlib import sha256
import io
from pathlib import Path
import re
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import input_delta as delta


LAUNCH = '2e34fcf271ea9e14cef124e782a4cbaf9b1b8de2d5a30a01874689fb78356480'
INPUT = '7d056ea5fea738af43f890d5f08a03cff7879f099bfb8bda1a8074051d307968'
LIMIT = 64 << 20


def directory(slot):
    return '/tmp/trace7-' + sha256(f'{LAUNCH}/{slot}'.encode()).hexdigest()[:24]


SOURCES = {
    f'.neural/study/circuit-{arm}/{name}.pt':
        f'{directory(slot)}/.neural/frontier-{arm}/lane{lane}/0039.pt'
    for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
}


def _digest(path):
    with path.open('rb') as f:
        return delta._copy(f, path.stat().st_size)


def parents(target, expected):
    """Read only exact named bodies from the verified canonical input."""
    result = {}
    with delta._input(target) as (stream, digest, _):
        if digest != expected:
            raise ValueError('Changed target archive')
        for _, member in delta._members(stream):
            if member.name in SOURCES:
                if not 0 < member.size <= LIMIT:
                    raise ValueError('Invalid circuit parent length')
                result[member.name] = delta._read(stream, member.size)
            else:
                stream.seek(member.size, 1)
    if result.keys() != SOURCES.keys():
        raise ValueError('Expected exactly four circuit parents')
    return result


def _base(path, bodies):
    if bodies.keys() != SOURCES.keys():
        raise ValueError('Unexpected circuit parent paths')
    # input_delta's canonical GNU tar always has a first member called bun.
    with delta._publish(path, {}) as output:
        with tarfile.open(fileobj=output, mode='w', format=tarfile.GNU_FORMAT) as archive:
            previous = None
            for name in ('bun', *sorted(SOURCES)):
                body = b'' if name == 'bun' else bodies[name]
                archive.addfile(delta._member(name, len(body), previous), io.BytesIO(body))
                previous = name


def prepare(target, expected, original, bundle):
    """Check a complete local recompression before any wire transfer."""
    bodies = parents(target, expected)
    pins = [f'{len(body)}-{sha256(body).hexdigest()}' for body in map(bodies.get, SOURCES)]
    with tempfile.TemporaryDirectory(dir=bundle.parent) as tmp:
        base = Path(tmp)/'parents.tar.gz'
        _base(base, bodies)
        info = delta.prepare(target, [original, base], bundle)
        if (info['sha256'] != expected or _digest(bundle) != info['bundle_sha256']
                or delta.apply(bundle, [original, base], Path(tmp)/'check.tar.gz') != info):
            raise ValueError('Input delta failed local round trip')
    return info, pins


def apply(bundle, original, output, pins):
    if len(pins) != len(SOURCES):
        raise ValueError('Wrong circuit parent count')
    bodies = {}
    for (name, source), pin in zip(SOURCES.items(), pins):
        if not re.fullmatch('[1-9][0-9]{0,7}-[a-f0-9]{64}', pin):
            raise ValueError('Invalid circuit parent pin')
        size, digest = pin.split('-')
        path = Path(source)
        if (path.resolve(strict=True) != path or not path.is_file()
                or path.stat().st_size != int(size) or int(size) > LIMIT):
            raise ValueError('Wrong circuit parent path or size')
        with path.open('rb') as f:
            data = delta._read(f, int(size))
            if f.read(1) or sha256(data).hexdigest() != digest:
                raise ValueError('Changed circuit parent')
        bodies[name] = data
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        base = Path(tmp)/'parents.tar.gz'
        _base(base, bodies)
        return delta.apply(bundle, [original, base], output)


def stage_delta(connect, ssh, folder, archive, expected, bases, budget):
    """Call before dual_queue.stage_delta. Return (ssh, None) for a cache miss."""
    import dual_queue as dual
    if not re.fullmatch('/tmp/trace7-[a-f0-9]{24}', folder) or not delta._valid_hash(expected):
        raise ValueError('Invalid target directory or digest')
    original = next((root/'inputs.tar.gz' for root, key in bases if key == LAUNCH), None)
    if original is None:
        return ssh, None
    if dual.plan(original.parent)[1] != LAUNCH or dual.digest(original) != INPUT:
        raise ValueError('Changed E849 input')
    old = directory('inputs') + '/inputs.tar.gz'
    checks = ' && '.join(f'test -f {p} && test ! -L {p}' for p in (old, *SOURCES.values()))
    if dual.execute(ssh, f'test ! -e {folder}/inputs.tar.gz && {checks} && echo cached || true') != 'cached':
        return ssh, None
    with tempfile.TemporaryDirectory() as tmp:
        bundle = Path(tmp)/'members.delta'
        info, pins = prepare(archive, expected, original, bundle)
        files = [HERE/'input_delta.py', HERE/'circuit_delta.py', bundle]
        if sum(p.stat().st_size for p in files) >= info['size']:
            return ssh, None
        hashes = [dual.digest(p) + '  ' + p.name for p in files]
        ssh, sent = dual.stage(connect, ssh, folder, [(p, p.name) for p in files], budget=budget)
        if sent != hashes:
            raise ValueError('Circuit staging mismatch')
        verify = ' && '.join(f"echo '{row}' | sha256sum -c --quiet -" for row in hashes)
        try:
            dual.execute(ssh, f'cd {folder} && {verify} && python -I -B circuit_delta.py ' + ' '.join(pins))
        except RuntimeError:
            return ssh, None
        print('staged circuit delta', info['bundle_size'], 'full', info['size'], flush=True)
        return ssh, [expected + '  inputs.tar.gz']


if __name__ == '__main__':
    original = Path(directory('inputs'))/'inputs.tar.gz'
    if original.resolve(strict=True) != original or not original.is_file() or _digest(original) != INPUT:
        raise ValueError('Missing E849 input')
    apply(Path('members.delta'), original, Path('inputs.tar.gz'), sys.argv[1:])
