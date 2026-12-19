"""Freeze E300, E310 (--referee), E331 (--socket) or E341 (--early) from the verified E248/E288 inputs. Run locally from game/ with -B.

In E300 only the two gather sites, paired comparison selector and new disposable
worker differ. No runtime source rewriting. Use --check to revalidate.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
SOURCE = Path('.neural/cloud-prefill-e248')
TARGET = Path('.neural/cloud-menu-e300')
PREFIX = '.neural/actor-a-source/bench/neural/'
MENU_PLAN = '46805026636061b0389c1244b0ad75ec04df61d48dfe8c9f8275358b9ce63cdc'
MENU_LAUNCH = '8547d89374d6aa03e02233de705723b11b23779dffa7017c2a1224be4256341b'
MENU_ORDERS = {'no-prefill-first': ('no-prefill', 'menu'), 'menu-first': ('menu', 'no-prefill')}


REFEREE = Path('.neural/cloud-referee-e310')
REFEREE_PLAN = 'f6c2224e67a7225499ace8e5b935957be04dbf397fb6a220df6334d9e87c73bc'
REFEREE_LAUNCH = '68dc3e871e1207f3be6e03da51b557ab238d9dbf5d4299cc614c1e5d1ad45837'
REFEREE_ORDERS = {'no-prefill-first': ('no-prefill', 'referee'), 'referee-first': ('referee', 'no-prefill')}


SOCKET = Path('.neural/cloud-socket-e331')
SOCKET_PLAN = 'f5bcde3ab582be03d3846905f3c709efb264c369a756371e290dd69651564927'
SOCKET_LAUNCH = 'f52e46e46c9a2da3805b241b6063e6e451411c742be96be7a5e27c0daecb2007'
SOCKET_ORDERS = {'no-prefill-first': ('no-prefill', 'socket'), 'socket-first': ('socket', 'no-prefill')}


EARLY = Path('.neural/cloud-early-e341')
EARLY_PLAN = '67349ebe51d49ea8309bef406840b71c451cbc8895a07c51e3b289d3aae47590'
EARLY_LAUNCH = 'a1422988067769b0d944fd0b9db1775fd7865816ff8088cd1b7828148ee10386'
EARLY_ORDERS = {'no-prefill-first': ('no-prefill', 'early'), 'early-first': ('early', 'no-prefill')}


def referee_files():
    # Package the exact two files measured in E308, alongside E248's
    # original implementation. All imports other than tensor stay intact.
    import subprocess
    src = PREFIX.removesuffix('bench/neural/')
    changes = {}
    for name in ('engine/match.ts', 'bench/rust/audit.ts', 'bench/rust/tensor.ts'):
        data = subprocess.check_output(['git', 'show', 'd817edb2:game/' + name], cwd=HERE)
        if name == 'bench/rust/audit.ts':
            if data.count(b"from './tensor.ts'") != 1:
                raise ValueError('Unexpected auditor import')
            data = data.replace(b"from './tensor.ts'", b"from './tensor_fast.ts'")
        if name.startswith('bench/'):
            name = name.replace('.ts', '_fast.ts')
        changes[src + name] = data
    return changes


def harness(data, *, referee=False, socket=False, early=False):
    """Rename E288's paired mode while retaining its independent exact comparisons."""
    if sha256(data).hexdigest() != '72fd55fba3da0a77abef856e6fca484e5d08e7d46f3b644cd23c391e69708179':
        raise ValueError('Expected the E288 comparison harness')
    if sum((referee, socket, early)) > 1:
        raise ValueError('Choose only one intervention')
    label = b'early' if early else b'socket' if socket else b'referee' if referee else b'menu'
    worker = b'early_bench' if early else b'socket_bench' if socket else b'referee_bench' if referee else b'menu_pointer'
    purpose = (b'early inference' if early else b'Linux policy output transport' if socket else
               b'independent TS verification' if referee else b'menu gradients')
    return (data.replace(b"('padding-first', 'no-prefill-first')", b"('no-prefill-first', '" + label + b"-first')")
            .replace(b"prefill_order == 'no-prefill-first', prefill_order == 'padding-first'",
                     label + b"_order == '" + label + b"-first', " + label + b"_order == 'no-prefill-first'")
            .replace(b"'no-prefill' if treated else 'padding'", b"'" + label + b"' if treated else 'no-prefill'")
            .replace(b'padding_over_no_prefill', b'no_prefill_over_' + label)
            .replace(b'prefill_bench', worker)
            .replace(b'prefill_order', label + b'_order')
            .replace(b'--prefill-order', b'--' + label + b'-order')
            .replace(b'prefill_settings', label + b'_settings')
            .replace(b'prefill comparison', label + b' comparison')
            .replace(b'Invalid prefill settings', b'Invalid ' + label + b' settings')
            .replace(b'actor or prefill runs', b'actor or ' + label + b' runs')
            .replace(b'Compare PPO allocation prefill', b'Compare ' + purpose + b' with PPO prefill off'))


def jobs(base, *, referee=False, socket=False, early=False):
    label = 'early' if early else 'socket' if socket else 'referee' if referee else 'menu'
    orders = EARLY_ORDERS if early else SOCKET_ORDERS if socket else REFEREE_ORDERS if referee else MENU_ORDERS
    result = []
    for job, order in zip(base['jobs'], orders, strict=True):
        args = job['args'].copy()
        name = job['name'].replace('prefill-', label + '-', 1)
        args[2] = '.neural/' + name
        i = args.index('--prefill-order')
        args[i:i+2] = [f'--{label}-order', order]
        result.append(dict(name=name, args=args, outputs=[args[2]]))
    return result, [[job['name']] for job in result]


def early_files(inputs):
    '''Port only the submission hooks into the frozen E288 actor, at build time.'''
    def local(name):
        src = HERE / name
        if src.resolve(strict=True) != src or not src.is_file():
            raise ValueError('Unexpected early actor source')
        return src.read_bytes().replace(b'\r\n', b'\n')

    changes = {PREFIX + name: local(name) for name in ('early_frame.py', 'early_bench.py', 'frame_stage.py')}
    binary = Path('.neural/linux-e341/libframe_pack.so')
    if binary.resolve(strict=True) != binary.absolute() or not binary.is_file():
        raise ValueError('Expected a regular Linux packer')
    library = binary.read_bytes()
    if sha256(library).hexdigest() != '83f99d2ed588d2fd3f09c27dcd24a11b449df6fb022ee29488cd597b7a50ae35':
        raise ValueError('Changed frame packer')
    changes['.neural/libframe_pack.so'] = library

    def inject(name, edits):
        path = PREFIX + name
        data = inputs[path]
        for old, new in edits:
            if data.count(old) != 1:
                raise ValueError('Changed early submission anchor in ' + name)
            data = data.replace(old, new)
        compile(data, name, 'exec')
        changes[path] = data

    # This snapshot predates the optional list transport. Its primary
    # already contains every board and menu, including both registrations.
    before = b'        seen, pending, deferred = set(), [], []'
    inject('native.py', [(b'self.keep_frame = keep_frame', b'self.keep_frame = keep_frame\n        self.on_frame = None'),
                         (before, b'        if n and self.on_frame is not None:\n'
                                  b'            self.on_frame(bytes(header), buf)\n' + before)])
    current = local('arena.py')

    def section(start, stop):
        a = current.index(start)
        return current[a:current.index(stop, a)]

    old = b"        memory = Forward(networks['net'], graphs['net'] if graphs else None, len(jobs), optimized=True)\n"
    enter = b'        sim = stack.enter_context(simulator(command, config, jobs, pool))\n'
    end = b'        if pipeline and delayed is not None:'
    inject('arena.py', [
        (b'pinned_readback=False, pipeline=False) ->', b'pinned_readback=False, pipeline=False, early_frame=None) ->'),
        (old, section(b'        if early_frame is None:', b'        if pinned_readback:')),
        (enter, section(enter, b'        drain = ')),
        (end, section(b'        if early_frame is not None:\n            if memory.pending', end) + end)])
    # Captures can now precede _decide. Count from the prior dispatch
    # boundary in both arms to keep first-use charges in the same band.
    boundary = b'        previous = len(graph.entries) if graph else 0'
    inject('actor_bench.py', [
        (b'    decide = arena._decide', b'    decide = arena._decide\n' + boundary[4:]),
        (b'\n' + boundary, b'\n        nonlocal previous'),
        (b'        return answer', boundary + b'\n        return answer')])
    return changes


def _assemble(root, *, check=False, referee=False, socket=False, early=False):
    import cloud_queue
    import dual_queue
    from dual_pair_report import PREFILL_PLAN, PREFILL_LAUNCH
    from index_replicates import fingerprint
    import menu_pointer
    from segment_plan import members, read_plan, windows_json

    base, lanes, files = read_plan(SOURCE)
    if fingerprint([base, lanes, files]) != PREFILL_PLAN or dual_queue.plan(SOURCE)[1] != PREFILL_LAUNCH:
        raise ValueError('Changed E288 inputs or launcher')
    overlay = root / 'overlay'
    members(SOURCE, base, files, overlay=None if check else overlay)
    worker = HERE / ('referee_bench.py' if referee or socket or early else 'menu_pointer.py')
    if worker.resolve(strict=True) != worker or not worker.is_file():
        raise ValueError('Expected regular benchmark source')
    required = {PREFIX + 'submission_bench.py', PREFIX + 'model.py'}
    if early:
        required.update(PREFIX + k for k in ('native.py', 'arena.py', 'actor_bench.py'))
    with tarfile.open(SOURCE / 'inputs.tar.gz', 'r|gz') as bundle:
        inputs = {entry.name: bundle.extractfile(entry).read() for entry in bundle
                  if entry.name in required}
    if inputs.keys() != required or any(sha256(data).hexdigest() != files[name] for name, data in inputs.items()):
        raise ValueError('Changed E288 source')
    changes = {
        PREFIX + 'submission_bench.py': harness(inputs[PREFIX + 'submission_bench.py'], referee=referee, socket=socket, early=early),
        PREFIX + worker.name: worker.read_bytes().replace(b'\r\n', b'\n'),
    }
    if referee or socket or early:
        changes.update(referee_files())
        if early:
            changes.update(early_files(inputs))
        if socket:
            bridge = HERE / 'socket_bench.py'
            if bridge.resolve(strict=True) != bridge or not bridge.is_file():
                raise ValueError('Expected regular transport benchmark source')
            changes[PREFIX + bridge.name] = bridge.read_bytes().replace(b'\r\n', b'\n')
    else:
        changes[PREFIX + 'model.py'] = menu_pointer.inject(inputs[PREFIX + 'model.py'])
    for name, data in changes.items():
        if not check:
            (overlay / name).write_bytes(data)
        files[name] = sha256(data).hexdigest()
    pair, groups = jobs(base, referee=referee, socket=socket, early=early)
    if check:
        return dict(base, inputs=read_plan(root)[0]['inputs'], jobs=pair), groups, files
    info = cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair], files, overlay / 'bun')
    plan = dict(base, inputs=info['sha256'], jobs=pair)
    (root / 'jobs.json').write_bytes(windows_json(plan))
    (root / 'lanes.json').write_bytes(windows_json(groups))
    return plan, groups, files


def _verify(root, expected, *, referee=False, socket=False, early=False):
    import dual_queue
    from dual_pair_report import registrations
    from index_replicates import fingerprint
    from segment_plan import members, read_plan, windows_json

    plan, groups, manifest = expected
    if (root.resolve(strict=True) != root.absolute() or read_plan(root) != list(expected)
            or (root / 'jobs.json').read_bytes() != windows_json(plan)
            or (root / 'lanes.json').read_bytes() != windows_json(groups)):
        raise ValueError('Changed benchmark files, commands or lanes')
    members(root, plan, manifest)
    pins, rounds = registrations(root, plan, plan['jobs'][0]['args'])
    result = dict(plan=fingerprint(list(expected)), launch=dual_queue.plan(root)[1],
                  inputs=plan['inputs'], files=len(manifest), bytes=(root / 'inputs.tar.gz').stat().st_size,
                  pins=pins, games=sum(r['games'] for r in rounds))
    expected_ids = (REFEREE_PLAN, REFEREE_LAUNCH) if referee else (MENU_PLAN, MENU_LAUNCH)
    if early:
        expected_ids = EARLY_PLAN, EARLY_LAUNCH
    if socket:
        expected_ids = SOCKET_PLAN, SOCKET_LAUNCH
    if (result['plan'], result['launch']) != expected_ids:
        raise ValueError('Unexpected plan or launch digest ' + str(result))
    return result


def build(check=False, *, referee=False, socket=False, early=False):
    if sum((referee, socket, early)) > 1:
        raise ValueError('Conflicting comparison settings')
    target = EARLY if early else SOCKET if socket else REFEREE if referee else TARGET
    if Path.cwd() != HERE.parents[1] or SOURCE.resolve() != Path.cwd() / SOURCE:
        raise ValueError('Run from game/ with the original E288 directory')
    if check:
        return _verify(target, _assemble(target, check=True, referee=referee, socket=socket, early=early), referee=referee, socket=socket, early=early)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        work = Path(tmp) / target.name
        result = _verify(work, _assemble(work, referee=referee, socket=socket, early=early), referee=referee, socket=socket, early=early)
        (work / 'overlay').rename(Path(tmp) / 'assembled')
        work.rename(target)
        return result


if __name__ == '__main__':
    sys.path.insert(0, str(HERE))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    kind = parser.add_mutually_exclusive_group()
    kind.add_argument('--referee', action='store_true')
    kind.add_argument('--socket', action='store_true')
    kind.add_argument('--early', action='store_true')
    args = parser.parse_args()
    print(json.dumps(build(args.check, referee=args.referee, socket=args.socket, early=args.early), indent=2))
