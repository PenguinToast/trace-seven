"""Build and verify the isolated E254 and E255 timing comparisons from E217."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cloud_queue
import dual_queue
from index_replicates import STUDIES, fingerprint
from segment_plan import members, read_plan, windows_json

SOURCE = Path('.neural/cloud-clock-e217')
REPLAY = Path('.neural/cloud-replay-e255')
EDGES = Path('.neural/cloud-edges-e254')
PREFIX = '.neural/time-a-source/bench/neural/'
# E234, most frequent full-batch readouts in archived C2 round 0. Break ties
# by smaller width. Do not fit menu widths on either new policy capture.
WIDTHS = [16, 24, 8, 32, 15, 78, 31, 23]
ARMS = ['padding', 'cast', 'middle', 'readout', 'both']


def jobs(base, target):
    pair = []
    for slot, job in enumerate(base['jobs']):
        args = job['args']
        if args[0] != PREFIX + 'ppo_clock.py' or args[-2:] != ['--profile-batches', '12']:
            raise ValueError('Unexpected clock arguments')
        if target == REPLAY:
            name = f'replay-a-{slot}'
            cmd = [PREFIX + 'partial_graph.py', *args[1:-2], '--repeat', '2',
                   '--widths', *map(str, WIDTHS), '--arms', *ARMS[1:]]
        elif target == EDGES:
            name = f'edges-a-{slot}'
            cmd = [PREFIX + 'edge_scatter.py', *args[1:-2], '--repeat', '2']
        else:
            raise ValueError('Unknown timing comparison')
        pair.append(dict(name=name, args=cmd, outputs=[]))
    return pair, [[j['name']] for j in pair]


def check(root, base, manifest, extra):
    plan, lanes, files = read_plan(root)
    pair, groups = jobs(base, SOURCE.parent / root.name)
    if (lanes != groups or files != manifest | {k: sha256(v).hexdigest() for k, v in extra.items()}
            or plan != dict(base, inputs=plan['inputs'], jobs=pair)
            or windows_json(plan) != (root/'jobs.json').read_bytes()
            or windows_json(lanes) != (root/'lanes.json').read_bytes()):
        raise ValueError('Unexpected replay package')
    members(root, plan, files)
    signature = fingerprint([plan, lanes, files])
    launch = dual_queue.plan(root)[1]
    if (signature, launch) != STUDIES[root.name]:
        raise ValueError('Replay plan or launch changed')
    return dict(plan=signature, launch=launch, inputs=plan['inputs'], files=len(files),
                bytes=(root/'inputs.tar.gz').stat().st_size)


def build(verify=False, *, target=REPLAY):
    if Path.cwd() != HERE.parents[1] or SOURCE.resolve() != Path.cwd() / SOURCE:
        raise ValueError('Run from game/ using the original E217 folder')
    base, lanes, manifest = read_plan(SOURCE)
    if (fingerprint([base, lanes, manifest]), dual_queue.plan(SOURCE)[1]) != STUDIES[SOURCE.name]:
        raise ValueError('Changed source plan or launch')
    extra = {}
    scripts = {REPLAY: ('partial_graph.py', 'shared_cast.py'), EDGES: ('edge_scatter.py',)}
    for name in scripts[target]:
        path = HERE / name
        if path.resolve(strict=True) != path or not path.is_file() or PREFIX + name in manifest:
            raise ValueError('Expected a new regular benchmark module')
        extra[PREFIX + name] = path.read_bytes().replace(b'\r\n', b'\n')
    if verify:
        members(SOURCE, base, manifest)
        return check(target, base, manifest, extra)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp) / target.name
        overlay = root / 'overlay'
        members(SOURCE, base, manifest, overlay=overlay)
        for name, data in extra.items():
            with (overlay/name).open('xb') as out:
                out.write(data)
        pair, groups = jobs(base, target)
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in pair],
                          manifest.keys() | extra.keys(), overlay / 'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        result = check(root, base, manifest, extra)
        overlay.rename(Path(tmp)/'assembled')
        root.rename(target)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    parser.add_argument('--edges', action='store_true', help='Sparse message routing instead of module replay')
    args = parser.parse_args()
    print(json.dumps(build(args.check, target=EDGES if args.edges else REPLAY), indent=2))
