"""E364. Freeze the staged host/server reduction against the two E349 orders.

From game/ run python -B bench/neural/link_plan.py to assemble, --check to
revalidate or --results ATTEMPT to check the two completed GPU receipts.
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
import cloud_queue
import dual_queue
import index_replicates as index
import overlap_menu_plan as prior
from dual_report import require
from overlap_menu_results import summarize
from segment_plan import members, read_plan, windows_json

TARGET = Path('.neural/cloud-links-e364')
PLAN = 'e78ae5aa17ff446400c0df2e11228a0f50b6419b8c5616ea0f3b0e480c3f35f4'
LAUNCH = 'a355ddba6f0201a191ef1269293d37b2df782d450526fac0e48a5cedfb03515f'
ADAPTED_SHA = '9d2085414aa9b65af465a97d1cd710c799894992317eb0e4eac9edb9366ae9a5'
PREFIX = prior.prior.PREFIX
SOURCES = ('link_trial.py', 'link_reduce.py')
RESIDENT = PREFIX + 'resident.py'
ORIGINAL_SHA = 'cdb19dc6ef06508861feb0c6467970036f7663483ceadc24578988342aad186b'


def jobs():
    specs = [dict(name=f'links-{i}', args=[PREFIX + SOURCES[0], '--order', job['args'][-1]], outputs=[])
             for i, job in enumerate(prior.jobs()[0])]
    return specs, [[job['name']] for job in specs]


def verify(root, original, hashes):
    plan, groups, files = read_plan(root)
    specs, lanes = jobs()
    require(plan == dict(original, inputs=plan['inputs'], jobs=specs) and groups == lanes and files == hashes
            and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(groups)
            and (root/'files.json').read_bytes() == json.dumps(files, sort_keys=True).encode(),
            'Changed E364 package')
    members(root, plan, files)
    key, launch = index.fingerprint([plan, groups, files]), dual_queue.plan(root)[1]
    pins = dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(files), resident=files[RESIDENT])
    require((key, launch, files[RESIDENT]) == (PLAN, LAUNCH, ADAPTED_SHA), 'Unexpected E364 pins ' + str(pins))
    return pins


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and TARGET.resolve() == Path.cwd()/TARGET
            and prior.TARGET.resolve() == Path.cwd()/prior.TARGET, 'Expected checkout-local plans in game/')
    original, lanes, files = read_plan(prior.TARGET)
    require(index.fingerprint([original, lanes, files]) == prior.PLAN
            and dual_queue.plan(prior.TARGET)[1] == prior.LAUNCH
            and files[prior.MODEL] == prior.ADAPTED_SHA and files[RESIDENT] == ORIGINAL_SHA,
            'Changed E349 source')
    scripts = {}
    for name in SOURCES:
        path = HERE/name
        require(path.resolve(strict=True) == path and path.is_file() and PREFIX+name not in files,
                'Unexpected E364 module')
        data = path.read_bytes().replace(b'\r\n', b'\n')
        compile(data, name, 'exec')
        scripts[PREFIX+name] = data
    hashes = files | {name: sha256(data).hexdigest() for name, data in scripts.items()}
    if check:
        return verify(TARGET, original, hashes | {RESIDENT: ADAPTED_SHA})
    if os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    import link_trial
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        root = Path(tmp)/TARGET.name
        overlay = root/'overlay'
        members(prior.TARGET, original, files, overlay=overlay)
        resident = overlay/RESIDENT
        data = link_trial.inject(resident.read_bytes())
        hashes[RESIDENT] = sha256(data).hexdigest()
        require(hashes[RESIDENT] != ORIGINAL_SHA, 'Missing E364 resident adaptation')
        resident.write_bytes(data)
        for name, data in scripts.items():
            with (overlay/name).open('xb') as output:
                output.write(data)
        specs, groups = jobs()
        cloud_queue.build(root, [dict(j, inputs=list(scripts)) for j in specs], files, overlay/'bun')
        (root/'lanes.json').write_bytes(windows_json(groups))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        result = verify(root, original, hashes)
        overlay.rename(Path(tmp)/'assembled')
        root.rename(TARGET)
        return result


def read_trial(rows, order, slot, samples):
    import link_trial
    require(len(rows) == 4 and rows[0] == link_trial.PROOF, 'Missing exact device proof')
    summary = summarize(rows[1:], order, slot, samples)
    summary['arms']['links'] = summary['arms'].pop('menu')
    summary['order'] = order.replace('menu', 'links')
    return summary


def report(attempt):
    require(attempt.parent.resolve() == TARGET.resolve(), 'Expected E364')
    pins = build(check=True)
    import link_trial
    specs, _ = jobs()
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], [j['name'] for j in specs])
    results = []
    for slot, spec in enumerate(specs):
        name = spec['name']
        rows = index.records(attempt, name, receipts[name])
        result = read_trial(rows, spec['args'][-1], slot, attempt/'load.jsonl')
        results.append(dict(archive=receipts[name], **result))
    pooled = {}
    for kind in ('control', 'links'):
        totals = {k: sum(r['arms'][kind][k] for r in results) for k in
                  ('seconds', 'learning_s', 'ppo_s', 'rollout_s', 'overlap_s', 'outside_s')}
        ref = link_trial.trial.REFERENCE
        pooled[kind] = dict(**totals, games_per_gpu_hour=4*ref['games']*3600/totals['seconds'],
                            decisions_per_gpu_second=4*ref['choices']/totals['seconds'])
    return dict(plan=pins, devices=results, pooled=pooled, preflight=link_trial.PROOF,
                note='Repeated workload with separate device preflight. No new training games.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--results', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.results) if args.results else build(args.check), indent=2, allow_nan=False))
