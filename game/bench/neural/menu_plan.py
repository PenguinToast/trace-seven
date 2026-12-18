"""Freeze E300 from the verified E248/E288 inputs. Run locally from game/ with -B.

Only the two gather sites, paired comparison selector and new disposable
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


def harness(data):
    """Rename E288's paired mode while retaining its independent exact comparisons."""
    if sha256(data).hexdigest() != '72fd55fba3da0a77abef856e6fca484e5d08e7d46f3b644cd23c391e69708179':
        raise ValueError('Expected the E288 comparison harness')
    return (data.replace(b"('padding-first', 'no-prefill-first')", b"('no-prefill-first', 'menu-first')")
            .replace(b"prefill_order == 'no-prefill-first', prefill_order == 'padding-first'",
                     b"menu_order == 'menu-first', menu_order == 'no-prefill-first'")
            .replace(b"'no-prefill' if treated else 'padding'", b"'menu' if treated else 'no-prefill'")
            .replace(b'padding_over_no_prefill', b'no_prefill_over_menu')
            .replace(b'prefill_bench', b'menu_pointer')
            .replace(b'prefill_order', b'menu_order')
            .replace(b'--prefill-order', b'--menu-order')
            .replace(b'prefill_settings', b'menu_settings')
            .replace(b'prefill comparison', b'menu comparison')
            .replace(b'Invalid prefill settings', b'Invalid menu settings')
            .replace(b'actor or prefill runs', b'actor or menu runs')
            .replace(b'Compare PPO allocation prefill', b'Compare menu gradients with PPO prefill off'))


def jobs(base):
    result = []
    for job, order in zip(base['jobs'], MENU_ORDERS, strict=True):
        args = job['args'].copy()
        name = job['name'].replace('prefill-', 'menu-', 1)
        args[2] = '.neural/' + name
        i = args.index('--prefill-order')
        args[i:i+2] = ['--menu-order', order]
        result.append(dict(name=name, args=args, outputs=[args[2]]))
    return result, [[job['name']] for job in result]


def _assemble(root, *, check=False):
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
    worker = HERE / 'menu_pointer.py'
    if worker.resolve(strict=True) != worker or not worker.is_file():
        raise ValueError('Expected regular benchmark source')
    # In check mode, read only the two scripts from the verified archive.
    with tarfile.open(SOURCE / 'inputs.tar.gz', 'r|gz') as bundle:
        inputs = {entry.name: bundle.extractfile(entry).read() for entry in bundle
                  if entry.name in (PREFIX + 'submission_bench.py', PREFIX + 'model.py')}
    if len(inputs) != 2 or any(sha256(data).hexdigest() != files[name] for name, data in inputs.items()):
        raise ValueError('Changed E288 source')
    changes = {
        'submission_bench.py': harness(inputs[PREFIX + 'submission_bench.py']),
        'model.py': menu_pointer.inject(inputs[PREFIX + 'model.py']),
        'menu_pointer.py': worker.read_bytes().replace(b'\r\n', b'\n'),
    }
    for name, data in changes.items():
        if not check:
            (overlay / PREFIX / name).write_bytes(data)
        files[PREFIX + name] = sha256(data).hexdigest()
    pair, groups = jobs(base)
    if check:
        return dict(base, inputs=read_plan(root)[0]['inputs'], jobs=pair), groups, files
    info = cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair], files, overlay / 'bun')
    plan = dict(base, inputs=info['sha256'], jobs=pair)
    (root / 'jobs.json').write_bytes(windows_json(plan))
    (root / 'lanes.json').write_bytes(windows_json(groups))
    return plan, groups, files


def _verify(root, expected):
    import dual_queue
    from dual_pair_report import registrations
    from index_replicates import fingerprint
    from segment_plan import members, read_plan, windows_json

    plan, groups, manifest = expected
    if (root.resolve(strict=True) != root.absolute() or read_plan(root) != list(expected)
            or (root / 'jobs.json').read_bytes() != windows_json(plan)
            or (root / 'lanes.json').read_bytes() != windows_json(groups)):
        raise ValueError('Changed E300 files, commands or lanes')
    members(root, plan, manifest)
    pins, rounds = registrations(root, plan, plan['jobs'][0]['args'])
    result = dict(plan=fingerprint(list(expected)), launch=dual_queue.plan(root)[1],
                  inputs=plan['inputs'], files=len(manifest), bytes=(root / 'inputs.tar.gz').stat().st_size,
                  pins=pins, games=sum(r['games'] for r in rounds))
    if (result['plan'], result['launch']) != (MENU_PLAN, MENU_LAUNCH):
        raise ValueError('Unexpected E300 plan or launch digest')
    return result


def build(check=False):
    if Path.cwd() != HERE.parents[1] or SOURCE.resolve() != Path.cwd() / SOURCE:
        raise ValueError('Run from game/ with the original E288 directory')
    if check:
        return _verify(TARGET, _assemble(TARGET, check=True))
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        work = Path(tmp) / TARGET.name
        result = _verify(work, _assemble(work))
        (work / 'overlay').rename(Path(tmp) / 'assembled')
        work.rename(TARGET)
        return result


if __name__ == '__main__':
    sys.path.insert(0, str(HERE))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
