"""Build the E505 fused board gather from the intact E470 package.

Run gather_plan.py from game/, then --check. With Torch and Bun use
--cpu-smoke WINDOWS_E459 to execute and validate both archived jobs.
"""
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
from index_replicates import fingerprint
import integrated_plan as base
import gather_sum
import queue_gather as trial
from queue_integrated import digest, require
from segment_plan import members, read_plan, windows_json


TARGET = Path('.neural/cloud-gather-e505')
PREFIX = base.PREFIX
NATIVE = '123b315ceaf11bf0bd807307f979503318b2f479ebc109be944bf2f5bcd92f14'
FALLBACK = 'fc281baac67b180cf65746550d3df34fd8d2fa1158be49f74a69861adcdbe84c'
PLAN = '97c3b9c33ca497216dbcb22fd89540a4ef4b2be148013ba05cce62ca3bc80033'
LAUNCH = 'b244b49156f6ac7d2873a24ba4dd99f384e9636903870ae88aaf0b05fb5c762d'


def jobs():
    specs = [dict(name='gather-505-'+suffix, args=[PREFIX+'queue_gather.py', '--slot', str(i)],
                  outputs=[]) for i, suffix in enumerate(('a', 'b'))]
    return specs, [[j['name']] for j in specs]


def inject(raw):
    """Enable fusion only during the ordered PPO passes, after configuring the padding index."""
    require(digest(raw) == NATIVE, 'expected E470 native worker')
    edits = (
        ("    p.add_argument('--ordered-actor',",
         """    p.add_argument('--fused-board-sum', action='store_true', default=argparse.SUPPRESS)
    p.add_argument('--ordered-actor',"""),
        ('        ordered = Ordered(args, resident, teacher_free)',
         """        import gather_sum
        fused = getattr(args, 'fused_board_sum', False)
        if not queued or (args.device == 'cuda' and actor is None):
            raise ValueError('Expected E470 queued PPO and ordered CUDA actor')
        gather = dict(enabled=fused, passes=[])
        ordered = Ordered(args, resident, teacher_free)"""),
        ('                    metrics = ordered.run(epoch, model, opt, sequences, args, rng, rl=True, resident=resident, **options)',
         """                    with gather_sum.use(model) if fused else nullcontext() as counts:
                        metrics = ordered.run(epoch, model, opt, sequences, args, rng, rl=True, resident=resident, **options)
                    if fused:
                        gather['passes'].append(counts)"""),
        ('ordered_ppo=coverage, total_s=total,', 'ordered_ppo=coverage, gather_sum=gather, total_s=total,'),
    )
    source = raw.decode()
    for before, after in edits:
        require(source.count(before) == 1, 'changed native hook')
        source = source.replace(before, after)
    compile(source, 'native.py', 'exec')
    return source.encode()


def probe():
    """Use the E487 full gradient/optimizer checks with a different operation."""
    body = base.read(HERE/'join_probe.py').replace(b'\r\n', b'\n')
    require(digest(body) == '698c41e64aa09a00beb9768fb8cb20fd5006eb0f9348926478dd5f3396ba6da8',
            'changed E487 preflight')
    src = body.decode().split('def main():')[0].replace('join_learner', 'gather_sum')
    # Only the route counts are operation-specific. Compare all tensors
    # through both optimizer steps using the original digest hooks.
    start = src.index('    if treatment:\n        eligible')
    end = src.index("    evidence['coverage'] = record", start)
    src = src[:start] + """    if treatment:
        expected = 0 if record['fallback'] == 'dense' else steps
        require(counts['forward'] == counts['backward'] == counts[device] == expected,
                'Missing fused gradient coverage')
""" + src[end:]
    compile(src, 'gather_probe.py', 'exec')
    return src.encode()


def overlay(folder):
    original, groups, files = read_plan(base.TARGET)
    require(fingerprint([original, groups, files]) == base.PLAN
            and dual_queue.plan(base.TARGET)[1] == base.LAUNCH, 'unverified E470 package')
    members(base.TARGET, original, files, overlay=folder)
    extra = {PREFIX+'gather_probe.py': probe()}
    for name in ('gather_sum.py', 'sparse_projection.py', 'queue_gather.py'):
        body = base.read(HERE/name).replace(b'\r\n', b'\n')
        compile(body, name, 'exec')
        extra[PREFIX+name] = body
    marker = base.read(base.ARCHIVE/(trial.TAPE+'.ready.json'))
    require(digest(marker) == FALLBACK, 'wrong high fan-in update')
    for ext in ('.ready.json', '.json', '.choices.json', '.audit.json'):
        name = trial.TAPE+ext
        data = base.read(base.ARCHIVE/name)
        require(digest(data) == (FALLBACK if ext == '.ready.json' else json.loads(marker)['files'][ext]),
                'wrong accepted tape')
        extra[(trial.base.DATA/name).as_posix()] = data
    extra[PREFIX+'reference_model.py'] = base.read(folder/PREFIX/'model.py')
    require(files.keys().isdisjoint(extra), 'unexpected override')
    expected = dict(files)
    for name, patch in (('native.py', inject), ('model.py', gather_sum.inject)):
        key = PREFIX+name
        data = patch(base.read(folder/key))
        (folder/key).write_bytes(data)
        expected[key] = digest(data)
    for name, data in extra.items():
        with (folder/name).open('xb') as out:
            out.write(data)
        expected[name] = digest(data)
    return original, expected


def verify(root, original, expected):
    config, groups, files = read_plan(root)
    specs, lanes = jobs()
    require(config == dict(original, inputs=config['inputs'], jobs=specs)
            and groups == lanes and files == expected
            and (root/'jobs.json').read_bytes() == windows_json(config)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'changed E505 inputs')
    members(root, config, files)
    pins = dict(plan=fingerprint([config, groups, files]), launch=dual_queue.plan(root)[1],
                inputs=config['inputs'], files=len(files), bytes=(root/'inputs.tar.gz').stat().st_size)
    require((pins['plan'], pins['launch']) == (PLAN, LAUNCH), 'unexpected E505 pins '+str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p for p in (base.TARGET, TARGET)),
            'expected local game/ and study folders')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        folder = root/'overlay'
        original, files = overlay(folder)
        if check:
            return verify(TARGET, original, files)
        specs, groups = jobs()
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in specs], files, folder/'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        pins = verify(root, original, files)
        folder.rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return pins


def smoke(exe):
    from gather_results import verify as check_report
    pins = build(check=True)
    require(digest(base.read(exe)) == trial.base.WINDOWS, 'expected Windows E459')
    config, _, files = read_plan(TARGET)
    results = []
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        members(TARGET, config, files, overlay=Path(tmp))
        for slot, job in enumerate(config['jobs']):
            command = [sys.executable, '-IB', *job['args'], '--cpu-smoke', str(exe.absolute())]
            data = subprocess.check_output(command, cwd=tmp, env=dict(os.environ, CUDA_VISIBLE_DEVICES='-1'))
            result = check_report(slot, [json.loads(r) for r in data.splitlines()], cpu=True)
            require(not result['drift'], 'CPU ordinary and fused arms diverged')
            results.append(result)
    return dict(pins=pins, devices=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--check', action='store_true')
    group.add_argument('--cpu-smoke', type=Path, metavar='WINDOWS_E459')
    args = parser.parse_args()
    print(json.dumps(smoke(args.cpu_smoke) if args.cpu_smoke else build(args.check), allow_nan=False))
