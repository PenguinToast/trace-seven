"""Build E546 from the authenticated E542 continuation and E470 optimized trainer."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
import integrated_plan as combined
from ordered_curve_plan import PREFIX
from queue_switch import EXE, ROUNDS, PARENTS, PAST, PAST_SHA, SCRIPTS, SEEDS, SIM, WORKLOADS, job
from segment_plan import control_reference, members, read_plan, windows_json
import span_plan as span
from warm_plan import parent_file, REGISTRATIONS
import switch_overlay

TARGET = Path('.neural/cloud-switch-e546')
WORKERS = (*span.WORKERS[:2], 'queue_switch.py', *span.WORKERS[4:])
PLAN = '1861a72e827b2f08f932565adc12db1234dd8726d1ef360a899c5c5cf0676036'
LAUNCH = '15d648c35db469675dd9674288002c449bb37278413af326f9ed2507c2e9595b'
REFERENCE = '305bd4bfa4503709707b67836a29b2cfccac74ede26fa8429bd09621373beb0b'


def jobs():
    return [job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', '40',
                 '--scratch', parent_file(name), '--past', PAST, '--exe', EXE]) for name in SEEDS]


def rate(source):
    require(digest(source) == span.SCRIPTS['warm_rate.py'], 'Unexpected E542 adapter')
    text = source.decode()
    for before, after in (
        ('from span_parents import PARENTS',
         "from span_parents import PARENTS as BASES\nPARENTS = {name.replace('span-', 'switch-'): "
         "v for name, v in BASES.items()}"),
        (f'SEEDS = {span.SEEDS!r}', f'SEEDS = {SEEDS!r}'),
        ('(240, 384, 12)', '(40, 384, 12)'),
        ('count in (4, 240)', 'count in (4, 40)'),
    ):
        require(text.count(before) == 1, 'Missing E542 hook')
        text = text.replace(before, after)
    compile(text, 'warm_rate.py', 'exec')
    return text.encode()


def source(plan, folder, skip):
    base, lanes, files = read_plan(plan.TARGET)
    require(fingerprint([base, lanes, files]) == plan.PLAN and dual_queue.plan(plan.TARGET)[1] == plan.LAUNCH,
            'Changed source '+plan.TARGET.name)
    members(plan.TARGET, base, files, overlay=folder, replace=skip(files))
    return base, files


def overlay(folder):
    # The two payloads share the E428 model and game code. Import only the
    # accelerated modules. Preserve all other E542 inputs, including the referee.
    keep = {PREFIX+k for k in ('ordered_actor.py', 'ordered_submit.py', 'learning.py', 'ordered_learner.py',
                                'native.py', 'arena.py', 'actor_speed.py', 'actor_compact.py')}
    skip = keep | {parent_file(k) for k in span.SEEDS}
    base, files = source(span, folder, lambda _: skip)
    _, imported = source(combined, folder, lambda items: items.keys()-keep)
    require(keep <= imported.keys() and all(imported[PREFIX+k] == files[PREFIX+k]
            for k in ('inference.py', 'model.py', 'native_forward.py', 'link_reduce.py'))
            and files[EXE] == SIM and files[PAST] == PAST_SHA, 'Incompatible accelerator payload')
    expected = {k: v for k, v in files.items() if k not in skip} | {k: imported[k] for k in keep}
    for k, transform in (('warm_rate.py', rate), ('native.py', switch_overlay.inject)):
        path = folder/PREFIX/k
        data = transform(path.read_bytes())
        path.write_bytes(data)
        expected[PREFIX+k] = digest(data)
    extras = {PREFIX+'switch_overlay.py': (HERE/'switch_overlay.py').read_bytes().replace(b'\r\n', b'\n')}
    for name in SEEDS:
        parent = span.span_parents.parent_bytes(name.replace('switch-', 'span-'))
        require(digest(parent) == PARENTS[name], 'Wrong E475 endpoint')
        extras[parent_file(name)] = parent
    for k, data in extras.items():
        p = folder/k
        p.parent.mkdir(parents=True, exist_ok=True)
        with p.open('xb') as out:
            out.write(data)
        expected[k] = digest(data)
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Wrong switch code')
    return base, expected


def verify(root, base, expected, dest, deals):
    plan, lanes, files = read_plan(root)
    require(plan == dict(base, inputs=plan['inputs'], jobs=jobs()) and lanes == [[k] for k in SEEDS]
            and SEEDS == switch_overlay.SEEDS and files == expected
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Wrong E546 deployment')
    members(root, plan, files, overlay=dest)
    src = dest/'.neural/bounded-ab-source'
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS, 'Wrong switch harness')
    if deals:
        require(len(set(WORKLOADS.values())) == 4, 'Repeated switch stream')
        for label, pin in WORKLOADS.items():
            raw = subprocess.check_output(['bun', src/'bench/rust/policy_probe.ts', '--seed', label,
                                           '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0'])
            rows = json.loads(raw)['rounds']
            require(digest(raw) == pin and len(rows) == 40 and all(row['seed'] == f'{label}/{i}/0'
                    and row['games'] == len(row['pairs']) == 432 for i, row in enumerate(rows))
                    and digest(json.dumps([r['pairs'] for r in rows], separators=(',', ':')).encode())
                    == REGISTRATIONS, 'Unexpected E546 deals')
    pins = dict(plan=fingerprint([plan, lanes, files]), launch=launch, reference=control_reference(src, 'controls.py'),
                files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], launch, pins['reference']) == (PLAN, LAUNCH, REFERENCE), 'E546 pins '+str(pins))
    return pins


def build(check=False, deals=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == p.absolute()
            for p in (TARGET, span.TARGET, combined.TARGET)), 'Expected canonical local packages')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        folder = root/'overlay'
        base, files = overlay(folder)
        if check:
            return verify(TARGET, base, files, Path(tmp)/'check', deals)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in jobs()], files, folder/'bun')
        (root/'lanes.json').write_bytes(windows_json([[k] for k in SEEDS]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, base, files, Path(tmp)/'check', deals)
        folder.rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return pins


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--check', action='store_true')
    p.add_argument('--deals', action='store_true')
    args = p.parse_args()
    print(json.dumps(build(args.check, args.deals)))
