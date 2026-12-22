"""E1243. Expanded CPU policy games under the current Match and a full replay."""
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import catalog_batch as batch
import catalog_transfer
from checkpoint_window import require

RULES = '7e2dbc77259584d865d09c9ea2cc5430e9acac166cdbf6e1c7a371464634c891'


def hash_json(value):
    return sha256(json.dumps(value, sort_keys=True, allow_nan=False).encode()).hexdigest()


def check_rules(rules):
    root = Path(rules).resolve(strict=True)
    files = {p.relative_to(root).as_posix(): sha256(p.read_bytes()).hexdigest()
             for p in root.rglob('*') if p.is_file()}
    require(len(files) == 668 and hash_json(files) == RULES, 'Changed E1243 engine')


def command(bun, rules, name='expanded_catalog'):
    return [Path(bun).resolve(strict=True), '--no-env-file', '--no-install',
            HERE/'offline'/(name+'.ts'), Path(rules).resolve(strict=True)]


def store(path, value):
    with path.open('xb') as f:
        f.write(json.dumps(value, sort_keys=True, allow_nan=False).encode())


def resolve(bun, rules, pairs):
    require(isinstance(pairs, list) and 0 < len(pairs) <= 256, 'Expected literal schedule')
    with TemporaryDirectory() as temp:
        source = Path(temp)/'schedule.json'
        store(source, pairs)
        result = json.loads(subprocess.check_output(
            [*command(bun, rules, 'expanded_round'), '--resolve', source], timeout=120))
    require([p['seed'] for p in result] == [p['seed'] for p in pairs], 'Changed deals')
    return result


def play(bun, rules, pairs, policies, *, label, temperature=1., retry=None, visits=None):
    """Return trajectories only after a separate headless and full Match agree."""
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available()
            and isinstance(label, str) and label and math.isfinite(temperature)
            and 0 < temperature <= 1 and len(pairs) == len(policies) > 0, 'Wrong CPU session')
    check_rules(rules)
    net = policies[0][0]
    require(net.spec['extended_catalog'] == catalog_transfer.EXTENSION, 'Wrong policy')
    ids = {name:i for i, name in enumerate(net.spec['cardIds'], 1)}
    cmd = command(bun, rules, 'expanded_round')
    with TemporaryDirectory() as temp:
        source, tape = Path(temp)/'schedule.json', Path(temp)/'replay.json'
        store(source, pairs)
        with subprocess.Popen([*cmd, '--play', source], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
            try:
                ends, choices, histories = batch.collect(proc, pairs, ids, net, policies=policies,
                                                        label=label, temperature=temperature, retry=retry,
                                                        visits=visits)
                proc.stdin.close()
                require(proc.wait(timeout=30) == 0 and not proc.stdout.read(), 'Unexpected worker exit')
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
        print('Collected', len(ends), 'games', sum(map(len, choices)), 'observations', file=sys.stderr, flush=True)
        store(tape, dict(seeds=[p['seed'] for p in pairs], choices=choices))
        audit = json.loads(subprocess.check_output([*cmd, '--audit', source, tape], timeout=1800))
        require(audit == dict(checked=ends) and json.loads(source.read_bytes()) == pairs,
                'Full referee disagreed')
    check_rules(rules)
    print('Verified', len(ends), 'games', hash_json(ends), file=sys.stderr, flush=True)
    return audit['checked'], choices, histories
