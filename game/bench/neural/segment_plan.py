"""Build the disposable E245 pair locally from the pinned E199b archive.

Run from game/ with python -B bench/neural/segment_plan.py. Use --check
to revalidate an existing package against the same four working scripts.
"""
import argparse
import ast
from hashlib import sha256
import json
import ntpath
import os
from pathlib import Path, PurePosixPath, PureWindowsPath
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from dual_pair_report import ACTOR_LAUNCH, ACTOR_PLAN, SEGMENT_LAUNCH, SEGMENT_PLAN, registrations
from index_replicates import fingerprint
from input_delta import _copy, _input, _members


SOURCE = Path('.neural/cloud-actor-e199b')
TARGET = Path('.neural/cloud-segment-e245')
SCRIPTS = ('submission_bench.py', 'actor_meter.py', 'segment_bench.py', 'catalogue_backward.py')


def read_plan(root):
    return [json.loads((root / name).read_bytes()) for name in ('jobs.json', 'lanes.json', 'files.json')]


def control_reference(folder, module):
    """Recompute the Linux control key from the verified package without importing its worker."""
    tree = ast.parse((folder / 'bench/neural' / module).read_bytes())
    fn, = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == 'reference_hash']
    loop, = [node for node in fn.body if isinstance(node, ast.For)]
    ref = sha256()
    for pattern in ast.literal_eval(loop.iter):
        if PureWindowsPath(pattern).anchor or '..' in PureWindowsPath(pattern).parts:
            raise ValueError('Control dependency outside package')
        for path in sorted(folder.glob(pattern), key=lambda p: PurePosixPath(p.relative_to(folder).as_posix())):
            ref.update(path.relative_to(folder).as_posix().encode() + b'\0')
            ref.update(path.read_bytes().replace(b'\r\n', b'\n') + b'\0')
    return ref.hexdigest()


def members(root, plan, manifest, *, overlay=None, replace=()):
    """Accept only canonical, ordered GNU regular members. Never extract by tar metadata."""
    remaining = manifest.copy()
    aliases = set()
    with _input(root / 'inputs.tar.gz') as (stream, digest, _):
        if digest != plan['inputs']:
            raise ValueError('Changed compressed package')
        for _, item in _members(stream):
            name = item.name
            path = PureWindowsPath(name)
            reserved = ntpath.isreserved(name) if hasattr(ntpath, 'isreserved') else path.is_reserved()
            if (name not in remaining or path in aliases or reserved
                    or not item.isreg() or item.issparse()):
                raise ValueError('Unexpected or duplicate package path')
            aliases.add(path)
            if overlay is None or name in replace:
                actual = _copy(stream, item.size)
            else:
                out = overlay / name
                if not out.resolve().is_relative_to(overlay.resolve()):
                    raise ValueError('Input outside staging directory')
                out.parent.mkdir(parents=True, exist_ok=True)
                with out.open('xb') as f:
                    actual = _copy(stream, item.size, f)
            if remaining.pop(name) != actual:
                raise ValueError('Changed input ' + name)
    if remaining:
        raise ValueError('Incomplete input archive')


def scripts():
    result = {}
    for name in SCRIPTS:
        src = HERE / name
        if src.resolve(strict=True) != src or not src.is_file():
            raise ValueError('Expected regular benchmark script')
        # Preserve exactly the line endings in this frozen package across
        # Git checkouts with different autocrlf settings.
        data = src.read_bytes().replace(b'\r\n', b'\n')
        if name in ('submission_bench.py', 'actor_meter.py'):
            data = data.replace(b'\n', b'\r\n')
        result['.neural/actor-a-source/bench/neural/' + name] = data
    return result


def jobs(base):
    result = []
    for job, order in zip(base['jobs'], ('padding-first', 'segment-first'), strict=True):
        name = job['name'].replace('actor-', 'segment-', 1)
        args = job['args'].copy()
        args[2] = '.neural/' + name
        i = args.index('--actor-order')
        args[i:i+2] = ['--segment-order', order]
        result.append(dict(name=name, args=args, outputs=[args[2]]))
    return result, [[job['name']] for job in result]


def windows_json(value):
    return json.dumps(value, indent=2).replace('\n', '\r\n').encode()


def verify(root, base, manifest, additions):
    plan, lanes, files = read_plan(root)
    expected, groups = jobs(base)
    if (plan != dict(base, inputs=plan['inputs'], jobs=expected) or lanes != groups
            or files != manifest | {k: sha256(v).hexdigest() for k, v in additions.items()}
            or (root / 'jobs.json').read_bytes() != windows_json(plan)
            or (root / 'lanes.json').read_bytes() != windows_json(lanes)):
        raise ValueError('Unexpected benchmark package')
    members(root, plan, files)
    pins, rounds = registrations(root, plan, expected[0]['args'])
    signature, launch = fingerprint([plan, lanes, files]), dual_queue.plan(root)[1]
    if (signature, launch) != (SEGMENT_PLAN, SEGMENT_LAUNCH):
        raise ValueError('Changed frozen segment package or launch payload')
    return dict(plan=signature, launch=launch,
                inputs=plan['inputs'], files=len(files), bytes=(root / 'inputs.tar.gz').stat().st_size,
                pins=pins, games=sum(r['games'] for r in rounds))


def build(check=False):
    if Path.cwd() != HERE.parents[1] or SOURCE.resolve() != Path.cwd() / SOURCE:
        raise ValueError('Run from game/ using the original local source directory')
    base, lanes, manifest = read_plan(SOURCE)
    if fingerprint([base, lanes, manifest]) != ACTOR_PLAN or dual_queue.plan(SOURCE)[1] != ACTOR_LAUNCH:
        raise ValueError('Expected the pinned E199b plan and launcher')
    additions = scripts()
    if check:
        members(SOURCE, base, manifest)
        return verify(TARGET, base, manifest, additions)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp) / TARGET.name
        overlay = root / 'overlay'
        members(SOURCE, base, manifest, overlay=overlay, replace=additions)
        for name, data in additions.items():
            with (overlay / name).open('xb') as out:
                out.write(data)
        pair, groups = jobs(base)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair],
                          manifest.keys() | additions.keys(), overlay / 'bun')
        (root / 'lanes.json').write_bytes(windows_json(groups))
        (root / 'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        result = verify(root, base, manifest, additions)
        overlay.rename(Path(tmp) / 'assembled')
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
