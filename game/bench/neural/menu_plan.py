"""Freeze E300 or the E310 verifier comparison (--referee) from the verified E248/E288 inputs. Run locally from game/ with -B.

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


def harness(data, *, referee=False):
    """Rename E288's paired mode while retaining its independent exact comparisons."""
    if sha256(data).hexdigest() != '72fd55fba3da0a77abef856e6fca484e5d08e7d46f3b644cd23c391e69708179':
        raise ValueError('Expected the E288 comparison harness')
    label = b'referee' if referee else b'menu'
    worker = b'referee_bench' if referee else b'menu_pointer'
    purpose = b'independent TS verification' if referee else b'menu gradients'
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


def jobs(base, *, referee=False):
    label = 'referee' if referee else 'menu'
    result = []
    for job, order in zip(base['jobs'], REFEREE_ORDERS if referee else MENU_ORDERS, strict=True):
        args = job['args'].copy()
        name = job['name'].replace('prefill-', label + '-', 1)
        args[2] = '.neural/' + name
        i = args.index('--prefill-order')
        args[i:i+2] = [f'--{label}-order', order]
        result.append(dict(name=name, args=args, outputs=[args[2]]))
    return result, [[job['name']] for job in result]


def _assemble(root, *, check=False, referee=False):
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
    worker = HERE / ('referee_bench.py' if referee else 'menu_pointer.py')
    if worker.resolve(strict=True) != worker or not worker.is_file():
        raise ValueError('Expected regular benchmark source')
    # In check mode, read only the two scripts from the verified archive.
    with tarfile.open(SOURCE / 'inputs.tar.gz', 'r|gz') as bundle:
        inputs = {entry.name: bundle.extractfile(entry).read() for entry in bundle
                  if entry.name in (PREFIX + 'submission_bench.py', PREFIX + 'model.py')}
    if len(inputs) != 2 or any(sha256(data).hexdigest() != files[name] for name, data in inputs.items()):
        raise ValueError('Changed E288 source')
    changes = {
        PREFIX + 'submission_bench.py': harness(inputs[PREFIX + 'submission_bench.py'], referee=referee),
        PREFIX + worker.name: worker.read_bytes().replace(b'\r\n', b'\n'),
    }
    if referee:
        changes.update(referee_files())
    else:
        changes[PREFIX + 'model.py'] = menu_pointer.inject(inputs[PREFIX + 'model.py'])
    for name, data in changes.items():
        if not check:
            (overlay / name).write_bytes(data)
        files[name] = sha256(data).hexdigest()
    pair, groups = jobs(base, referee=referee)
    if check:
        return dict(base, inputs=read_plan(root)[0]['inputs'], jobs=pair), groups, files
    info = cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair], files, overlay / 'bun')
    plan = dict(base, inputs=info['sha256'], jobs=pair)
    (root / 'jobs.json').write_bytes(windows_json(plan))
    (root / 'lanes.json').write_bytes(windows_json(groups))
    return plan, groups, files


def _verify(root, expected, *, referee=False):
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
    if (result['plan'], result['launch']) != expected_ids:
        raise ValueError('Unexpected plan or launch digest ' + str(result))
    return result


def build(check=False, *, referee=False):
    target = REFEREE if referee else TARGET
    if Path.cwd() != HERE.parents[1] or SOURCE.resolve() != Path.cwd() / SOURCE:
        raise ValueError('Run from game/ with the original E288 directory')
    if check:
        return _verify(target, _assemble(target, check=True, referee=referee), referee=referee)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        work = Path(tmp) / target.name
        result = _verify(work, _assemble(work, referee=referee), referee=referee)
        (work / 'overlay').rename(Path(tmp) / 'assembled')
        work.rename(target)
        return result


if __name__ == '__main__':
    sys.path.insert(0, str(HERE))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    parser.add_argument('--referee', action='store_true')
    args = parser.parse_args()
    print(json.dumps(build(args.check, referee=args.referee), indent=2))
