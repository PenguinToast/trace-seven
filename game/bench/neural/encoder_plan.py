"""E416. Compare end-to-end PPO against a frozen compact 9 board encoder.

From game/ with Bun 1.4.4 in PATH run python -B bench/neural/encoder_plan.py
to assemble locally, or --check to verify the already frozen package.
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
import structured_plan as source
from compact_recent_plan import WORKERS as RECENT_WORKERS
from dual_report import digest, require
from index_replicates import fingerprint
from queue_encoder import PAIRS, ROUNDS, SCRIPTS, SEEDS
from segment_plan import control_reference, members, read_plan, windows_json


SOURCE = source.TARGET
TARGET = Path('.neural/cloud-encoder-e416')
BINARY = Path('.neural/linux-e414/trace7-sim')
EXE = '.neural/progress-e414'
SIM = '9522631c25e60726fbb6f8503244036fe5e7becdbf854ffa4fdae8422c5f9bc5'
COMMIT = '2c8acec41201478672413582ae6ed343ab379d53'
NATIVE = source.PREFIX + 'native.py'
WORKERS = (*RECENT_WORKERS[:2], 'queue_encoder.py', *RECENT_WORKERS[2:])
WORKLOADS = {
    'encoder-a': '0084259e2b3d78ba785be3c2785ee4d4b0468a48c077e1a24a1daa2ef4f0f788',
    'encoder-b': 'ec8f1b78ae265763eede586136485a0ca86a3c4f14a4ab4156dd830ac8ba8e01',
}
REGISTRATIONS = source.REGISTRATIONS
REFERENCE = source.REFERENCE
PLAN = '8b124c52971071cddb0316e794988dd2713e25fbb2f1bec8600f263284b1c5c0'
LAUNCH = '0489683bb3453531ced84d7bdc65acb27af81eac609e6d9b22e4bcfdf8f26000'


def jobs(base):
    result = []
    for spec, (name, (_, order)) in zip(base, PAIRS.items(), strict=True):
        root = '.neural/'+name
        args = spec['args']
        require(args[2] == '--run-order' and args[4:10:2] == ['--scratch', '--past', '--exe']
                and args[9] == source.EXE, 'Unexpected E413 input locations')
        cmd = [args[0], root, '--encoder-order', order[0]+'-first', *args[4:9], EXE]
        result.append(dict(name=name, args=cmd, outputs=[root, root+'-controls']))
    return result


def schedules(tree):
    for seed in SEEDS:
        raw = subprocess.check_output(['bun', '--no-env-file', '--no-install',
                                       str(tree/'bench/rust/policy_probe.ts'), '--seed', seed,
                                       '--rounds', str(ROUNDS), '--shards', '1', '--shard', '0'])
        rounds = json.loads(raw)['rounds']
        ordered = json.dumps([r['pairs'] for r in rounds], separators=(',', ':')).encode()
        require(digest(raw) == WORKLOADS[seed] and len(rounds) == ROUNDS and digest(ordered) == REGISTRATIONS,
                'Unexpected E416 schedule')
        for i, r in enumerate(rounds):
            seen = {k for pair in r['pairs'] for d in pair for k in (d['identity'], *d['cards'])}
            require(len(seen) == 613 and r['games'] == len(r['pairs']) == 432 and r['seed'] == f'{seed}/{i}/0',
                    'Missing print or changed registration count')


def verify(root, base, expected, staging):
    plan, lanes, actual = read_plan(root)
    queue = jobs(base['jobs'])
    require(plan == dict(base, inputs=plan['inputs'], jobs=queue) and lanes == [[j['name']] for j in queue]
            and actual == expected and (root/'jobs.json').read_bytes() == windows_json(plan)
            and (root/'lanes.json').read_bytes() == windows_json(lanes)
            and (root/'files.json').read_bytes() == json.dumps(actual, sort_keys=True).encode(),
            'Unexpected E416 orders, settings or file hashes')
    members(root, plan, actual, overlay=staging)
    schedules(staging/source.TREE)
    reference = control_reference(staging/source.TREE, 'controls.py')
    _, launch, payload = dual_queue.plan(root)
    require(tuple(p.name for p in payload[2:]) == WORKERS, 'Wrong encoder worker scripts')
    key = fingerprint([plan, lanes, actual])
    result = dict(plan=key, launch=launch, inputs=plan['inputs'], files=len(actual), reference=reference, simulator=SIM)
    require((key, launch, reference) == (PLAN, LAUNCH, REFERENCE), 'Unexpected E416 pins '+str(result))
    return result


def build(check=False):
    require(Path.cwd() == HERE.parents[1] and all(p.resolve() == p.absolute() for p in (SOURCE, TARGET, BINARY)),
            'Expected game/ and local package paths')
    plan, lanes, files = read_plan(SOURCE)
    require(fingerprint([plan, lanes, files]) == source.PLAN and dual_queue.plan(SOURCE)[1] == source.LAUNCH
            and EXE not in files and files[NATIVE] != SCRIPTS['native.py'] and SEEDS == {'encoder-a': 577, 'encoder-b': 587}
            and ROUNDS == 16, 'Changed E413 inputs or E416 seeds')
    expected = files.copy()
    del expected[source.EXE]
    expected.update({NATIVE: SCRIPTS['native.py'], EXE: SIM})
    require(all(expected[source.PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed training modules')
    if not check and os.path.lexists(TARGET):
        raise FileExistsError(TARGET)
    with tempfile.TemporaryDirectory(dir=TARGET.parent.resolve()) as tmp:
        if check:
            return verify(TARGET, plan, expected, Path(tmp))
        root = Path(tmp)/TARGET.name
        overlay = root/'overlay'
        members(SOURCE, plan, files, overlay=overlay, replace={source.EXE, NATIVE})
        native = subprocess.check_output(['git', 'show', COMMIT+':game/bench/neural/native.py'], cwd=HERE)
        for name, data in ((NATIVE, native), (EXE, BINARY.read_bytes())):
            require(digest(data) == expected[name], 'Changed '+name)
            with (overlay/name).open('xb') as out:
                out.write(data)
        queue = jobs(plan['jobs'])
        cloud_queue.build(root, [dict(j, inputs=[j['args'][0]]) for j in queue], expected, overlay/'bun')
        (root/'lanes.json').write_bytes(windows_json([[j['name']] for j in queue]))
        (root/'jobs.json').write_bytes(windows_json(read_plan(root)[0]))
        overlay.rename(Path(tmp)/'assembled')
        result = verify(root, plan, expected, Path(tmp)/'check')
        root.rename(TARGET)
        return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
