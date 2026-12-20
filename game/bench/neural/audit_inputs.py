"""Authenticate E868's two E849 accepted updates and E859 reference.

Run from game/ with python -IB bench/neural/audit_inputs.py E849_ATTEMPT.
Use --check after staging to validate the same inputs without replaying.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion
from dual_report import digest, require
import frontier_plan as plan
import frontier_results
from heads_replicates import receipts
from index_replicates import fingerprint
import published_window
import relay_plan as relay
import relay_reference as reference


ROOT = Path('.neural/audit-e868')
GENERATED = {'bench/rust/'+file for file in ('audit_fast.ts', 'tensor_fast.ts', 'audit_link_rows.ts')}
DIRECT = {'bench/rust/'+file for file in ('audit_direct.ts', 'tensor_direct.ts', 'audit_compact_source.ts')}
DIRECT.add('bench/neural/audit_vocabulary.ts')
CONFIG = dict(extends='../../tsconfig.json', include=[
    '../../bench/rust/audit_compact_bench.ts', '../../bench/rust/audit_link_rows.ts',
    'source/bench/rust/audit_fast.ts', 'source/bench/rust/tensor_fast.ts', 'source/bench/rust/audit_link_rows.ts'])


def inventory(folder, *, generated=frozenset()):
    require(folder.resolve(strict=True) == folder.absolute(), 'Unexpected reference directory')
    files = {}
    for path in folder.rglob('*'):
        require(path.resolve(strict=True) == path.absolute(), 'Unexpected reference link')
        if path.is_file():
            key = path.relative_to(folder).as_posix()
            # Bun creates and checks the exact contents of its own overlays.
            if key not in generated:
                files[relay.FROZEN+key] = digest(path.read_bytes())
    return files


def prepare(attempt, dest, check, *, direct=False):
    config = CONFIG
    if direct:
        config = dict(CONFIG, include=CONFIG['include']+['source/'+f for f in sorted(DIRECT)])
    require(attempt.resolve(strict=True).parent == plan.TARGET.resolve(strict=True), 'Expected E849 attempt')
    proof = receipts(attempt/'campaign.log', attempt, study=frontier_results.protocol())
    for job, (slot, index) in zip(plan.jobs(), [(1, 27), (0, 32)], strict=True):
        name = job['name']
        files, window, sha = published_window.read(attempt, job)
        require(window['terminal'] and sha == proof[name] and window['initial'] == plan.PARENTS[name],
                'Incomplete E849 evidence')
        lane = f'lane{slot}'
        workload = files[lane+'-workload.json']
        require(digest(workload) == plan.WORKLOADS[f'{name}-{slot}'], 'Different E849 schedule')
        stem = f'{lane}/{index:04d}'
        marker = window['markers'][stem]
        *_, counts = actor_promotion.inputs(name, stem, marker, files, json.loads(workload)['rounds'][index],
                                            gates=plan.CROSSOVER)
        for suffix in ('.json', '.choices.json', '.audit.json', '.ready.json'):
            path = dest/(name[-1]+suffix)
            if not check:
                path.write_bytes(files[stem+suffix])
            require(path.resolve(strict=True) == path.absolute() and path.read_bytes() == files[stem+suffix],
                    'Different audit input')
        print(name, stem, marker, counts, flush=True)
        del files
    jobs, lanes, files = relay.read_plan(relay.source.TARGET)
    require(fingerprint([jobs, lanes, files]) == relay.source.PLAN, 'Changed E851 inputs')
    expected = {k: v for k, v in files.items() if k.startswith(relay.FROZEN)}
    expected.update({reference.ARENA: reference.STAGING['arena.py']})
    expected.update({relay.FROZEN+k: v for k, v in relay.SOURCES.items()})
    if not check:
        require(inventory(reference.FROZEN) == expected, 'Changed E859 reference')
        shutil.copytree(reference.FROZEN, dest/'source')
        (dest/'tsconfig.json').write_text(json.dumps(config), encoding='utf8')
    require(inventory(dest/'source', generated=GENERATED | DIRECT if direct else GENERATED) == expected
            and json.loads((dest/'tsconfig.json').read_bytes()) == config, 'Changed audit reference')
    print('Verified reference files', len(expected))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--check', action='store_true')
    cli.add_argument('--direct', action='store_true', help='Stage the isolated E878 comparison against E868')
    args = cli.parse_args()
    if args.direct:
        ROOT = ROOT.with_name('audit-e878')
    require(ROOT.resolve() == ROOT.absolute(), 'Unexpected E868 destination')
    if args.check:
        prepare(args.attempt, ROOT, True, direct=args.direct)
    else:
        require(not os.path.lexists(ROOT), 'Use --check on previously staged inputs')
        with TemporaryDirectory(dir=ROOT.parent) as tmp:
            dest = Path(tmp)/ROOT.name
            dest.mkdir()
            prepare(args.attempt, dest, False, direct=args.direct)
            dest.rename(ROOT)
