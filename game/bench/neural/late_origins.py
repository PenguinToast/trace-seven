"""E832. Transfer both E219 Scratch endpoints into the E449 compact learner.

From game/ with CPU Torch 2.9.1, use python -IB bench/neural/late_origins.py
--build once. Omit --build for independent, read-only verification. Future
packagers can call parent_bytes('horizon-e') or parent_bytes('horizon-f')
without Torch. Start fresh native AdamW on those weights. Neither a warm
resume nor a conversion from a full evaluation reference is appropriate.
"""
import argparse
from hashlib import file_digest, sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import horizon_inputs as early
import span_parents
import warm_rate

ROOT = Path('.neural/late-origins-e832')
ATTEMPT = Path('.neural/cloud-horizon-e219/attempt-f8e4e7263b2c4bf4aa19de9ae70052e7')
REPORT = '11ea786544089ad688fa01b426b710af684e0ef01b0d368e304d3bc589617034'
WINDOW = Path('.neural/cloud-window-e449/attempt-3e4a4bc1eafa41238e835bbf0d804d74/window-a.tar.gz')
WINDOW_SHA = '7728908430f0a269ebe82cb68037735efb06ca19e9015dcd96ec5646f0e65361'
PROFILE = 'manual-compact-9-pass'
GAMES = 278528
PARENTS = {
    'horizon-e': dict(seed=307, step=78587846, source_adam_steps=100278,
                      archive='3051374e361112dc49e3a3f46e9fc30f91b177eb8edb1a865e131c0bb4507692',
                      source='34d9d9b9e73c5d451c6db64d181a05f939ed70220e4f13ad7a634e64bcf11216',
                      checkpoint='1995d022f1548f1c5190ec69ccf1065ed1ace199b9ea19385b8d78d7029a6208'),
    'horizon-f': dict(seed=311, step=78423964, source_adam_steps=100152,
                      archive='17daedcb1d5297ab262841f5ff761c70452806305a1b6485b62ab1cb1c17d94e',
                      source='8b92b28367415da2c84c703c5d48c35c021386a3f9d32fa50fdeec568559090e',
                      checkpoint='e401ca19dd956c383c2bad7cdd3853a334d45d9a9de2bd395a857feb53bbe07a'),
}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def regular(path):
    require(path.is_file() and path.resolve(strict=True) == path.absolute(), 'Invalid local file '+str(path))
    return path


def member(path, archive, target, pin):
    """Authenticate the archive and exact member before any Torch load."""
    with regular(path).open('rb') as source:
        require(file_digest(source, 'sha256').hexdigest() == archive, 'Wrong terminal archive')
        source.seek(0)
        with tarfile.open(fileobj=source, mode='r|gz') as tar:
            for entry in tar:
                if entry.name == target:
                    require(entry.isreg() and not entry.issparse() and 0 < entry.size <= 48 << 20,
                            'Invalid checkpoint member')
                    raw = tar.extractfile(entry).read()
                    require(sha256(raw).hexdigest() == pin, 'Wrong source checkpoint')
                    return raw
    raise ValueError('Missing '+target)


def target(name):
    return f'.neural/{name}-scratch-base/scratch-{GAMES}.pt'


def verify_campaign():
    import horizon_replicates as horizon
    saved = regular(ATTEMPT/'report-e219.json').read_bytes()
    require(sha256(saved).hexdigest() == REPORT, 'Wrong E219 report')
    report = horizon.report(ATTEMPT.resolve(), regular(ATTEMPT/'campaign.log').resolve(), halves=True)
    require(json.loads(json.dumps(report, allow_nan=False)) == json.loads(saved)
            and report['complete'] and report['parent'] == early.ORIGINS[early.SCRATCH],
            'E219 reproduction failed')
    for trial, (name, pin) in zip(report['trials'], PARENTS.items(), strict=True):
        training = trial['training']
        require(trial['seed'] == name and trial['training_seed'] == pin['seed']
                and report['archives'][name+'-scratch-base'] == pin['archive']
                and training['games'] == GAMES - horizon.START
                and training['checkpoints'][target(name)] == pin['source'], 'Wrong E219 trajectory')


def compact_schema():
    """Recreate E367's exact training transfer and check both ordinary warm controls."""
    import torch
    import model
    raw = member(WINDOW, WINDOW_SHA, '.neural/window-a/scratch.pt', warm_rate.TRANSFER)
    spec = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    base = spec.copy()
    require(base.pop('profile') == PROFILE == warm_rate.PROFILE == model.CURRENT_PROFILE+'-pass',
            'Wrong compact profile')
    # origin checks the original full Scratch digest and E356 wire equivalence.
    initial = early.origin(Path.cwd(), early.SCRATCH, base)
    meta = dict(teacher_free=True, transfer_from=early.ORIGINS[early.SCRATCH], profile=PROFILE)
    early.verify(BytesIO(raw), spec, dict(initial, schema=spec, metadata=meta))
    for name in span_parents.PARENTS:
        _, state = model.load(BytesIO(span_parents.parent_bytes(name)), spec, 'cpu')
        require(state['schema'] == spec and state['config'] == initial['config']
                and state['metadata']['teacher_free'] is True and state['metadata']['profile'] == PROFILE,
                'Different E475 inputs')
    return spec


def transfer(name, state, spec):
    """Keep every original projection, including columns neutralized for full evaluation only."""
    import model
    import torch
    pin = PARENTS[name]
    expected = dict(teacher_free=True, games=GAMES, used_past_style=False, used_past_ice_style=False,
                    belief_mode='shared', progress_schedule=dict(initial=0., fade=253952, start=245760),
                    used_progress=False, used_handicap=False)
    require(state['metadata'] == expected and state['metadata']['teacher_free'] is True
            and state['step'] == pin['step'] and state['config'] == dict(width=192, depth=3, mechanics=True),
            'Changed source architecture, age or ancestry')
    require('profile' not in state['schema'] and spec['profile'] == PROFILE
            and model.same_compact_inputs(dict(state['schema'], profile=PROFILE), spec),
            'Expected full v2 source and equivalent compact inputs')
    params = state['model']
    slots = state['optimizer']['state']
    require(len(params) == len(slots) == 104 and all(s['step'].item() == pin['source_adam_steps']
                                                     for s in slots.values()), 'Wrong source AdamW age')
    require(all(torch.isfinite(t).all() for t in params.values()), 'Nonfinite source parameters')
    # Keep the source vocabulary and a single profile string in Torch's pickle memo.
    schema = dict(state['schema'], encoder=spec['encoder'], profile=PROFILE)
    return dict(step=state['step'], catalog_hash=state['catalog_hash'], config=state['config'], model=params,
                schema=schema, metadata=dict(teacher_free=True, transfer_from=pin['source'], profile=PROFILE))


def receipt(name):
    return dict(PARENTS[name], attempt=ATTEMPT.name, report=REPORT, member=target(name), games=GAMES,
                ancestor=early.ORIGINS[early.SCRATCH], teacher_free=True, profile=PROFILE,
                compact_reference=warm_rate.TRANSFER, optimizer_inherited=False)


def record(name):
    return (json.dumps(receipt(name), sort_keys=True, indent=2)+'\n').encode()


def parent_bytes(name):
    """Lightweight, immutable handoff. No archive replay or pickle import for packaging."""
    pin = PARENTS[name]
    require(regular(ROOT/(name+'.json')).read_bytes() == record(name), 'Changed E832 provenance')
    raw = regular(ROOT/(name+'.pt')).read_bytes()
    require(sha256(raw).hexdigest() == pin['checkpoint'], 'Changed E832 parent')
    return raw


def run(build=False):
    import model
    import native
    import torch
    require(ROOT.resolve() == ROOT.absolute(), 'Expected a checkout-local E832 directory')
    if build:
        require(not ROOT.exists(), 'E832 already exists')
    else:
        require(ROOT.is_dir(), 'Missing E832 inputs')
    verify_campaign()
    spec = compact_schema()
    old = dict(spec, encoder=early.OLD)
    del old['profile']
    outputs = {}
    for name, pin in PARENTS.items():
        raw = member(ATTEMPT/(name+'-scratch-base.tar.gz'), pin['archive'], target(name), pin['source'])
        _, full = model.load(BytesIO(raw), old, 'cpu')
        expected = transfer(name, full, spec)
        if build:
            stream = BytesIO()
            torch.save(expected, stream)
            require(sha256(stream.getvalue()).hexdigest() == pin['checkpoint'], 'Changed Torch serialization')
            outputs[name] = stream.getvalue()
        else:
            outputs[name] = parent_bytes(name)
        early.verify(BytesIO(outputs[name]), spec, expected)
    if build:
        ROOT.mkdir()
        for name, raw in outputs.items():
            with (ROOT/(name+'.pt')).open('xb') as out:
                out.write(raw)
            with (ROOT/(name+'.json')).open('xb') as out:
                out.write(record(name))
    for name in PARENTS:
        require(parent_bytes(name) == outputs[name], 'E832 readback changed')
        args = SimpleNamespace(checkpoint=ROOT/(name+'.pt'), transfer=False)
        net, ancestry = native.initialize(args, spec, 'cpu')
        require(ancestry is True and net.spec == spec, 'Ordinary learner rejected parent')
    return {name: receipt(name) for name in PARENTS}


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    cli.add_argument('--build', action='store_true', help='create the E832 directory once')
    args = cli.parse_args()
    import torch
    torch.set_num_threads(1)
    print(json.dumps(run(args.build), sort_keys=True))
