"""Reuse only authenticated endpoint bytes from a specific completed course.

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
RELAY_LAUNCH = 'e3255095745e6a41dcd809eb59c2c12a3a0c78550c72a1f8c7367190d0a6e3b0'
RELAY_INPUT = '461ae447ab558e666be1484cd3d595ae92280d053ea8c311db0c6b383b58cb6e'
STRIDE_LAUNCH = 'e1ba6264c93b00fd15486dfbbb9feb0905ae0f637d09920e956a4cbb7586f5e1'
STRIDE_INPUT = 'a2350c6e3316d3ffbc4b6ccea18fc078e63a6983c545fbee9b047e35ac90f7e9'
LIMIT = 64 << 20


def directory(slot, launch=LAUNCH):
    return '/tmp/trace7-' + sha256(f'{launch}/{slot}'.encode()).hexdigest()[:24]


SOURCES = {
    f'.neural/study/circuit-{arm}/{name}.pt':
        f'{directory(slot)}/.neural/frontier-{arm}/lane{lane}/0039.pt'
    for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
}
# E851 retains its final update in each device's own workspace, separate
# from the shared input seed. Never accept source paths from a wire bundle.
RELAY_SOURCES = {
    f'.neural/study/relay-{arm}/{name}.pt':
        f'{directory(slot, RELAY_LAUNCH)}/.neural/circuit-{arm}/lane{lane}/0239.pt'
    for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
}


STRIDE_SOURCES = {
    f'.neural/study/stride-{arm}/{name}.pt':
        f'{directory(slot, STRIDE_LAUNCH)}/.neural/relay-{arm}/lane{lane}/0239.pt'
    for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
}


# Forecast uses two of Stride's four endpoints. Credit uses all four,
# including lane 1 on B as lane 1, regardless of the pilot assignment.
STRIDE_END = '97c4fba113d5d1f2233b1f1d485dec53829c234925c626e9509e49863671eeca'
STRIDE_BASE = '4ca68bbbe1bb5be56591afa01c7e0652ad8e2aeccaa50ba8d3f60fdad9604d95'
CREDIT_END = 'c084e494cc3b5da4565a67b08cdc9833cee6298fb9279d6509a48248dd460e7e'
CREDIT_BASE = '90698ce8c4f6bdf80683e4b3f3e27170d05a996d4f20c58b1aa310348e044f70'
CACHE_END = 'c2aa8ac1686813d482cfb0471ff572e9a5776afc8d898769f5b5eac568843bf4'
CACHE_BASE = '55e47265be2d5354a4bd04939e3b50f6c98df53fb6a953c30eea7bea81538487'
SWEEP_END = 'cbae0dfb3d256cf90ee5d7a536973dbfcb726d09cf8c724ad61c0d22842d2c2f'
SWEEP_BASE = '3bf810bf80a4b5150c7a0dd5bef5536258d93f4868e179409dc7243eb7afb013'
SUSTAIN_END = 'b5fce631bb810e76dcbc350856ed1ba0affb67d6640dfc4c784ad56488b557b6'
SUSTAIN_BASE = '97992327e8da14397c609fc7e009a9285c6cbb2d5e4c21fe795be0f57fb483c8'
GROW_END = '36cec8efe6bf52fc3c3b9313440adba97700fd63b273611b4cdcd71b0ccc8dd9'
GROW_BASE = 'b09c291f9aa4c11669e1ee4c393cb604f28ef70704f8a6f85255b7fc2ca27300'
REACH_END = '6a86e15e392992eb885d3e5f7884732215f48b19ceb1b5a5b8f5c9dd1d0480c8'
REACH_BASE = 'a9d1803dcfb51ea32ef364c0e38da363a2cb16ab633a977d904b8b79436c6389'
SUMMIT_END = '4704bad44aa339cd8378109c818bc408f0a6d22121f69edcf30cbfda50c5d1c9'
SUMMIT_BASE = '391e4213eb6a488068241504e5c0108f736528446f49c1ef6df573a93c21c0c1'
ASCENT_END = 'f82969f57967407c186b6d6809e428c7f4860f78465589427fd61658aef609a6'
ASCENT_BASE = '5ac0961ff715f766a32f411bd1cb6f6f8439bf5a91396add1b81d7d0c655ef19'
TRAVERSE_END = 'ab8c7c7f4804b5960e687899cccbcd1be41d7b4107a958c69b7c396c57ae3b49'
TRAVERSE_BASE = '77cf647fccc7496660728736d57d4dca64cfbaec0bf2e1718620f399e3b9a171'
ADVANCE_END = 'a6158b0bd78931c3710196bf9ce67fa9d7e2da108774e643617bcb9503fecc62'
ADVANCE_BASE = '1e24fc99df6fa08ee27bed071509774804c9b7bedf28aac82196388441b59eff'
FORK_SOURCES = {
    'voyage': {
        f'.neural/study/voyage-{arm}/{name}.pt':
            f'{directory(slot, ADVANCE_END)}/.neural/advance-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    # Both planning waves reused these job names. Their launch directories
    # differ from the ordinary course that owns the four continuing learners.
    'advance': {
        f'.neural/study/advance-{arm}/{name}.pt':
            f'{directory(slot, TRAVERSE_END)}/.neural/traverse-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    'cadence': {
        f'.neural/study/cadence-{arm}/parent.pt':
            f'{directory(slot, REACH_END)}/.neural/reach-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'outlook': {
        f'.neural/study/outlook-{arm}/parent.pt':
            f'{directory(slot, SUMMIT_END)}/.neural/summit-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'unroll': {
        f'.neural/study/unroll-{arm}/parent.pt':
            f'{directory(slot, REACH_END)}/.neural/reach-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'sequence': {
        f'.neural/study/sequence-{arm}/parent.pt':
            f'{directory(slot, REACH_END)}/.neural/reach-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'traverse': {
        f'.neural/study/traverse-{arm}/{name}.pt':
            f'{directory(slot, SUMMIT_END)}/.neural/summit-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    'summit': {
        f'.neural/study/summit-{arm}/{name}.pt':
            f'{directory(slot, ASCENT_END)}/.neural/ascent-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    'ascent': {
        f'.neural/study/ascent-{arm}/{name}.pt':
            f'{directory(slot, REACH_END)}/.neural/reach-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    # Reach hands over the worker. Stitch restarts the two lower-rate Grow optimizers.
    'stitch': {
        f'.neural/study/stitch-{arm}/parent.pt':
            f'{directory(slot, GROW_END)}/.neural/grow-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'reach': {
        f'.neural/study/reach-{arm}/{name}.pt':
            f'{directory(slot, GROW_END)}/.neural/grow-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    'grow': {
        f'.neural/study/grow-{arm}/{name}.pt':
            f'{directory(slot, SUSTAIN_END)}/.neural/sustain-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    # Age hands over the worker. All four optimizer states come from Sweep.
    'sustain': {
        f'.neural/study/sustain-{arm}/{name}.pt':
            f'{directory(slot, SWEEP_END)}/.neural/sweep-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    'route': {
        f'.neural/study/route-{arm}/parent.pt':
            f'{directory(slot, SWEEP_END)}/.neural/sweep-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'lag': {
        f'.neural/study/lag-{arm}/parent.pt':
            f'{directory(slot, SWEEP_END)}/.neural/sweep-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'age': {
        f'.neural/study/age-{arm}/parent.pt':
            f'{directory(slot, CACHE_END)}/.neural/cache-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    # E1056 supplies only the lease. Reuse the two separate endpoints on
    # each E1027 device in the original order, including lane 1 on B.
    'sweep': {
        f'.neural/study/sweep-{arm}/{name}.pt':
            f'{directory(slot, CACHE_END)}/.neural/cache-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    # E1047 and E1056 share the lower-rate E991 endpoints (A0, B1).
    # The actor and each pilot's changed sources travel in the sealed delta.
    **{fork: {
        f'.neural/study/{fork}-{arm}/parent.pt':
            f'{directory(slot, CREDIT_END)}/.neural/credit-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    } for fork in ('context', 'placement')},
    # E1010 hands over the lease, but the weights are all from E991.
    'cache': {
        f'.neural/study/cache-{arm}/{name}.pt':
            f'{directory(slot, CREDIT_END)}/.neural/credit-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
    'anchor': {
        f'.neural/study/anchor-{arm}/parent.pt':
            f'{directory(slot, STRIDE_END)}/.neural/stride-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'tempo': {
        f'.neural/study/tempo-{arm}/parent.pt':
            f'{directory(slot, STRIDE_END)}/.neural/stride-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'forecast': {
        f'.neural/study/forecast-{arm}/parent.pt':
            f'{directory(slot, STRIDE_END)}/.neural/stride-{arm}/lane{slot}/0239.pt'
        for slot, arm in enumerate('ab')
    },
    'credit': {
        f'.neural/study/credit-{arm}/{name}.pt':
            f'{directory(slot, STRIDE_END)}/.neural/stride-{arm}/lane{lane}/0239.pt'
        for slot, arm in enumerate('ab') for lane, name in enumerate(('parent', 'lane1'))
    },
}
FORKS = {'cloud-tempo-e983': 'tempo', 'cloud-forecast-e907': 'forecast', 'cloud-credit-e978': 'credit',
         'cloud-credit-e991': 'credit', 'cloud-anchor-e1010': 'anchor', 'cloud-cache-e1027': 'cache',
         'cloud-context-e1047': 'context', 'cloud-placement-e1056': 'placement', 'cloud-sweep-e1100': 'sweep',
         'cloud-age-e1115': 'age', 'cloud-sustain-e1148': 'sustain', 'cloud-lag-e1165': 'lag',
         'cloud-route-e1174': 'route', 'cloud-grow-e1201': 'grow', 'cloud-reach-e1239': 'reach',
         'cloud-stitch-e1259': 'stitch', 'cloud-ascent-e1268': 'ascent', 'cloud-summit-e1293': 'summit',
         'cloud-traverse-e1343': 'traverse', 'cloud-outlook-e1351': 'outlook', 'cloud-advance-e1442': 'advance',
         'cloud-voyage-e1505': 'voyage',
         'cloud-sequence-e1276': 'sequence', 'cloud-unroll-e1278': 'unroll', 'cloud-cadence-e1304': 'cadence'}
ENDPOINT_RUNS = frozenset({'cloud-circuit-e851', 'cloud-relay-e859', 'cloud-stride-e900', *FORKS})


def _route(relay, stride, fork=None):
    if type(relay) is not bool or type(stride) is not bool or (relay and stride):
        raise ValueError('Ambiguous endpoint reuse target')
    if fork is not None:
        if relay or stride or type(fork) is not str or fork not in FORK_SOURCES:
            raise ValueError('Unknown or ambiguous endpoint fork')
        if fork == 'voyage':
            return ADVANCE_END, ADVANCE_BASE, FORK_SOURCES[fork]
        if fork == 'advance':
            return TRAVERSE_END, TRAVERSE_BASE, FORK_SOURCES[fork]
        if fork in ('traverse', 'outlook'):
            return SUMMIT_END, SUMMIT_BASE, FORK_SOURCES[fork]
        if fork == 'summit':
            return ASCENT_END, ASCENT_BASE, FORK_SOURCES[fork]
        if fork in ('ascent', 'sequence', 'unroll', 'cadence'):
            return REACH_END, REACH_BASE, FORK_SOURCES[fork]
        if fork in ('reach', 'stitch'):
            return GROW_END, GROW_BASE, FORK_SOURCES[fork]
        if fork == 'grow':
            return SUSTAIN_END, SUSTAIN_BASE, FORK_SOURCES[fork]
        if fork in ('sustain', 'lag', 'route'):
            return SWEEP_END, SWEEP_BASE, FORK_SOURCES[fork]
        if fork in ('sweep', 'age'):
            return CACHE_END, CACHE_BASE, FORK_SOURCES[fork]
        if fork in ('cache', 'context', 'placement'):
            return CREDIT_END, CREDIT_BASE, FORK_SOURCES[fork]
        return STRIDE_END, STRIDE_BASE, FORK_SOURCES[fork]
    if stride:
        return STRIDE_LAUNCH, STRIDE_INPUT, STRIDE_SOURCES
    if relay:
        return RELAY_LAUNCH, RELAY_INPUT, RELAY_SOURCES
    return LAUNCH, INPUT, SOURCES


def _digest(path):
    with path.open('rb') as f:
        return delta._copy(f, path.stat().st_size)


def parents(target, expected, *, relay=False, stride=False, fork=None):
    """Read only exact named bodies from the verified canonical input."""
    _, _, sources = _route(relay, stride, fork)
    result = {}
    with delta._input(target) as (stream, digest, _):
        if digest != expected:
            raise ValueError('Changed target archive')
        for _, member in delta._members(stream):
            if member.name in sources:
                if not 0 < member.size <= LIMIT:
                    raise ValueError('Invalid circuit parent length')
                result[member.name] = delta._read(stream, member.size)
            else:
                stream.seek(member.size, 1)
    if result.keys() != sources.keys():
        raise ValueError('Expected the exact endpoint set')
    return result


def _base(path, bodies, *, relay=False, stride=False, fork=None):
    _, _, sources = _route(relay, stride, fork)
    if bodies.keys() != sources.keys():
        raise ValueError('Unexpected circuit parent paths')
    # input_delta's canonical GNU tar always has a first member called bun.
    with delta._publish(path, {}) as output:
        with tarfile.open(fileobj=output, mode='w', format=tarfile.GNU_FORMAT) as archive:
            previous = None
            for name in ('bun', *sorted(sources)):
                body = b'' if name == 'bun' else bodies[name]
                archive.addfile(delta._member(name, len(body), previous), io.BytesIO(body))
                previous = name


def prepare(target, expected, original, bundle, *, relay=False, stride=False, fork=None):
    """Check a complete local recompression before any wire transfer."""
    bodies = parents(target, expected, relay=relay, stride=stride, fork=fork)
    _, _, sources = _route(relay, stride, fork)
    pins = [f'{len(body)}-{sha256(body).hexdigest()}' for body in map(bodies.get, sources)]
    with tempfile.TemporaryDirectory(dir=bundle.parent) as tmp:
        base = Path(tmp)/'parents.tar.gz'
        _base(base, bodies, relay=relay, stride=stride, fork=fork)
        info = delta.prepare(target, [original, base], bundle)
        if (info['sha256'] != expected or _digest(bundle) != info['bundle_sha256']
                or delta.apply(bundle, [original, base], Path(tmp)/'check.tar.gz') != info):
            raise ValueError('Input delta failed local round trip')
    return info, pins


def apply(bundle, original, output, pins, *, relay=False, stride=False, fork=None):
    _, _, sources = _route(relay, stride, fork)
    if len(pins) != len(sources):
        raise ValueError('Wrong circuit parent count')
    bodies = {}
    for (name, source), pin in zip(sources.items(), pins):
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
        _base(base, bodies, relay=relay, stride=stride, fork=fork)
        return delta.apply(bundle, [original, base], output)


def stage_delta(connect, ssh, folder, archive, expected, bases, budget):
    """Call before dual_queue.stage_delta. Return (ssh, None) for a cache miss."""
    import dual_queue as dual
    if not re.fullmatch('/tmp/trace7-[a-f0-9]{24}', folder) or not delta._valid_hash(expected):
        raise ValueError('Invalid target directory or digest')
    fork = FORKS.get(archive.parent.name)
    if archive.parent.name not in ENDPOINT_RUNS:
        raise ValueError('Unexpected endpoint reuse target')
    relay = archive.parent.name == 'cloud-relay-e859'
    stride = archive.parent.name == 'cloud-stride-e900'
    launch, prior, sources = _route(relay, stride, fork)
    original = next((root/'inputs.tar.gz' for root, key in bases if key == launch), None)
    if original is None:
        return ssh, None
    if dual.plan(original.parent)[1] != launch or dual.digest(original) != prior:
        raise ValueError('Changed predecessor input')
    old = directory('inputs', launch) + '/inputs.tar.gz'
    checks = ' && '.join(f'test -f {p} && test ! -L {p}' for p in (old, *sources.values()))
    if dual.execute(ssh, f'test ! -e {folder}/inputs.tar.gz && {checks} && echo cached || true') != 'cached':
        return ssh, None
    with tempfile.TemporaryDirectory() as tmp:
        bundle = Path(tmp)/'members.delta'
        info, pins = prepare(archive, expected, original, bundle, relay=relay, stride=stride, fork=fork)
        files = [HERE/'input_delta.py', HERE/'circuit_delta.py', bundle]
        if sum(p.stat().st_size for p in files) >= info['size']:
            return ssh, None
        hashes = [dual.digest(p) + '  ' + p.name for p in files]
        ssh, sent = dual.stage(connect, ssh, folder, [(p, p.name) for p in files], budget=budget)
        if sent != hashes:
            raise ValueError('Circuit staging mismatch')
        verify = ' && '.join(f"echo '{row}' | sha256sum -c --quiet -" for row in hashes)
        try:
            mode = f'--{fork} ' if fork else '--stride ' if stride else '--relay ' if relay else ''
            dual.execute(ssh, f'cd {folder} && {verify} && python -I -B circuit_delta.py ' + mode + ' '.join(pins))
        except RuntimeError:
            return ssh, None
        print('staged circuit delta', info['bundle_size'], 'full', info['size'], flush=True)
        return ssh, [expected + '  inputs.tar.gz']


def main(argv):
    relay = argv[:1] == ['--relay']
    stride = argv[:1] == ['--stride']
    fork = next((k for k in FORK_SOURCES if argv[:1] == ['--'+k]), None)
    launch, prior, _ = _route(relay, stride, fork)
    original = Path(directory('inputs', launch))/'inputs.tar.gz'
    if original.resolve(strict=True) != original or not original.is_file() or _digest(original) != prior:
        raise ValueError('Missing predecessor input')
    pins = argv[1:] if fork or relay or stride else argv
    apply(Path('members.delta'), original, Path('inputs.tar.gz'), pins, relay=relay, stride=stride, fork=fork)


if __name__ == '__main__':
    main(sys.argv[1:])
