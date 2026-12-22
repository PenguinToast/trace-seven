"""E1366. Build the two-round learner from the authenticated Traverse sources.

This is an operator module. Never import a worker's Torch modules, load
model weights, or replace the running course. All changed bytes go to
a separate payload. Keep both existing referee source trees intact.
"""
import ast
import json
from hashlib import sha256
from pathlib import Path
import tarfile
from textwrap import indent

from checkpoint_window import regular, require
import fork_assignment
import fork_receipt


HERE = Path(__file__).resolve().parent
WINDOWS = '6abb908f2d794b2db6c8a73096ad5c85e88e22e3a598789de38030cf4213d68f'
LINUX = '5459d632ede9e7a6d131e4e27803c21aabab92cb540c9047a6cc9eda72f6edcd'
EXE = '.neural/progress-e1366'
PRIVATE = '.neural/fork-source/'
FROZEN = {
    'native.py': 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67',
    'arena.py': 'f074ad15e6cab1585301b8f424f8412d2fe3bc076454efc6d681746f1c3792ed',
}


def digest(data):
    return sha256(data).hexdigest()


def source(name):
    return regular(HERE/name).read_text(encoding='utf8')


def definitions(name, *names):
    """Package only pure functions. Calibration/training fixtures stay off the worker."""
    text = source(name+'.py')
    nodes = {n.name: n for n in ast.parse(text).body if isinstance(n, ast.FunctionDef)}
    lines = text.splitlines(keepends=True)
    return '\n'.join(''.join(lines[min([n.lineno]+[x.lineno for x in n.decorator_list])-1:n.end_lineno])
                     for n in (nodes[k] for k in names))


def primitives():
    drift = source('actor_drift.py')
    require(drift.count('DRAWS = 1 << 24\n') == 1, 'Changed random draw width')
    return '\n'.join(['''from collections import Counter
from functools import cache
from inspect import getsource
from struct import pack
from textwrap import dedent
from types import FunctionType
import numpy as np

DRAWS = 1 << 24
''', definitions('checkpoint_window', 'require'), definitions('actor_drift', 'cuts'),
        definitions('plan_features', 'main_menu'), definitions('fork_race', 'bucket', 'identities'),
        definitions('circuit_gate', '_adapt'), definitions('span_window', '_bind')])


def replace(text, old, new):
    require(text.count(old) == 1, 'Unexpected worker hook '+old)
    return text.replace(old, new)


def arena(text):
    text = replace(text, 'record_order=False, early_frame=None)', 'record_order=False, early_frame=None, sample_observer=None)')
    text = replace(text, 'past_corp_temperature=1., defer_answer=False):',
                   'past_corp_temperature=1., defer_answer=False, observe=None):')
    text = replace(text, '        sim = stack.enter_context(simulator(command, config, jobs, pool))',
                   '''        sim = stack.enter_context(simulator(command, config, jobs, pool))
        observe = None
        if sample_observer is not None:
            if pipeline or pinned_readback or early_frame or not packed_rollout or config.get('refinement') or not record or not sample:
                raise ValueError('Unexpected planning actor profile')
            observe = sample_observer.bind(sim)''')
    text = replace(text, 'readback=readback, past_corp_temperature=past_corp_temperature)',
                   'readback=readback, past_corp_temperature=past_corp_temperature, observe=observe)')
    return replace(text, '        for i, move in zip(indices, moves):',
                   '''        if observe is not None:
            if not keep or len(indices) != len(batch) or temperature != 1.:
                raise ValueError('Expected a single self-play policy')
            observe(batch, memory, output, width, moves)
        for i, move in zip(indices, moves):''')


def native(text):
    text = replace(text, 'from arena import play', 'from planning_arena import play')
    text = replace(text, '    treatment["warm_rate"] = warm', '''    treatment["warm_rate"] = warm
    import fork_learner
    planning = treatment['planning'] = fork_learner.assignment(args, warm)''')
    text = replace(text, '        with verifier as audit:', '''        observer = fork_learner.capture(planning, info, i)
        with verifier as audit:''')
    text = replace(text, 'simulator=sim, graphs=graphs, packed_rollout=packed_rollout,',
                   'simulator=sim, graphs=graphs, packed_rollout=packed_rollout, sample_observer=observer,')
    text = replace(text, 'simulator=retry, graphs=graphs,', 'simulator=retry, graphs=graphs, sample_observer=observer,')
    text = replace(text, '        from stream_epoch import prepare', '''        targets, plan_report = fork_learner.prepare(
            observer, planning, sim, results, checked, sequences, model, graphs, args)
        del observer
        from stream_epoch import prepare''')
    start = text.index('            for pass_index in range(args.epochs):')
    stop = text.index('        finally:', start)
    body = text[start:stop]
    require(body.count('ordered.run(') == 1, 'Missing two PPO passes')
    text = replace(text, body, "            with fork_learner.objective(targets, planning['mode'], device):\n"
                   + indent(body, '    '))
    text = replace(text, '        del ordered, resident, population', '        del ordered, resident, population, targets')
    return replace(text, 'dict(warm_rate=warm, shared=shared,', 'dict(warm_rate=warm, shared=shared, planning=plan_report,')


def sources():
    """The normal observer path and full history replay share the original policy sampler."""
    batch = '''import numpy as np
import torch
import fork_coupling
import fork_wire
from fork_primitives import require
from native_forward import Forward

''' + definitions('fork_rehearsal', 'raw') + '\n' + definitions('fork_batch', 'plan', 'attempt')
    batch = replace(replace(batch, 'pilot.raw(', 'raw('), 'pilot.base.Forward(', 'Forward(')
    files = {'fork_primitives.py': primitives(), 'fork_batch.py': batch}
    for suffix in ('arena', 'coupling', 'history', 'learner', 'resume', 'surrogate', 'update', 'wire'):
        name = 'fork_'+suffix+'.py'
        raw = source(name)
        for dependency in ('checkpoint_window', 'actor_drift', 'plan_features', 'fork_race', 'circuit_gate', 'span_window'):
            raw = raw.replace('from '+dependency+' import ', 'from fork_primitives import ')
        if suffix == 'wire':
            raw = replace(raw, "Path(__file__).resolve().parent/'offline/fork_verify.ts'",
                          "Path('.neural/fork-source/fork_verify.ts').resolve(strict=True)")
        files[name] = raw
    return files


def settings(data, wave):
    require(type(wave) is int and wave in (0, 1) and data['launch'] == fork_assignment.LAUNCH
            and digest(json.dumps(data, sort_keys=True, separators=(',', ':'), allow_nan=False).encode())
            == fork_assignment.PIN,
            'Expected a matched wave')
    require(fork_receipt.INITIAL == {r['learner']: fork_receipt.initial(r['initial']) for r in data['rows']}
            and fork_receipt.PIN == fork_assignment.PIN and fork_receipt.ORDER == fork_assignment.ORDER,
            'Changed first rollout commitments')
    arms = {}
    for row in data['rows']:
        rec = row['settings']
        arms[row['learner']] = (row['order'][wave], rec['seed'], rec['rate'],
                               rec['parent']['checkpoint'], rec['workload'])
    require(len(arms) == 4 and sorted(v[0] for v in arms.values()) == ['paired']*2+['single']*2,
            'Unbalanced treatment allocation')
    return ''.join(f'{name} = {value!r}\n' for name, value in dict(
        PIN=fork_assignment.PIN, WAVE=wave, ARMS=arms, EXE=EXE, WINDOWS=WINDOWS, LINUX=LINUX).items())


def compiled(data, wave, originals):
    files = sources()
    files['fork_settings.py'] = settings(data, wave)
    for name, builder in (('arena.py', arena), ('native.py', native)):
        require(digest(originals[name]) == FROZEN[name], 'Changed Traverse source '+name)
        # The original arena is part of the frozen evaluation fingerprint.
        output = 'planning_arena.py' if name == 'arena.py' else name
        files[output] = builder(originals[name].decode())
    for name, text in files.items():
        compile(text, name, 'exec')
    return {name: text.encode() for name, text in files.items()}


def extra():
    binary = regular(Path('.neural/linux-fork-e1366/trace7-sim').absolute()).read_bytes()
    require(digest(binary) == LINUX, 'Wrong auxiliary Linux actor')
    files = {EXE: binary}
    for name in ('fork_verify.ts', 'fork_stop.ts', 'fork_reference.ts'):
        code = source('offline/'+name).replace("'../../../", "'../bounded-ab-source/").replace(
            "'../../rust/", "'../bounded-ab-source/bench/rust/")
        require("'../../" not in code, 'Unexpected auxiliary referee reference')
        files[PRIVATE+name] = code.encode()
    return files


def changes(wave, assignments, origins, pins):
    import queue_fork
    plan = fork_assignment.source.plan
    app = queue_fork.build(wave)
    files = compiled(assignments, wave, originals())
    other = extra()
    new = app._fixed() | {'warm_rate.py': digest(plan.adapter.binding(origins))}
    require(pins == plan.worker.scripts(origins)
            and set(files) == (new.keys()-pins.keys()) | {'native.py'}
            and pins | {k: digest(v) for k, v in files.items()} == new
            and {k: digest(v) for k, v in other.items()} == queue_fork.SUPPLEMENT,
            'Wrong learner overlay')
    files['circuit_pins.json'] = plan.parents.canonical(new)
    return {plan.PREFIX+k: v for k, v in files.items()} | other


def originals():
    plan = fork_assignment.source.plan
    names = {plan.PREFIX+k: k for k in FROZEN}
    found = {}
    with tarfile.open(regular((plan.TARGET/'inputs.tar.gz').absolute()), 'r|gz') as archive:
        for member in archive:
            if member.name in names:
                require(member.isfile() and 0 < member.size <= 256*1024
                        and names[member.name] not in found, 'Bad worker member')
                found[names[member.name]] = archive.extractfile(member).read()
            if len(found) == len(names):
                break
    require({k: digest(v) for k, v in found.items()} == FROZEN, 'Unknown actor or trainer')
    return found
