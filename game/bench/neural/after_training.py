"""E699 ordinary Scratch continuation. Use continued_training.py ROOT --after.

Stage the schedules with --stage at any time. --run binds both completed
E689 parents before launching. Omit the mode for readback of this segment.
"""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path

import torch

import continued_source as previous
from native_resume import PORTABLE, _receipt
from stream_fixture import require


ROUNDS = 144
SEEDS = dict(a=1033, b=1039)
PINS = dict(a='18c60b28c87624bda90257558a08075e633cea1f9962f2a92272bebf07f859a7',
            b='d3e9f88570ba3d87b55123d14b863ce6c9f4f99a1d039b0db11796de06c5a748')
CONFIG = dict(after=True, dispatch=False, two_step=False)
SOURCE = Path('.neural/extended-e689')
ORDINARY = dict(extend=True, dispatch=False, two_step=False)
# Only the worker that checked the launch manifest may use its hashes.
_bound = {}


def path(arm):
    return SOURCE/'graph'/(arm+'-graph')/f'{previous.ROUNDS-1:04d}.pt'


def recipe(arm):
    """Derive the exact persisted configuration from the ordinary E689 CLI."""
    from encoder_matched import command
    from native import arguments
    target = path(arm).parent
    args = arguments(command(SOURCE, target.name, target, seeds=previous.SEEDS,
                             iterations=previous.ROUNDS) + ['--carry-adam'])
    return {key: value for key, value in vars(args).items() if key not in PORTABLE}


def endpoint(arm, row):
    """Check immutable bytes against the endpoint in the completed report."""
    rounds = previous.ROUNDS
    raw = path(arm).read_bytes()
    digest = sha256(raw).hexdigest()
    age = row['final_step']
    require(len(row['checkpoints']) == rounds and row['checkpoints'][-1] == digest
            and row['games'] == rounds*432 and type(age) is int
            and age > previous.PARENTS[arm]['adam_steps'], 'Wrong E689 parent or AdamW age')
    state = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
    meta = state['metadata']
    saved = meta['resume']
    slots = state['optimizer']['state']
    require(state['step'] == 2*rounds and meta['games'] == 432*rounds
            and meta['teacher_free'] is saved['teacher_free'] is True
            and meta['profile'] == state['schema']['profile'] == 'manual-compact-9-pass'
            and meta.get('carry_adam') is True and meta.get('shared_encoder') is True
            and not {'two_step_credit', 'reciprocal'} & meta.keys()
            and saved['initial_sha256'] == previous.PARENTS[arm]['checkpoint']
            and saved['next_iteration'] == rounds and saved['workload_sha256'] == previous.PINS[arm]
            and saved['config'] == recipe(arm)
            and len(slots) == 100 and all(float(s['step']) == age for s in slots.values()),
            'Changed E689 ancestry, learning recipe or optimizer')
    _receipt(saved['audit'], rounds-1, dict(seed=f'fresh-689-{arm}/335/0', games=432))
    return dict(checkpoint=digest, update=rounds, adam_steps=age)


def source(*, authenticate=False):
    """The operator checks the entire campaign once. Workers check both endpoints."""
    raw = (SOURCE/'ordinary.log').read_bytes()
    total = json.loads(raw)
    require(total['games'] == previous.ROUNDS*432*2 and set(total['learners']) == set('ab'),
            'Incomplete E689 report')
    if authenticate:
        import continued_training
        verified, _ = continued_training.report(SOURCE, ORDINARY)
        require(total == json.loads(json.dumps(verified, allow_nan=False)), 'Changed E689 report')
    parents = {arm: endpoint(arm, total['learners'][arm]) for arm in 'ab'}
    require(parents['a']['checkpoint'] != parents['b']['checkpoint'], 'Repeated E689 parent')
    return dict(report_sha256=sha256(raw).hexdigest(), parents=parents)


def bind(root):
    """Create once after E689 completes. Never silently rebind an existing plan."""
    proof = source(authenticate=True)
    manifest = root/'parents.json'
    if manifest.exists():
        require(json.loads(manifest.read_bytes()) == proof, 'Changed E699 parent binding')
    else:
        with manifest.open('x', encoding='utf8') as out:
            json.dump(proof, out, allow_nan=False)


def checked(root):
    proof = source()
    require(json.loads((root/'parents.json').read_bytes()) == proof, 'Changed E699 parent binding')
    for arm, record in proof['parents'].items():
        _bound[path(arm).resolve()] = (proof['report_sha256'], record.copy())
    return proof


def parent(checkpoint, initial):
    """Only a verified E689 endpoint can extend the static carry-Adam list."""
    resolved = checkpoint.resolve()
    log = SOURCE/'ordinary.log'
    for arm in 'ab':
        if resolved == path(arm).resolve() and log.is_file():
            if resolved in _bound:
                pin, record = _bound[resolved]
                require(sha256(log.read_bytes()).hexdigest() == pin, 'Changed bound E689 report')
            else:
                # A standalone native invocation has no controller receipt.
                # Rebuild the entire source report before accepting this fork.
                record = source(authenticate=True)['parents'][arm]
            return record.copy() if record['checkpoint'] == initial else None
    return None
