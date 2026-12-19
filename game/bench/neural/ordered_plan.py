"""E406. Combine the E364 and E388 packages under the two E349 orders.

From game/ run python -B bench/neural/ordered_plan.py to assemble, --check
to revalidate or --results ATTEMPT to verify both completed timing receipts.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import board_plan
import cloud_queue
import dual_queue
import index_replicates as index
import link_plan
import ordered_trial
from bag_plan import BAGS
from dual_report import require
from segment_plan import members, read_plan, windows_json


TARGET = Path('.neural/cloud-ordered-e406')
PLAN = 'be0c6591bb601ed7eb46c433ff658a9c7e8ba21a2056219f83956e01a14f3bb4'
LAUNCH = '208d389c38e30412330f5ab14e4f196026eb9a09b03ed40389748f6d7d297e80'
ORDERED = board_plan.Variant('ordered', 'ordered', TARGET, PLAN, LAUNCH, ('ordered_trial.py',),
                             BAGS.model, ordered_trial.PROOF, BAGS.inject)
DRIVER = board_plan.PREFIX + ORDERED.sources[0]
MODEL = link_plan.prior.MODEL
BAG_FILES = {MODEL, *(board_plan.PREFIX + name for name in BAGS.sources[1:])}


def jobs():
    return board_plan.jobs(ORDERED)


def frozen(root, pin):
    plan, lanes, files = read_plan(root)
    require(index.fingerprint([plan, lanes, files]) == pin, 'Changed source plan ' + root.name)
    return plan, files


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == Path.cwd()/p
            for p in (TARGET, link_plan.TARGET, BAGS.target)), 'Expected game directory')
    links, files = frozen(link_plan.TARGET, link_plan.PLAN)
    bags, catalogue = frozen(BAGS.target, BAGS.plan)
    require(files[MODEL] == link_plan.prior.ADAPTED_SHA and files[link_plan.RESIDENT] == link_plan.ADAPTED_SHA
            and catalogue[MODEL] == BAGS.model and BAG_FILES.intersection(files) == {MODEL}
            and DRIVER not in files, 'Unexpected source overlap')
    script = HERE/ORDERED.sources[0]
    require(script.resolve(strict=True) == script, 'Unexpected driver')
    data = script.read_bytes().replace(b'\r\n', b'\n')
    compile(data, DRIVER, 'exec')
    hashes = files | {k: catalogue[k] for k in BAG_FILES} | {DRIVER: sha256(data).hexdigest()}
    if check:
        return board_plan.verify(TARGET, links, hashes, ORDERED)
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        overlay = root/'overlay'
        # Verify both archives completely. Reuse the exact two independently
        # checked module adaptations without executing either injector.
        members(link_plan.TARGET, links, files, overlay=overlay, replace={MODEL})
        members(BAGS.target, bags, catalogue, overlay=overlay, replace=catalogue.keys()-BAG_FILES)
        with (overlay/DRIVER).open('xb') as output:
            output.write(data)
        specs, groups = jobs()
        cloud_queue.build(root, [dict(j, inputs=[DRIVER]) for j in specs], hashes, overlay/'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        result = board_plan.verify(root, links, hashes, ORDERED)
        overlay.rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return result


def report(attempt):
    require(attempt.parent.resolve() == TARGET.resolve(), 'Expected E406')
    pins = build(check=True)
    specs, _ = jobs()
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], [s['name'] for s in specs])
    results = []
    for slot, spec in enumerate(specs):
        name = spec['name']
        rows = index.records(attempt, name, receipts[name])
        result = board_plan.read_trial(rows, spec['args'][-1], slot, attempt/'load.jsonl', ORDERED)
        results.append(dict(archive=receipts[name], **result))
    pooled = {}
    for kind in ('control', ORDERED.arm):
        totals = {k: sum(r['arms'][kind][k] for r in results) for k in
                  ('seconds', 'learning_s', 'ppo_s', 'rollout_s', 'overlap_s', 'outside_s')}
        ref = ordered_trial.trial.REFERENCE
        pooled[kind] = dict(**totals, games_per_gpu_hour=4*ref['games']*3600/totals['seconds'],
                            decisions_per_gpu_second=4*ref['choices']/totals['seconds'])
    return dict(plan=pins, devices=results, pooled=pooled, preflight=ORDERED.proof,
                note='Two concurrent copies per arm and device. Repeated workloads, no new training games.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--results', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.results) if args.results else build(args.check), indent=2, allow_nan=False))
