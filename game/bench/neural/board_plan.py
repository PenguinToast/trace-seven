"""E355. Lock joint board-gradient timing to the two verified E349 orders."""
import argparse
from collections.abc import Callable
from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import board_trial
import cloud_queue
import dual_queue
import index_replicates as index
import overlap_menu_plan as prior
from dual_report import require
from overlap_menu_results import summarize
from segment_plan import members, read_plan, windows_json

TARGET = Path('.neural/cloud-board-e355')
PLAN = 'ad46792ebae56f67b5df7227fdb457aabdc30f06a10caaed9d0f25f044d70695'
LAUNCH = '63628bb815950abd0df97618089857453af069f770a6dae7c751f4b727a437f4'
PREFIX = prior.prior.PREFIX
SOURCES = ('board_trial.py', 'board_adjoint.py', 'board_device.py', 'test_board_device.py')
MODEL = '04ba76197971923aa9d725a7f9b04a0e4beb804bcf08bb06f888f26af587d32f'


@dataclass(frozen=True)
class Variant:
    name: str
    arm: str
    target: Path
    plan: str
    launch: str
    sources: tuple[str, ...]
    model: str
    proof: dict
    inject: Callable[[bytes], bytes]


def inject(data):
    import board_adjoint
    return board_adjoint.inject(data)


BOARD = Variant('board', 'joint', TARGET, PLAN, LAUNCH, SOURCES, MODEL, board_trial.PROOF, inject)


def jobs(variant=BOARD):
    specs = [dict(name=f'{variant.name}-{i}', args=[PREFIX + variant.sources[0], '--order', job['args'][-1]], outputs=[])
             for i, job in enumerate(prior.jobs()[0])]
    return specs, [[job['name']] for job in specs]


def verify(root, original, hashes, variant=BOARD):
    plan, groups, files = read_plan(root)
    specs, lanes = jobs(variant)
    require(plan == dict(original, inputs=plan['inputs'], jobs=specs) and groups == lanes and files == hashes
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed gradient package')
    members(root, plan, files)
    key, launch = index.fingerprint([plan, groups, files]), dual_queue.plan(root)[1]
    pins = dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(files))
    require((key, launch) == (variant.plan, variant.launch), 'Unexpected gradient pins ' + str(pins))
    return pins


def build(check=False, variant=BOARD):
    target = variant.target
    require(Path.cwd() == HERE.parents[1] and target.resolve() == Path.cwd()/target, 'Expected game directory')
    original, lanes, files = read_plan(prior.TARGET)
    require(index.fingerprint([original, lanes, files]) == prior.PLAN
            and dual_queue.plan(prior.TARGET)[1] == prior.LAUNCH and files[prior.MODEL] == prior.ADAPTED_SHA,
            'Changed E349 source')
    scripts = {}
    for name in variant.sources:
        path = HERE/name
        require(path.resolve(strict=True) == path and PREFIX+name not in files, 'Unexpected gradient module')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        scripts[PREFIX+name] = data
    hashes = files | {prior.MODEL: variant.model, **{name: sha256(data).hexdigest() for name, data in scripts.items()}}
    if check:
        return verify(target, original, hashes, variant)
    if os.path.lexists(target):
        raise FileExistsError(target)
    with tempfile.TemporaryDirectory(dir=target.parent.resolve()) as tmp:
        root = Path(tmp)/target.name
        overlay = root/'overlay'
        members(prior.TARGET, original, files, overlay=overlay)
        model = overlay/prior.MODEL
        model.write_bytes(variant.inject(model.read_bytes()))
        for name, data in scripts.items():
            with (overlay/name).open('xb') as output:
                output.write(data)
        specs, groups = jobs(variant)
        cloud_queue.build(root, [dict(j, inputs=list(scripts)) for j in specs], files, overlay/'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        result = verify(root, original, hashes, variant)
        overlay.rename(Path(tmp)/'assembled')
        root.rename(target)
        return result


def read_trial(rows, order, slot, samples, variant=BOARD):
    require(len(rows) == 4 and rows[0] == variant.proof, 'Missing exact device proof')
    summary = summarize(rows[1:], order, slot, samples)
    summary['arms'][variant.arm] = summary['arms'].pop('menu')
    summary['order'] = order.replace('menu', variant.arm)
    return summary


def report(attempt, variant=BOARD):
    require(attempt.parent.resolve() == variant.target.resolve(), 'Unexpected gradient plan')
    pins = build(check=True, variant=variant)
    specs, _ = jobs(variant)
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], [j['name'] for j in specs])
    results = []
    for slot, spec in enumerate(specs):
        name = spec['name']
        rows = index.records(attempt, name, receipts[name])
        result = read_trial(rows, spec['args'][-1], slot, attempt/'load.jsonl', variant)
        results.append(dict(archive=receipts[name], **result))
    pooled = {}
    for kind in ('control', variant.arm):
        totals = {k: sum(r['arms'][kind][k] for r in results) for k in
                  ('seconds', 'learning_s', 'ppo_s', 'rollout_s', 'overlap_s', 'outside_s')}
        ref = board_trial.trial.REFERENCE
        pooled[kind] = dict(**totals, games_per_gpu_hour=4*ref['games']*3600/totals['seconds'],
                            decisions_per_gpu_second=4*ref['choices']/totals['seconds'])
    return dict(plan=pins, devices=results, pooled=pooled, preflight=variant.proof,
                note='Repeated workload with separate device preflight. No new training games.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--results', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.results) if args.results else build(args.check), indent=2, allow_nan=False))
