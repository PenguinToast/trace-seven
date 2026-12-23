"""Move a pinned sequence of existing GPU experiments between single Linux workers."""
import argparse
import base64
import errno
from functools import cache
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import sys
import tarfile
import tempfile
import threading
import time
from typing import NamedTuple
from uuid import uuid4
import zlib

from cloud_train import IMAGE, archives, credentials, digest, execute, monitor, receive, stage, start, workspace
from cloud_lease import available, session
from cloud_vast import Vast
from queue_archive import QueueArchive


def safe(path):
    return bool(re.fullmatch(r'\.neural/(?:[a-zA-Z0-9_][a-zA-Z0-9_.-]*/)*[a-zA-Z0-9_][a-zA-Z0-9_.-]*', path)
                and all(not p.endswith('.') for p in path.split('/')))


def review(jobs):
    known = set()
    for job in jobs:
        name, args = job['name'], job['args']
        if (not re.fullmatch('[a-z][a-z0-9-]{1,79}', name) or name in known or not args
                or not re.fullmatch(r'\.neural/[a-z0-9-]+-source/bench/neural/[a-z_0-9]+\.py', args[0])
                or not all(re.fullmatch(r'[A-Za-z0-9_./+-]+', a) and '..' not in a for a in args)
                or any(not re.fullmatch(r'\.neural/[a-z][a-z0-9-]+', o) for o in job['outputs'])):
            raise ValueError('Unsafe queue job')
        known.add(name)
    if not jobs:
        raise ValueError('Empty queue')


def build(root, jobs, extra, bun):
    """Package regular local research files, with no system or provider configuration."""
    compact = [dict(name=j['name'], args=j['args'], outputs=j['outputs']) for j in jobs]
    review(compact)
    names_at_start = tuple(j['name'] for j in compact)
    stream = names_at_start in (STREAM, FRONTIER, CIRCUIT, *_COMPLETED_PAIRS)
    names = set(extra)
    for job in jobs:
        if job['args'][0] not in job['inputs']:
            raise ValueError('Missing training script')
        names.update(job['inputs'])
    # A reused manifest can already list the runtime. Emit it exactly once,
    # first, from the explicit binary so a delta can use either archive.
    names.discard('bun')
    manifest = {}
    target = root / 'inputs.tar.gz'
    if (root / 'jobs.json').exists():
        raise FileExistsError('Frozen plan already exists')
    with target.open('wb') as f, gzip.GzipFile(filename='', fileobj=f, mode='wb', compresslevel=1, mtime=0) as z:
        with tarfile.open(fileobj=z, mode='w', format=tarfile.GNU_FORMAT) as tar:
            for name in ['bun', *sorted(names)]:
                file = root / 'overlay' / name
                exe = name == 'bun' or bool(re.fullmatch(r'\.neural/progress-e[0-9]+[a-z]?', name))
                if name == 'bun':
                    file = bun
                elif not safe(name) or not (
                    re.fullmatch(r'\.neural/[\w-]+-source/[\w./-]+\.(?:ts|py|json)', name) or
                    re.fullmatch(r'\.neural/peers-e538/peer-[0-3]\.pt', name) or
                    re.fullmatch(r'\.neural/(?:long-[def]|study|native-b|native-c2)/[\w./-]+\.(?:pt|json|jsonl)', name)
                    or name in ('.neural/libframe_pack.so', '.neural/libboard_pack.so', '.neural/libactor_guard.so',
                                '.neural/libunion_pack.so') or exe
                    or (names_at_start in _CREDIT_PAIRS and name == '.neural/libcredit_stream.so')
                    or (names_at_start == ROUTE and name == '.neural/libactor_route.so')
                    or (names_at_start == CACHE_STAGE and name == '.neural/libcredit_cache.so')
                    or (stream and name in ('.neural/libframe_offsets.so', '.neural/libcompact_stream.so'))
                    or (names_at_start in _COMPLETED_PAIRS and name == '.neural/libcompleted_stream.so')):
                    raise ValueError('Disallowed file: ' + name)
                elif not file.exists():
                    file = Path(name)
                if file.resolve(strict=True) != Path.cwd() / file or not file.is_file():
                    raise ValueError('Non-regular input: ' + name)
                data = file.read_bytes()
                if exe or name.endswith('.so'):
                    if not data.startswith(b'\x7fELF'):
                        raise ValueError('Expected Linux executable')
                elif re.search(rb'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----|(?:AKIA|ASIA)[A-Z0-9]{16}|gh[pousr]_[a-zA-Z0-9]{36,}', data):
                    raise ValueError('Check input for possible secret: ' + name)
                manifest[name] = hashlib.sha256(data).hexdigest()
                member = tarfile.TarInfo(name)
                member.size = len(data)
                member.mode = 0o700 if exe else 0o600
                tar.addfile(member, io.BytesIO(data))
    h = digest(target)
    plan = dict(version=1, image=IMAGE, inputs=h, jobs=compact)
    (root / 'files.json').write_text(json.dumps(manifest, sort_keys=True))
    (root / 'jobs.json').write_text(json.dumps(plan, indent=2))
    return dict(jobs=len(jobs), files=len(manifest), bytes=target.stat().st_size, sha256=h)

def window_job(job):
    return '--window-curve' in job.get('args', ())


RANGE = ('range-a', 'range-b')
SHARED = ('shared-a', 'shared-b')
MECHANICS = ('mechanics-a', 'mechanics-b')
BALANCE = ('balance-a', 'balance-b')
MENU_COST = ('cost-a', 'cost-b')
INTERACTION = ('interaction-a', 'interaction-b')
LATE = ('late-a', 'late-b')
STREAM = ('stream-a', 'stream-b')
FRONTIER = ('frontier-a', 'frontier-b')
CIRCUIT = ('circuit-a', 'circuit-b')
RELAY = ('relay-a', 'relay-b')
STRIDE = ('stride-a', 'stride-b')
SUSTAIN = ('sustain-a', 'sustain-b')
SUSTAIN_WORKERS = ('queue_sustain.py', 'sustain_rule.py', 'sustain_parents.py', 'sustain_registration.py',
                   'sustained_fork.py', 'sustain_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                   'sweep_gate.py')
GROW = ('grow-a', 'grow-b')
GROW_WORKERS = ('queue_grow.py', 'grow_rule.py', 'grow_parents.py', 'grow_registration.py',
                'sustained_fork.py', 'grow_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                'sweep_gate.py')
REACH = ('reach-a', 'reach-b')
REACH_WORKERS = ('queue_reach.py', 'reach_rule.py', 'reach_parents.py', 'reach_registration.py',
                'sustained_fork.py', 'reach_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                'sweep_gate.py')
ADVANCE = ('advance-a', 'advance-b')
ADVANCE_WORKERS = ('queue_advance.py', 'advance_rule.py', 'advance_parents.py', 'advance_registration.py',
                   'sustained_fork.py', 'advance_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                   'sweep_gate.py')
VOYAGE = ('voyage-a', 'voyage-b')
VOYAGE_WORKERS = ('queue_voyage.py', 'voyage_rule.py', 'voyage_parents.py', 'voyage_registration.py',
                  'sustained_fork.py', 'voyage_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                  'sweep_gate.py')
TRAVERSE = ('traverse-a', 'traverse-b')
TRAVERSE_WORKERS = ('queue_traverse.py', 'traverse_rule.py', 'traverse_parents.py', 'traverse_registration.py',
                  'sustained_fork.py', 'traverse_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                  'sweep_gate.py')
SUMMIT = ('summit-a', 'summit-b')
SUMMIT_WORKERS = ('queue_summit.py', 'summit_rule.py', 'summit_parents.py', 'summit_registration.py',
                  'sustained_fork.py', 'summit_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                  'sweep_gate.py')
ASCENT = ('ascent-a', 'ascent-b')
ASCENT_WORKERS = ('queue_ascent.py', 'ascent_rule.py', 'ascent_parents.py', 'ascent_registration.py',
                  'sustained_fork.py', 'ascent_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                  'sweep_gate.py')
SWEEP = ('sweep-a', 'sweep-b')
SWEEP_WORKERS = ('queue_sweep.py', 'sweep_rule.py', 'sweep_parents.py', 'sweep_registration.py',
                 'sustained_fork.py', 'sweep_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py',
                 'sweep_gate.py')
CACHE_STAGE = ('cache-a', 'cache-b')
CACHE_STAGE_WORKERS = ('queue_cache_stage.py', 'cache_rule.py', 'cache_parents.py', 'cache_registration.py',
                       'sustained_fork.py', 'cache_window.py', 'stride_gate.py', 'credit_gate.py', 'cache_gate.py')
CREDIT_STAGE = ('credit-a', 'credit-b')
CREDIT_STAGE_WORKERS = ('queue_credit_stage.py', 'credit_rule.py', 'credit_parents.py', 'credit_live_registration.py',
                        'sustained_fork.py', 'credit_window.py', 'stride_gate.py', 'credit_gate.py')
FORECAST = ('forecast-a', 'forecast-b')
TEMPO = ('tempo-a', 'tempo-b')
TEMPO_WORKERS = ('queue_tempo.py', 'tempo_rule.py', 'tempo_parents.py', 'tempo_registration.py',
                 'forecast_parents.py', 'forecast_rule.py', 'forecast_registration.py', 'stride_gate.py')
ROUTE = ('route-a', 'route-b')
ROUTE_WORKERS = ('queue_route.py', 'route_rule.py', 'route_parents.py', 'route_registration.py', 'route_gate.py',
                 *TEMPO_WORKERS)
LAG = ('lag-a', 'lag-b')
LAG_WORKERS = ('queue_lag.py', 'lag_rule.py', 'lag_parents.py', 'lag_registration.py', 'lag_gate.py',
               *TEMPO_WORKERS)
AGE = ('age-a', 'age-b')
AGE_WORKERS = ('queue_age.py', 'age_rule.py', 'age_parents.py', 'age_registration.py', 'age_gate.py',
               *TEMPO_WORKERS)
OUTLOOK = ('outlook-a', 'outlook-b')
OUTLOOK_WORKERS = ('queue_outlook.py', 'outlook_rule.py', 'outlook_registration.py', 'outlook_gate.py',
                  'outlook_credit.py', *TEMPO_WORKERS)
UNROLL = ('unroll-a', 'unroll-b')
UNROLL_WORKERS = ('queue_unroll.py', 'unroll_rule.py', 'unroll_registration.py', 'unroll_gate.py',
                  'unroll_memory.py', 'stitch_gate.py', 'stitch_memory.py', *TEMPO_WORKERS)
SEQUENCE = ('sequence-a', 'sequence-b')
SEQUENCE_WORKERS = ('queue_sequence.py', 'sequence_rule.py', 'sequence_parents.py', 'sequence_registration.py',
                    'sequence_gate.py', *TEMPO_WORKERS)
CADENCE = ('cadence-a', 'cadence-b')
CADENCE_WORKERS = ('queue_cadence.py', 'cadence_rule.py', 'cadence_parents.py',
                   'cadence_registration.py', *SEQUENCE_WORKERS)
STITCH = ('stitch-a', 'stitch-b')
STITCH_WORKERS = ('queue_stitch.py', 'stitch_rule.py', 'stitch_parents.py', 'stitch_registration.py', 'stitch_gate.py',
                  'stitch_memory.py', *TEMPO_WORKERS)
PLACEMENT = ('placement-a', 'placement-b')
PLACEMENT_WORKERS = ('queue_placement.py', 'placement_rule.py', 'placement_parents.py',
                     'placement_registration.py', 'placement_gate.py', *TEMPO_WORKERS)
CONTEXT = ('context-a', 'context-b')
CONTEXT_WORKERS = ('queue_context.py', 'context_rule.py', 'context_parents.py', 'context_schedule.py',
                   *TEMPO_WORKERS)
ANCHOR = ('anchor-a', 'anchor-b')
ANCHOR_WORKERS = ('queue_anchor.py', 'anchor_rule.py', 'anchor_parents.py', 'anchor_registration.py',
                  'anchor_overlay.py', 'anchor_capture.py', 'anchor_cycle.py', 'anchor_memory.py',
                  'anchor_refresh.py', 'anchor_codec.py', *TEMPO_WORKERS)
FORECAST_WORKERS = ('queue_forecast.py', 'forecast_rule.py', 'forecast_parents.py', 'forecast_registration.py')
STRIDE_WORKERS = ('queue_stride.py', 'stride_rule.py', 'stride_parents.py', 'stride_registration.py',
                  'stride_window.py', 'stride_gate.py')
RELAY_WORKERS = ('queue_relay.py', 'relay_rule.py', 'relay_parents.py', 'relay_registration.py',
                 'relay_window.py', 'completed_gate.py')


# Keep exact pair order for archives and job-level membership for recovery.
_CACHE_PAIRS = (CACHE_STAGE, SWEEP, SUSTAIN, GROW, REACH, ASCENT, SUMMIT, TRAVERSE, ADVANCE, VOYAGE)
_CREDIT_PAIRS = (CREDIT_STAGE, *_CACHE_PAIRS)
_COMPLETED_PAIRS = (RELAY, STRIDE, FORECAST, TEMPO, ANCHOR, CONTEXT, PLACEMENT, AGE, STITCH,
                    SEQUENCE, UNROLL, OUTLOOK, CADENCE, LAG, ROUTE, *_CREDIT_PAIRS)
CACHE_JOBS = tuple(job for pair in _CACHE_PAIRS for job in pair)
CREDIT_JOBS = CREDIT_STAGE + CACHE_JOBS
_COURSE_JOBS = CIRCUIT + RELAY + STRIDE + CREDIT_JOBS
_SPAN_HARNESSES = ('queue_span.py', 'queue_range.py', 'queue_circuit.py', 'queue_relay.py', 'queue_stride.py',
                   'queue_credit_stage.py', 'queue_cache_stage.py', 'queue_sweep.py', 'queue_sustain.py',
                   'queue_grow.py', 'queue_reach.py', 'queue_ascent.py', 'queue_summit.py',
                   'queue_traverse.py', 'queue_advance.py', 'queue_voyage.py', 'queue_fork.py', 'queue_line.py')


def window_loader(job=None):
    """Load the exact staged worker modules in python -IBc without importing from the cwd."""
    here = Path(__file__).resolve().parent
    modules = ['checkpoint_window', 'window_archive']
    if job is not None and span_job(job):
        modules.append('span_window')
        if job['name'] in _COURSE_JOBS:
            modules.append('circuit_window')
        if job['name'] in RELAY:
            modules.append('relay_window')
        if job['name'] in STRIDE:
            modules.append('stride_window')
        if job['name'] in CREDIT_STAGE:
            modules.append('credit_window')
        if job['name'] in CACHE_STAGE:
            modules.append('cache_window')
        if job['name'] in SWEEP:
            modules.append('sweep_window')
        if job['name'] in SUSTAIN:
            modules.append('sustain_window')
        if job['name'] in GROW:
            modules.append('grow_window')
        if job['name'] in REACH:
            modules.append('reach_window')
        if job['name'] in TRAVERSE:
            modules.append('traverse_window')
        if job['name'] in ADVANCE:
            modules.append('advance_window')
        if job['name'] in VOYAGE:
            modules.append('voyage_window')
        if job['name'] in SUMMIT:
            modules.append('summit_window')
        if job['name'] in ASCENT:
            modules.append('ascent_window')
    pins = {name: digest(here/(name+'.py')) for name in modules}
    loader = f"""
import hashlib, json, runpy, sys, types
from pathlib import Path
for mod, expected in {pins!r}.items():
    path=Path(mod+'.py')
    if path.is_symlink() or not path.is_file():
        raise ValueError('Unsafe window packer')
    code=path.read_bytes()
    if hashlib.sha256(code).hexdigest()!=expected:
        raise ValueError('Window packer changed')
    module=types.ModuleType(mod)
    module.__file__=str(path.resolve())
    sys.modules[mod]=module
    exec(compile(code,str(path),'exec'),vars(module))
native_snapshot=sys.modules[{modules[-1]!r}].native_snapshot
"""
    # This interpreter loads the exact, hash-checked E542 transport for
    # one job only. Its snapshot and retirement helpers share this module.
    if 'span_window' in modules and job['name'] in RANGE:
        loader += f"sys.modules['span_window'].NAMES={RANGE!r}\n"
    return loader


def window_pack_command(job, index, mode, count):
    """The direct recovery controller must use the same packer as the async controller."""
    plan = hashlib.sha256(json.dumps(job, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
    packer = digest(Path(__file__).with_name('queue_pack.py'))
    code = window_loader(job) + f"""
job=json.loads(Path('jobs.json').read_bytes())['jobs'][{index!r}]
if (hashlib.sha256(json.dumps(job,sort_keys=True,separators=(',',':')).encode()).hexdigest()!={plan!r}
        or hashlib.sha256(Path('queue_pack.py').read_bytes()).hexdigest()!={packer!r}):
    raise ValueError('Changed recovery job')
print(json.dumps(native_snapshot(job,{mode == 'complete'!r},{count!r},runpy.run_path('queue_pack.py'))))
"""
    return shlex.join(['python', '-IBc', code])


def span_job(job):
    return (job.get('name') in ('span-a', 'span-b', *RANGE, *_COURSE_JOBS)
            and harness_for(job) in _SPAN_HARNESSES)


@cache
def _range_window():
    """Give the E712 packer, validator and locks their own module globals."""
    from importlib.util import module_from_spec
    import span_window
    module = module_from_spec(span_window.__spec__)
    module.__loader__.exec_module(module)
    module.NAMES = RANGE
    return module


def window_validator(job):
    """Do not temporarily mutate E542 state in concurrent operator threads."""
    import window_archive
    if span_job(job):
        if job['name'] in RELAY:
            import relay_window
            return relay_window
        if job['name'] in STRIDE:
            import stride_window
            return stride_window
        if job['name'] in CREDIT_STAGE:
            import credit_window
            return credit_window
        if job['name'] in SUSTAIN:
            import sustain_window
            return sustain_window
        if job['name'] in GROW:
            import grow_window
            return grow_window
        if job['name'] in REACH:
            import reach_window
            return reach_window
        if job['name'] in TRAVERSE:
            import traverse_window
            return traverse_window
        if job['name'] in ADVANCE:
            import advance_window
            return advance_window
        if job['name'] in VOYAGE:
            import voyage_window
            return voyage_window
        if job['name'] in SUMMIT:
            import summit_window
            return summit_window
        if job['name'] in ASCENT:
            import ascent_window
            return ascent_window
        if job['name'] in SWEEP:
            import sweep_window
            return sweep_window
        if job['name'] in CACHE_STAGE:
            import cache_window
            return cache_window
        if job['name'] in CIRCUIT:
            import circuit_window
            return circuit_window
        if job['name'] in RANGE:
            return _range_window()
        import span_window
        return span_window
    return window_archive


def window_harness(job):
    """Require recovery support for every sparse training harness before deployment."""
    harness = harness_for(job)
    if harness not in ('queue_window_curve.py', 'queue_tail.py', 'queue_mix.py', 'queue_warm.py',
                       'queue_soft.py', 'queue_pairing.py', 'queue_trace.py', 'queue_order.py',
                       'queue_peer.py', *_SPAN_HARNESSES, 'queue_switch.py', 'queue_group.py',
                       'queue_phase.py', 'queue_baseline.py', 'queue_tiling.py', 'queue_shared.py',
                       'queue_mechanics.py', 'queue_balance.py', 'queue_menu_cost.py', 'queue_interaction.py',
                       'queue_late.py', 'queue_stream.py', 'queue_frontier.py',
                       'queue_forecast.py', 'queue_tempo.py', 'queue_anchor.py', 'queue_context.py',
                       'queue_placement.py', 'queue_age.py', 'queue_lag.py',
                       'queue_route.py', 'queue_stitch.py', 'queue_sequence.py', 'queue_unroll.py', 'queue_outlook.py', 'queue_cadence.py'):
        raise ValueError('Invalid sparse recovery job')
    return harness


def window_manifest(path, job, terminal=None):
    window_harness(job)
    window_archive = window_validator(job)
    manifest = window_archive.validate(path, job, terminal=terminal)
    return manifest['count'], hashlib.sha256(window_archive.encode(manifest)).hexdigest()


def check_snapshot(path, job, terminal, count):
    if window_job(job):
        marks, pin = window_manifest(path, job, terminal)
        if type(count) is not int or marks != count:
            raise ValueError('Sparse marker count mismatch')
        return pin
    elif contents(path, job) < count:
        raise ValueError('Missing ready markers')


def contents(path, job, *, terminal=None):
    """Allow only plain data in the declared job outputs. Never extract on the operator."""
    if window_job(job):
        return window_manifest(path, job, terminal)[0]
    import queue_pack
    log = 'reports/' + job['name'] + '.log'
    names, size, marks = set(), 0, 0
    with tarfile.open(path, 'r|gz') as tar:
        for m in tar:
            name = m.name
            if name in {folder + '/window.json' for folder in job['outputs']}:
                raise ValueError('Sparse manifest without window job')
            if name != log and not (
                    safe(name) and any(name.startswith(folder + '/') for folder in job['outputs'])
                    and name.endswith(queue_pack.SUFFIXES)):
                raise ValueError('Undeclared result')
            size += m.size
            if (not m.isreg() or m.issparse() or name in names or m.size < 0
                    or size > 8 * 1024**3 or len(names) >= 50000):
                raise ValueError('Unsafe archive member')
            names.add(name)
            if re.search(r'/(?:\d{4}\.ready\.json|(?:scratch|imitation)-\d{6}\.pt)$', name):
                marks += 1
    if log not in names:
        raise ValueError('Missing job log')
    return marks


def harness_for(job):
    args = job['args']
    name = job.get('name')
    if (name or '').startswith('late-') or any(
            p.startswith('.neural/late-') for p in [*args[1:2], *job.get('outputs', ())]):
        if (name not in LATE or len(args) != 10
                or args[:9] != ['.neural/bounded-ab-source/bench/neural/native_trial.py', '.neural/'+name,
                                '--window-curve', '40', '--scratch', f'.neural/study/{name}/parent.pt',
                                '--past', '.neural/long-d/horizon-past.pt', '--exe']
                or job['outputs'] != [args[1], args[1]+'-controls']):
            raise ValueError('Mismatched E834 delayed-switch learner')
        return 'queue_late.py'
    prefixes = ('shared-', 'mechanics-', 'balance-', 'cost-', 'interaction-', 'stream-', 'frontier-', 'circuit-', 'relay-', 'stride-', 'forecast-', 'tempo-', 'anchor-', 'context-', 'placement-', 'cache-', 'sweep-', 'age-', 'sustain-', 'grow-', 'reach-', 'ascent-', 'summit-', 'traverse-', 'advance-', 'voyage-', 'lag-', 'route-', 'stitch-', 'sequence-', 'unroll-', 'outlook-', 'cadence-')
    paths = tuple('.neural/'+prefix for prefix in prefixes)
    if name in CREDIT_STAGE or (name or '').startswith(prefixes) or any(
            (p.startswith(paths) or p in {'.neural/'+job for job in CREDIT_STAGE}) for p in [*args[1:2], *job.get('outputs', ())]):
        # The CPU rehearsal substitutes the local simulator after checking the sealed pair.
        length = '240' if name in _COURSE_JOBS else '40'
        if (name not in SHARED + MECHANICS + BALANCE + MENU_COST + INTERACTION + STREAM + FRONTIER + _COURSE_JOBS + FORECAST + TEMPO + ANCHOR + CONTEXT + PLACEMENT + AGE + STITCH + SEQUENCE + UNROLL + OUTLOOK + CADENCE + LAG + ROUTE
                or len(args) != 10
                or args[:9] != ['.neural/bounded-ab-source/bench/neural/native_trial.py', '.neural/'+name,
                                '--window-curve', length, '--scratch', f'.neural/study/{name}/parent.pt',
                                '--past', '.neural/long-d/horizon-past.pt', '--exe']
                or job['outputs'] != [args[1], args[1]+'-controls']):
            raise ValueError('Mismatched shared learner job')
        if name in SUSTAIN:
            return 'queue_sustain.py'
        if name in GROW:
            return 'queue_grow.py'
        if name in REACH:
            return 'queue_reach.py'
        if name in TRAVERSE:
            if args[-1] in ('.neural/progress-e1366a', '.neural/progress-e1366b'):
                return 'queue_fork.py'
            return 'queue_traverse.py'
        if name in ADVANCE:
            return 'queue_advance.py'
        if name in VOYAGE:
            if args[-1] == '.neural/progress-e1534':
                return 'queue_line.py'
            return 'queue_voyage.py'
        if name in SUMMIT:
            return 'queue_summit.py'
        if name in ASCENT:
            return 'queue_ascent.py'
        if name in SWEEP:
            return 'queue_sweep.py'
        if name in CACHE_STAGE:
            return 'queue_cache_stage.py'
        if name in CREDIT_STAGE:
            return 'queue_credit_stage.py'
        if name in ROUTE:
            return 'queue_route.py'
        if name in LAG:
            return 'queue_lag.py'
        if name in CADENCE:
            return 'queue_cadence.py'
        if name in OUTLOOK:
            return 'queue_outlook.py'
        if name in UNROLL:
            return 'queue_unroll.py'
        if name in SEQUENCE:
            return 'queue_sequence.py'
        if name in STITCH:
            return 'queue_stitch.py'
        if name in AGE:
            return 'queue_age.py'
        if name in PLACEMENT:
            return 'queue_placement.py'
        if name in CONTEXT:
            return 'queue_context.py'
        if name in ANCHOR:
            return 'queue_anchor.py'
        if name in TEMPO:
            return 'queue_tempo.py'
        if name in FORECAST:
            return 'queue_forecast.py'
        if name in STRIDE:
            return 'queue_stride.py'
        if name in RELAY:
            return 'queue_relay.py'
        if name in CIRCUIT:
            return 'queue_circuit.py'
        if name in FRONTIER:
            return 'queue_frontier.py'
        if name in STREAM:
            return 'queue_stream.py'
        if name in INTERACTION:
            return 'queue_interaction.py'
        if name in MENU_COST:
            return 'queue_menu_cost.py'
        if name in BALANCE:
            return 'queue_balance.py'
        return 'queue_mechanics.py' if name in MECHANICS else 'queue_shared.py'
    if name in RANGE or (len(args) > 1 and args[1].startswith('.neural/range-')):
        if (name not in RANGE or len(args) != 10 or not args[0].endswith('/native_trial.py')
                or args[1:9] != ['.neural/'+name, '--window-curve', '240', '--scratch',
                                f'.neural/study/{name}/parent.pt', '--past', '.neural/long-d/horizon-past.pt', '--exe']
                or job['outputs'] != [args[1], args[1]+'-controls']):
            raise ValueError('Mismatched E712 Scratch job')
        return 'queue_range.py'
    if args[0].endswith('/native_trial.py') and any(
            flag in args for flag in ('--catalogue', '--rate', '--uncertainty-gae', '--heads', '--link-order', '--run-order',
                                      '--bounded-order', '--decision-critic-order', '--paired-actor-order',
                                      '--boost-order', '--sample-order', '--horizon-order', '--duplex',
                                      '--panel-pair', '--compact-recent', '--rotation-order', '--curve-rounds',
                                      '--encoder-order', '--corp-lag-order', '--ordered-curve', '--window-curve')):
        if not job['outputs'] or args[1] != job['outputs'][0]:
            raise ValueError('Expected the training directory first for native checkpoints')
        pairs = {
            '--panel-pair': ('queue_panel_pair.py', ('serial-first', 'overlap-first')),
            '--compact-recent': ('queue_compact_recent.py', ('control-first', 'recent-first')),
            '--rotation-order': ('queue_lagged.py', ('control-first', 'older-first')),
            '--corp-lag-order': ('queue_corp_lag.py', ('control-first', 'older-first')),
            '--curve-rounds': ('queue_curve.py', ('40',)),
            '--window-curve': ('queue_window_curve.py', ('40',)),
            '--ordered-curve': ('queue_ordered_curve.py', ('40',)),
            '--encoder-order': ('queue_encoder.py', ('control-first', 'frozen-first')),
        }
        for flag, (driver, orders) in pairs.items():
            if flag in args:
                if flag == '--window-curve' and (args[1].startswith('.neural/span-') or
                                                job.get('name') in ('span-a', 'span-b')):
                    name = Path(args[1]).name
                    if (name not in ('span-a', 'span-b') or job.get('name') != name
                            or args[1] != '.neural/'+name or len(args) != 10
                            or args[2:9] != [flag, '240', '--scratch', f'.neural/study/{name}/parent.pt',
                                            '--past', '.neural/long-d/horizon-past.pt', '--exe']
                            or job['outputs'] != [args[1], args[1]+'-controls']):
                        raise ValueError('Mismatched long Scratch job')
                    return 'queue_span.py'
                if (len(args) != 10 or args[2::2] != [flag, '--scratch', '--past', '--exe']
                        or args[3] not in orders or job['outputs'] != [args[1], args[1] + '-controls']):
                    raise ValueError('Expected a matched reference panel and learner')
                families = ('group', 'phase', 'baseline', 'tiling')
                matched = tuple(f'{family}-{arm}' for family in families for arm in ('a', 'b'))
                prefixes = tuple(f'.neural/{family}-' for family in families)
                name = job.get('name')
                if flag == '--window-curve' and (args[1].startswith(prefixes) or name in matched):
                    if (name not in matched or args[1] != '.neural/'+name
                            or args[5] != f'.neural/study/{name}/parent.pt'
                            or args[7] != '.neural/long-d/horizon-past.pt'):
                        raise ValueError('Mismatched grouped fork')
                    return 'queue_'+name.split('-')[0]+'.py'
                if flag == '--window-curve' and (args[1].startswith('.neural/switch-') or
                                                job.get('name') in ('switch-a', 'switch-b')):
                    name = job.get('name')
                    if (name not in ('switch-a', 'switch-b') or args[1] != '.neural/'+name
                            or args[5] != f'.neural/study/{name}/parent.pt'
                            or args[7] != '.neural/long-d/horizon-past.pt'):
                        raise ValueError('Mismatched switch continuation')
                    return 'queue_switch.py'
                if flag == '--window-curve' and args[1] in ('.neural/warm-a', '.neural/warm-b'):
                    name = Path(args[1]).name
                    if (job.get('name') != name or args[5] != f'.neural/study/{name}/parent.pt'
                            or args[7] != '.neural/long-d/horizon-past.pt'):
                        raise ValueError('Mismatched warm fork or opponent')
                    return 'queue_warm.py'
                if flag == '--window-curve' and args[1].startswith('.neural/peer-'):
                    name = Path(args[1]).name
                    if (not re.fullmatch(r'\.neural/peer-[abcd]', args[1]) or job.get('name') != name
                            or args[5] != f'.neural/study/{name}/parent.pt'
                            or args[7] != '.neural/long-d/horizon-past.pt'):
                        raise ValueError('Mismatched peer fork or opponent')
                    return 'queue_peer.py'
                if flag == '--window-curve' and args[1] in ('.neural/pairing-a', '.neural/pairing-b'):
                    if job.get('name') != Path(args[1]).name:
                        raise ValueError('Mismatched deck pairing job')
                    return 'queue_pairing.py'
                if flag == '--window-curve' and args[1] in ('.neural/soft-a', '.neural/soft-b'):
                    if job.get('name') != Path(args[1]).name:
                        raise ValueError('Mismatched critic loss job')
                    return 'queue_soft.py'
                if flag == '--window-curve' and args[1] in ('.neural/trace-a', '.neural/trace-b'):
                    if job.get('name') != Path(args[1]).name:
                        raise ValueError('Mismatched Runner trace job')
                    return 'queue_trace.py'
                if flag == '--window-curve' and args[1] in ('.neural/order-a', '.neural/order-b'):
                    if job.get('name') != Path(args[1]).name:
                        raise ValueError('Mismatched minibatch order job')
                    return 'queue_order.py'
                if flag == '--window-curve' and args[1] in ('.neural/mix-a', '.neural/mix-b'):
                    if job.get('name') != Path(args[1]).name:
                        raise ValueError('Mismatched credit job')
                    return 'queue_mix.py'
                if flag == '--window-curve' and args[1] in ('.neural/tail-a', '.neural/tail-b'):
                    if job.get('name') != Path(args[1]).name:
                        raise ValueError('Mismatched exploration job')
                    return 'queue_tail.py'
                return driver
        if '--duplex' in args:
            if args[2:3] != ['--duplex'] or job['outputs'] != [args[1]]:
                raise ValueError('Expected two children in one native trial directory')
            if '--cycle' in args:
                if args.count('--cycle') != 1 or args[3:5] not in (['--cycle', 'serial'], ['--cycle', 'overlap']):
                    raise ValueError('Expected one matched duplex schedule')
                return 'queue_cycle.py'
            return 'queue_duplex.py'
        if '--rate-halves' in args:
            if '--rate' not in args or args[-1] != '--rate-halves':
                raise ValueError('Midpoint scoring requires a rate comparison')
            return 'queue_rate_halves.py'
        if '--paired-actor-order' in args:
            return 'queue_paired.py'
        if '--horizon-order' in args:
            return 'queue_horizon.py'
        if '--sample-order' in args:
            return 'queue_sample.py'
        if '--boost-order' in args:
            return 'queue_boost.py'
        if '--decision-critic-order' in args:
            return 'queue_focus.py'
        if '--bounded-order' in args:
            return 'queue_robust.py'
        if '--run-order' in args:
            return 'queue_structured.py'
        if '--link-order' in args:
            return 'queue_links.py'
        if '--heads' in args:
            return 'queue_heads.py'
        if '--uncertainty-gae' in args:
            return 'queue_uncertainty.py'
        return 'queue_rate.py' if '--rate' in args else 'queue_catalogue.py'
    if '--adapt' in args or '--reuse' in args:
        return 'queue_native.py'
    return None


def prepare_delta(client, prefix, job, restored, stamp):
    """Encode an existing snapshot without modifying the frozen training bundle."""
    import snapshot_delta as delta
    base = restored.parent.parent / 'checkpoint-cache' / restored.name
    sources = [(p, job) for p in (restored, base) if p.exists()]
    # A first Credit snapshot contains two separately trained, byte-checked
    # copies of every update. The wire codec can refer back to earlier
    # literals in this same archive, even with no checkpoint cache yet.
    lookup = delta.index(sources) if sources else {}
    args = job.get('args', [])
    duplicate_updates = bool(args and args[0].endswith('/submission_bench.py') and '--credit-order' in args)
    if not lookup and not duplicate_updates:
        return None
    # No worker-controlled text, credentials, or operator paths enter this
    # command. The worker reads its own snapshot after the job has packed it.
    spec = dict(name=job['name'], outputs=job['outputs'])
    code = Path(delta.__file__).read_text(encoding='utf-8')
    code += f"""
import json
path = Path('snapshot.tar.gz')
with tempfile.TemporaryDirectory(dir='.') as folder:
    wire = Path(folder) / 'wire.gz'
    result = pack(path, wire, {delta.known(lookup)!r}, {spec!r})
    if result['reused']:
        os.replace(wire, path)
    print(json.dumps(result))
"""
    encoded = base64.b64encode(zlib.compress(code.encode())).decode('ascii')
    if len(encoded) > 60000:
        return None
    script = f"import zlib,base64;exec(zlib.decompress(base64.b64decode('{encoded}')))"
    result = json.loads(execute(client, prefix + 'python -IBc ' + shlex.quote(script)))
    if result['source_sha256'] != stamp['sha256']:
        raise ValueError('Source archive changed during compression')
    return (lookup, result) if result['reused'] else None


_disk = threading.Condition()
_rebuilding = {}


def rebuild_delta(path, output, lookup, job, wire):
    """Coordinate local tar reconstruction across the two operator threads.

    The download is already on disk. The old verified checkpoint must
    coexist with both the expanded tar and its compressed replacement.
    Never spend SSH reconnect attempts on a full local volume.
    """
    import snapshot_delta
    raw = wire.get('tar_size')
    if type(raw) is not int or not 0 < raw <= snapshot_delta._TAR_LIMIT:
        raise ValueError('Invalid checkpoint size')
    # Allow gzip expansion on incompressible inputs. Keep a small margin
    # for the lease ticket, budget ledger and job logs.
    need = raw + min(snapshot_delta._LIMIT, raw + raw // 100 + 4096)
    volume = output.parent.stat().st_dev
    for delay in (30, 60, 120, None):
        with _disk:
            while True:
                free = shutil.disk_usage(output.parent).free
                claimed = _rebuilding.get(volume, 0)
                available = free - (64 << 20)
                if not claimed or available >= need + claimed:
                    break
                _disk.wait()
            if available >= need:
                _rebuilding[volume] = claimed + need
        if available >= need:
            try:
                return snapshot_delta.restore(path, output, lookup, job, wire)
            except OSError as exc:
                if exc.errno != errno.ENOSPC and getattr(exc, 'winerror', None) not in (39, 112):
                    raise
            finally:
                with _disk:
                    _rebuilding[volume] -= need
                    if not _rebuilding[volume]:
                        del _rebuilding[volume]
                    _disk.notify_all()
        print('local checkpoint space pressure', job['name'], 'free before attempt', free, 'scratch estimate', need,
              'retry seconds', delay, flush=True)
        if delay is None:
            raise RuntimeError('Insufficient local space for checkpoint reconstruction')
        time.sleep(delay)


def snapshot_job(connect_worker, ssh, prefix, directory, folder, i, job, archive, previous, *,
                 attached=False, budget=None, busy_flag=None):
    args, name = job['args'], job['name']
    base = 'reports/' + name
    scale = args[0].endswith('/scale.py')
    harness = harness_for(job)
    command = ['python', '-B', '-u'] + ([harness] if harness else []) + args
    restored = folder / (name + '.tar.gz')
    if previous and window_job(job):
        if previous['complete'] or digest(restored) != previous['sha256']:
            raise ValueError('Expected an authenticated partial restore')
        count, pin = window_manifest(restored, job, False)
        prefix += f'export TRACE7_WINDOW_SHA256={pin} && '
    else:
        count = contents(restored, job) if previous else 0
    step = previous['step'] if previous else 0
    action = 'following' if attached else 'starting'
    sys.stdout.write(f'{action} {name} restored markers {count} {time.time()}\n')
    sys.stdout.flush()
    if not attached:
        body = shlex.join(command)
        if busy_flag:
            if not re.fullmatch('/tmp/trace7-[a-f0-9]{24}/active[01]', busy_flag):
                raise ValueError('Invalid telemetry marker')
            body = f"touch {busy_flag} && trap 'unlink {busy_flag}' EXIT && " + body
        start(ssh, prefix, body, base)
    check_at = time.monotonic() + 120
    last_sync = time.monotonic()
    pending = None

    def progress():
        return step, pending[1].stat().st_size if pending and pending[1].exists() else 0

    def save(client, files, code):
        nonlocal check_at, count, step, last_sync, pending
        final = code == 0
        now = time.monotonic()
        if not pending and code is None and (not (scale or harness) or now < check_at):
            return
        if code is not None:
            log = folder / (name + '.log')
            if not log.exists() and files.stat(base + '.log').st_size:
                temp = Path(tmp) / (uuid4().hex + '.log')
                receive(files, base + '.log', temp, 128 * 1024**2, budget=budget)
                temp.replace(log)
        if code and not (scale or harness):
            return
        check_at = now + 45
        if not pending and not final and not code and now - last_sync < 240:
            return
        mode = 'complete' if final else 'partial'
        # Repacking changes the gzip header even if no game was played.
        # Reuse the same bytes after a disconnect. If training finished in
        # the meantime, start a distinct final snapshot including panels.
        if not pending or pending[0] != code:
            pack = (window_pack_command(job, i, mode, count) if window_job(job)
                    else f'python -B queue_pack.py {i} {mode} {count}')
            result = execute(client, prefix + pack)
            stamp = json.loads(result.splitlines()[-1])
            if 'sha256' not in stamp:
                if final:
                    raise ValueError('Missing final snapshot')
                return
            delta = None
            if os.environ.get('TRACE7_SNAPSHOT_DELTA') == '1':
                delta = prepare_delta(client, prefix, job, restored, stamp)
            pending = (code, Path(tmp) / (uuid4().hex + '.partial'), stamp, delta)
        _, path, stamp, delta = pending
        receive(files, 'snapshot.tar.gz', path, 4 * 1024**3, resume_from=(client, directory), budget=budget)
        expected = stamp['sha256']
        if delta:
            lookup, wire = delta
            restored_path = Path(tmp) / (uuid4().hex + '.tar.gz')
            expected = rebuild_delta(path, restored_path, lookup, job, wire)
            path = restored_path
            print('checkpoint reuse', name, wire['reused'], 'files', wire['size'], 'transferred bytes',
                  path.stat().st_size, 'reconstructed bytes', wire['tar_sha256'], flush=True)
        if digest(path) != expected:
            raise ValueError('Inconsistent results archive')
        check_snapshot(path, job, final, stamp['count'])
        if delta:
            # A retry still needs both the old local archive at the indexed
            # offsets and the wire file. Publish the deterministic reconstruction
            # before switching the local reference for the next generation.
            try:
                record = archive.publish(step + 1, path, final)
                path.replace(restored)
            finally:
                path.unlink(missing_ok=True)
            pending[1].unlink(missing_ok=True)
        else:
            path.replace(restored)
            record = archive.publish(step + 1, restored, final)
        pending = None
        step, count, last_sync = record['step'], stamp['count'], time.monotonic()
        state = 'completed' if final else 'backed up'
        # Write the receipt as one line even when two GPUs finish together.
        sys.stdout.write(f"{name} {state} {step} {count} {record['sha256']} {time.time()}\n")
        sys.stdout.flush()

    with tempfile.TemporaryDirectory(dir=folder) as tmp:
        return monitor(connect_worker, ssh, directory, base, save, poll=12, progress=progress)


def plan_inputs(root):
    path = root / 'jobs.json'
    plan = json.loads(path.read_bytes())
    review(plan['jobs'])
    if plan['version'] != 1 or plan['image'] != IMAGE or digest(root / 'inputs.tar.gz') != plan['inputs']:
        raise ValueError('Queue inputs have changed')
    here = Path(__file__).resolve().parent
    payload = [root / 'inputs.tar.gz', path, here / 'queue_pack.py']
    harnesses = {window_harness(job) if window_job(job) else harness_for(job) for job in plan['jobs']}
    if 'queue_shared.py' in harnesses or root.name in ('cloud-shared-e721', 'cloud-shared-e763'):
        if (harnesses != {'queue_shared.py'} or tuple(j['name'] for j in plan['jobs']) != SHARED
                or any(j['args'][-1] != '.neural/progress-e599' for j in plan['jobs'])):
            raise ValueError('Expected the E721 pair with the E599 simulator')
    if any(harnesses):
        payload.append(here / 'queue_native.py')
    courses = {
        'cloud-circuit-e851': ('queue_circuit.py', CIRCUIT, '.neural/progress-e850'),
        'cloud-relay-e859': ('queue_relay.py', RELAY, '.neural/progress-e869'),
        'cloud-grow-e1201': ('queue_grow.py', GROW, '.neural/progress-e1147'),
        'cloud-voyage-e1505': ('queue_voyage.py', VOYAGE, '.neural/progress-e1505'),
        'cloud-line-e1534': ('queue_line.py', VOYAGE, '.neural/progress-e1534'),
        'cloud-advance-e1442': ('queue_advance.py', ADVANCE, '.neural/progress-e1442'),
        'cloud-traverse-e1343': ('queue_traverse.py', TRAVERSE, '.neural/progress-e1147'),
        'cloud-forkfirst-e1367': ('queue_fork.py', TRAVERSE, '.neural/progress-e1366a'),
        'cloud-forksecond-e1367': ('queue_fork.py', TRAVERSE, '.neural/progress-e1366b'),
        'cloud-summit-e1293': ('queue_summit.py', SUMMIT, '.neural/progress-e1147'),
        'cloud-ascent-e1268': ('queue_ascent.py', ASCENT, '.neural/progress-e1147'),
        'cloud-reach-e1239': ('queue_reach.py', REACH, '.neural/progress-e1147'),
        'cloud-sustain-e1148': ('queue_sustain.py', SUSTAIN, '.neural/progress-e1147'),
        'cloud-sweep-e1100': ('queue_sweep.py', SWEEP, '.neural/progress-e1054'),
        'cloud-cache-e1027': ('queue_cache_stage.py', CACHE_STAGE, '.neural/progress-e1007'),
        'cloud-credit-e991': ('queue_credit_stage.py', CREDIT_STAGE, '.neural/progress-e979'),
        'cloud-stride-e900': ('queue_stride.py', STRIDE, '.neural/progress-e869'),
        'cloud-cadence-e1304': ('queue_cadence.py', CADENCE, '.neural/progress-e1147'),
        'cloud-outlook-e1351': ('queue_outlook.py', OUTLOOK, '.neural/progress-e1147'),
        'cloud-unroll-e1278': ('queue_unroll.py', UNROLL, '.neural/progress-e1147'),
        'cloud-sequence-e1276': ('queue_sequence.py', SEQUENCE, '.neural/progress-e1147'),
        'cloud-stitch-e1259': ('queue_stitch.py', STITCH, '.neural/progress-e1147'),
        'cloud-age-e1115': ('queue_age.py', AGE, '.neural/progress-e1054'),
        'cloud-route-e1174': ('queue_route.py', ROUTE, '.neural/progress-e1147'),
        'cloud-lag-e1165': ('queue_lag.py', LAG, '.neural/progress-e1147'),
        'cloud-placement-e1056': ('queue_placement.py', PLACEMENT, '.neural/progress-e1054'),
        'cloud-context-e1047': ('queue_context.py', CONTEXT, '.neural/progress-e1007'),
        'cloud-anchor-e1010': ('queue_anchor.py', ANCHOR, '.neural/progress-e1007'),
        'cloud-tempo-e983': ('queue_tempo.py', TEMPO, '.neural/progress-e979'),
        'cloud-forecast-e907': ('queue_forecast.py', FORECAST, '.neural/progress-e905'),
    }
    if root.name in courses or harnesses.intersection(runner for runner, _, _ in courses.values()):
        runner, pair, actor = courses.get(root.name, (None, None, None))
        if (harnesses != {runner} or tuple(j['name'] for j in plan['jobs']) != pair
                or any(j['args'][-1] != actor for j in plan['jobs'])):
            raise ValueError('Expected the fixed sustained pair and simulator')
        if not all(span_job(j) for j in plan['jobs']):
            # A 40-round paired pilot must have a terminal reader for the
            # exact jobs before it can acquire the worker.
            import group_clock
            schedule = group_clock.pilot(root.name)
            if (tuple(schedule.SEEDS) != pair or not set(pair) <= set(group_clock.PILOT_JOBS)
                    or set(schedule.WORKLOADS) != {f'{job}-{slot}' for job in pair for slot in (0, 1)}):
                raise ValueError('Incomplete paired pilot verification schedule')
        if pair == GROW:
            payload.extend(here / name for name in GROW_WORKERS)
        if pair == ADVANCE:
            payload.extend(here / name for name in ADVANCE_WORKERS)
        if pair == VOYAGE:
            if runner == 'queue_line.py':
                payload.extend(here / name for name in ('queue_line.py', 'line_gate.py'))
            payload.extend(here / name for name in VOYAGE_WORKERS)
        if pair == TRAVERSE:
            if runner == 'queue_fork.py':
                payload.extend(here / name for name in ('queue_fork.py', 'fork_receipt.py'))
            payload.extend(here / name for name in TRAVERSE_WORKERS)
        if pair == SUMMIT:
            payload.extend(here / name for name in SUMMIT_WORKERS)
        if pair == ASCENT:
            payload.extend(here / name for name in ASCENT_WORKERS)
        if pair == REACH:
            payload.extend(here / name for name in REACH_WORKERS)
        if pair == SUSTAIN:
            payload.extend(here / name for name in SUSTAIN_WORKERS)
        if pair == SWEEP:
            payload.extend(here / name for name in SWEEP_WORKERS)
        if pair == CACHE_STAGE:
            payload.extend(here / name for name in CACHE_STAGE_WORKERS)
        if pair == CREDIT_STAGE:
            payload.extend(here / name for name in CREDIT_STAGE_WORKERS)
        if pair == STRIDE:
            payload.extend(here / name for name in STRIDE_WORKERS)
        if pair == ROUTE:
            payload.extend(here / name for name in ROUTE_WORKERS)
        if pair == LAG:
            payload.extend(here / name for name in LAG_WORKERS)
        if pair == CADENCE:
            payload.extend(here / name for name in CADENCE_WORKERS)
        if pair == OUTLOOK:
            payload.extend(here / name for name in OUTLOOK_WORKERS)
        if pair == UNROLL:
            payload.extend(here / name for name in UNROLL_WORKERS)
        if pair == SEQUENCE:
            payload.extend(here / name for name in SEQUENCE_WORKERS)
        if pair == STITCH:
            payload.extend(here / name for name in STITCH_WORKERS)
        if pair == AGE:
            payload.extend(here / name for name in AGE_WORKERS)
        if pair == PLACEMENT:
            payload.extend(here / name for name in PLACEMENT_WORKERS)
        if pair == CONTEXT:
            payload.extend(here / name for name in CONTEXT_WORKERS)
        if pair == ANCHOR:
            payload.extend(here / name for name in ANCHOR_WORKERS)
        if pair == TEMPO:
            payload.extend(here / name for name in TEMPO_WORKERS)
        if pair == FORECAST:
            payload.extend(here / name for name in FORECAST_WORKERS)
        if pair in _COMPLETED_PAIRS:
            payload.extend(here / name for name in RELAY_WORKERS)
        payload.extend(here / name for name in (
            'queue_circuit.py', 'circuit_gate.py', 'queue_span.py', 'span_window.py', 'circuit_window.py',
            'circuit_parents.py', 'circuit_registration.py', 'circuit_rule.py', 'queue_frontier.py',
            'descriptor_gate.py', 'queue_stream.py', 'stock_gate.py', 'early_duplex.py',
            'queue_shared.py', 'group_panels.py'))
        harnesses = {'queue_warm.py'}
    if 'queue_frontier.py' in harnesses or root.name == 'cloud-frontier-e849':
        if (harnesses != {'queue_frontier.py'} or tuple(j['name'] for j in plan['jobs']) != FRONTIER
                or any(j['args'][-1] != '.neural/progress-e599' for j in plan['jobs'])):
            raise ValueError('Expected the E849 pair with the E599 simulator')
        payload.extend(here / name for name in ('queue_frontier.py', 'descriptor_gate.py', 'queue_stream.py',
                                                 'stock_gate.py', 'early_duplex.py'))
        harnesses = {'queue_shared.py'}
    if 'queue_stream.py' in harnesses or root.name == 'cloud-stream-e844':
        if (harnesses != {'queue_stream.py'} or tuple(j['name'] for j in plan['jobs']) != STREAM
                or any(j['args'][-1] != '.neural/progress-e599' for j in plan['jobs'])):
            raise ValueError('Expected the E844 pair with the E599 simulator')
        payload.extend(here / name for name in ('queue_stream.py', 'stock_gate.py', 'early_duplex.py'))
        harnesses = {'queue_shared.py'}
    if 'queue_late.py' in harnesses or root.name == 'cloud-late-e834':
        if (harnesses != {'queue_late.py'} or tuple(j['name'] for j in plan['jobs']) != LATE
                or any(j['args'][-1] != '.neural/progress-e448' for j in plan['jobs'])):
            raise ValueError('Expected the E834 pair with the E448 simulator')
        payload.append(here / 'queue_late.py')
        harnesses = {'queue_window_curve.py'}
    if 'queue_mechanics.py' in harnesses or root.name == 'cloud-mechanics-e770':
        if (harnesses != {'queue_mechanics.py'} or tuple(j['name'] for j in plan['jobs']) != MECHANICS
                or any(j['args'][-1] != '.neural/progress-e599' for j in plan['jobs'])):
            raise ValueError('Expected the E770 pair with the E599 simulator')
        payload.extend(here / name for name in ('queue_mechanics.py', 'early_duplex.py'))
        harnesses = {'queue_shared.py'}
    if 'queue_balance.py' in harnesses or root.name == 'cloud-balance-e786':
        if (harnesses != {'queue_balance.py'} or tuple(j['name'] for j in plan['jobs']) != BALANCE
                or any(j['args'][-1] != '.neural/progress-e599' for j in plan['jobs'])):
            raise ValueError('Expected the E786 pair with the E599 simulator')
        payload.extend(here / name for name in ('queue_balance.py', 'early_duplex.py'))
        harnesses = {'queue_shared.py'}
    if 'queue_interaction.py' in harnesses or root.name == 'cloud-interaction-e815':
        if (harnesses != {'queue_interaction.py'} or tuple(j['name'] for j in plan['jobs']) != INTERACTION
                or any(j['args'][-1] != '.neural/progress-e599' for j in plan['jobs'])):
            raise ValueError('Expected the E815 pair with the E599 simulator')
        payload.extend(here / name for name in ('queue_interaction.py', 'early_duplex.py', 'handoff_crossover.py'))
        harnesses = {'queue_shared.py'}
    if 'queue_menu_cost.py' in harnesses or root.name == 'cloud-cost-e803':
        if (harnesses != {'queue_menu_cost.py'} or tuple(j['name'] for j in plan['jobs']) != MENU_COST
                or any(j['args'][-1] != '.neural/progress-e599' for j in plan['jobs'])):
            raise ValueError('Expected the E803 pair with the E599 simulator')
        payload.extend(here / name for name in ('queue_menu_cost.py', 'early_duplex.py', 'readback_crossover.py'))
        harnesses = {'queue_shared.py'}
    if 'queue_encoder.py' in harnesses:
        harnesses.add('queue_compact_recent.py')
        payload.append(here / 'queue_encoder.py')
    if 'queue_pairing.py' in harnesses:
        harnesses.add('queue_window_curve.py')
        payload.extend(here / name for name in ('queue_pairing.py', 'pairing_settings.py', 'pairing_probe.py'))
    if 'queue_range.py' in harnesses:
        # Local CPU rehearsal replaces --exe only after verifying this package.
        if (harnesses != {'queue_range.py'} or tuple(j['name'] for j in plan['jobs']) != RANGE
                or any(j['args'][-1] != '.neural/progress-e599' for j in plan['jobs'])):
            raise ValueError('Expected the E712 pair with the E599 simulator')
        harnesses.add('queue_span.py')
        payload.append(here / 'queue_range.py')
    if 'queue_span.py' in harnesses:
        harnesses.add('queue_warm.py')
        payload.extend(here / name for name in ('queue_span.py', 'span_window.py'))
    if 'queue_switch.py' in harnesses:
        harnesses.add('queue_warm.py')
        payload.append(here / 'queue_switch.py')
    if {'queue_phase.py', 'queue_baseline.py', 'queue_tiling.py', 'queue_shared.py'} & harnesses:
        build = 'E599' if {'queue_tiling.py', 'queue_shared.py'} & harnesses else 'E552'
        if len(harnesses) != 1 or any(j['args'][-1] != '.neural/progress-'+build.lower() for j in plan['jobs']):
            raise ValueError(f'Expected {build} for both matched jobs')
        worker, = harnesses
        harnesses.add('queue_warm.py')
        payload.extend(here / name for name in (worker, 'group_panels.py'))
    elif 'queue_group.py' in harnesses:
        harnesses.add('queue_warm.py')
        payload.extend(here / name for name in ('queue_group.py', 'group_panels.py'))
    if 'queue_peer.py' in harnesses:
        harnesses.add('queue_warm.py')
        payload.append(here / 'queue_peer.py')
    if 'queue_warm.py' in harnesses:
        harnesses.add('queue_tail.py')
        payload.append(here / 'queue_warm.py')
    if 'queue_soft.py' in harnesses:
        harnesses.add('queue_tail.py')
        payload.append(here / 'queue_soft.py')
    if 'queue_order.py' in harnesses:
        harnesses.add('queue_tail.py')
        payload.append(here / 'queue_order.py')
    if 'queue_trace.py' in harnesses:
        harnesses.add('queue_tail.py')
        payload.append(here / 'queue_trace.py')
    if 'queue_mix.py' in harnesses:
        harnesses.add('queue_tail.py')
        payload.append(here / 'queue_mix.py')
    if 'queue_tail.py' in harnesses:
        harnesses.add('queue_window_curve.py')
        payload.append(here / 'queue_tail.py')
    if 'queue_window_curve.py' in harnesses:
        harnesses.add('queue_ordered_curve.py')
        payload.extend(here / name for name in ('queue_window_curve.py', 'window_worker.py',
                                               'checkpoint_window.py', 'window_archive.py'))
    if 'queue_ordered_curve.py' in harnesses:
        harnesses.add('queue_curve.py')
        payload.append(here / 'queue_ordered_curve.py')
    if 'queue_curve.py' in harnesses:
        harnesses.add('queue_compact_recent.py')
        payload.append(here / 'queue_curve.py')
    if 'queue_corp_lag.py' in harnesses:
        harnesses.add('queue_lagged.py')
        payload.extend((here / 'queue_corp_lag.py', here / 'corp_lag_proof.py'))
    if 'queue_lagged.py' in harnesses:
        harnesses.add('queue_compact_recent.py')
        payload.extend((here / 'queue_lagged.py', here / 'lagged_proof.py'))
    if 'queue_compact_recent.py' in harnesses:
        harnesses.add('queue_panel_pair.py')
        payload.extend((here / 'queue_compact_recent.py', here / 'recent_worker.py'))
    if 'queue_panel_pair.py' in harnesses:
        harnesses.update(('queue_duplex.py', 'queue_horizon.py'))
        payload.extend(here / name for name in ('queue_panel_pair.py', 'panel_overlap_clock.py',
                                               'panel_pair_proof.py'))
    if 'queue_cycle.py' in harnesses:
        harnesses.add('queue_duplex.py')
    if 'queue_rate_halves.py' in harnesses:
        harnesses.add('queue_rate.py')
    if harnesses.intersection({'queue_catalogue.py', 'queue_rate.py', 'queue_uncertainty.py', 'queue_heads.py',
                               'queue_links.py', 'queue_structured.py', 'queue_robust.py', 'queue_focus.py', 'queue_paired.py',
                               'queue_boost.py', 'queue_sample.py', 'queue_horizon.py', 'queue_duplex.py'}):
        payload.append(here / 'queue_catalogue.py')
    if 'queue_duplex.py' in harnesses:
        payload.extend((here / 'queue_duplex.py', here / 'duplex_worker.py'))
    if 'queue_cycle.py' in harnesses:
        payload.append(here / 'queue_cycle.py')
    if 'queue_horizon.py' in harnesses:
        payload.append(here / 'queue_horizon.py')
    if 'queue_sample.py' in harnesses:
        payload.append(here / 'queue_sample.py')
    if 'queue_boost.py' in harnesses:
        payload.append(here / 'queue_boost.py')
    if 'queue_rate.py' in harnesses:
        payload.append(here / 'queue_rate.py')
    if 'queue_rate_halves.py' in harnesses:
        payload.append(here / 'queue_rate_halves.py')
    if 'queue_uncertainty.py' in harnesses:
        payload.append(here / 'queue_uncertainty.py')
    if 'queue_robust.py' in harnesses:
        payload.append(here / 'queue_robust.py')
    if 'queue_paired.py' in harnesses:
        payload.append(here / 'queue_paired.py')
    if 'queue_focus.py' in harnesses:
        payload.append(here / 'queue_focus.py')
    if 'queue_links.py' in harnesses:
        payload.append(here / 'queue_links.py')
    if 'queue_structured.py' in harnesses:
        payload.append(here / 'queue_structured.py')
    if 'queue_heads.py' in harnesses:
        payload.append(here / 'queue_heads.py')
    signature = hashlib.sha256()
    for file in payload[1:]:
        signature.update(bytes.fromhex(digest(file)))
    return plan['jobs'], signature.hexdigest(), payload


def repair_pair(root, folder, jobs, signature, store, simulator=None):
    """Bind both unstarted Reuse jobs to one Linux build without changing prior jobs."""
    marker = root / 'reuse-repair.json'
    if not marker.exists() and simulator is None:
        return {}
    saved = json.loads(marker.read_bytes()) if marker.exists() else None
    if simulator is None:
        simulator = root.parent / saved['file']
    path = simulator.resolve(strict=True)
    if (not path.is_relative_to(root.parent) or path.name != 'trace7-sim'
            or not path.is_file() or simulator.is_symlink()):
        raise ValueError('Expected a local Linux simulator under .neural')
    binary = path.read_bytes()
    if not binary.startswith(b'\x7fELF'):
        raise ValueError('Expected a Linux simulator')
    pair = [j for j in jobs if '--reuse' in j['args']]
    if len(pair) != 2:
        raise ValueError('Expected one paired Reuse experiment')
    outputs = {out for j in pair for out in j['outputs']}
    if any(arg == out or arg.startswith(out + '/') for j in jobs if j not in pair
           for arg in j['args'] for out in outputs):
        raise ValueError('Repair would change a dependent job')
    lanes, originals = set(), set()
    for job in pair:
        args = job['args']
        if (not args[0].endswith('/native_trial.py') or args.count('--exe') != 1
                or args.count('--reuse') != 1 or harness_for(job) != 'queue_native.py'):
            raise ValueError('Expected the audited Reuse driver')
        lanes.add(args[args.index('--reuse') + 1])
        originals.add((args[0], args[args.index('--exe') + 1]))
    if lanes != {'scratch', 'imitation'} or len(originals) != 1:
        raise ValueError('Expected matched Reuse lanes')
    config = dict(version=1, base=signature, sha256=hashlib.sha256(binary).hexdigest(),
                  replay_rejections=True, jobs=[j['name'] for j in pair])
    key = hashlib.sha256(json.dumps(config, sort_keys=True).encode()).hexdigest()
    record = dict(config, key=key, file=path.relative_to(root.parent).as_posix())
    if saved is not None and record != saved:
        raise ValueError('Pinned simulator repair changed')
    for job in pair:
        name = job['name']
        if QueueArchive(store, name, signature).restore(folder / (name + '.original.tar.gz')):
            raise ValueError('Cannot switch simulator after a Reuse checkpoint')
    if saved is None:
        with marker.open('x') as out:
            json.dump(record, out, sort_keys=True)
    (folder / 'repaired-sim').write_bytes(binary)
    for job in pair:
        args = job['args']
        args[args.index('--exe') + 1] = '.neural/repaired-sim'
    plan = json.loads((root / 'jobs.json').read_bytes())
    (folder / 'jobs.json').write_text(json.dumps(dict(plan, jobs=jobs, repair=record), indent=2))
    print('Reuse pair simulator', config['sha256'], 'archive', key, flush=True)
    return dict.fromkeys(config['jobs'], key)


def check_detached(ssh, prefix, directory, payload, pending):
    """Prove this workspace still holds the interrupted job before following it."""
    import stat
    with ssh.open_sftp() as files:
        files.get_channel().settimeout(90)
        files.chdir(directory)
        reports = set(files.listdir('reports'))
        name = pending[0][1]['name'] + '.log'
        if name not in reports or not stat.S_ISREG(files.lstat('reports/' + name).st_mode):
            raise RuntimeError('Missing detached job report')
        if any(r.startswith(job['name'] + '.') for _, job, _, _ in pending[1:] for r in reports):
            raise RuntimeError('A subsequent job may already have started')
    checks = '\n'.join(f'{digest(path)}  {path.name}' for path in payload)
    execute(ssh, prefix + f"echo '{checks}' | sha256sum -c --quiet -")


def wait_for_idle(receipt, root):
    """Wait for a clean handoff. Only session.claim can consume the idle ticket."""
    receipt = receipt.resolve(strict=True)
    if (receipt.name != 'lease.json' or receipt.parent.parent.parent != root.parent
            or not re.fullmatch('attempt-[0-9a-f]{32}', receipt.parent.name)):
        raise ValueError('Expected a project lease under this checkout')
    lease = json.loads(receipt.read_bytes())
    print('waiting for supervised worker', lease['id'], flush=True)
    while True:
        if (not receipt.with_suffix('.project').is_file() or not available(receipt, lease)
                or json.loads(receipt.read_bytes()) != lease):
            raise RuntimeError('Cannot wait on an expired, unsupervised or changed worker')
        if any(receipt.with_suffix(s).exists() for s in ('.repair', '.interrupted')):
            raise RuntimeError('Resolve the previous queue before starting new work')
        if receipt.with_suffix('.idle').is_file() and not os.path.lexists(receipt.with_suffix('.stream')):
            return
        time.sleep(10)


def run_queue(root, ssm_tools, minutes, ceiling, market, restore_only, native_root=None, reuse=None,
              repair_simulator=None, *, until_done=False, follow_job=None, wait_idle=False):
    import cloud_train
    jobs, signature, payload = plan_inputs(root)
    if wait_idle:
        if not reuse or restore_only or follow_job or repair_simulator or native_root:
            raise ValueError('Waiting requires a new queue on an existing project worker')
        print('pending queue', root.name, signature, flush=True)
        wait_for_idle(reuse, root)
        if plan_inputs(root)[1] != signature:
            raise ValueError('Queue changed while waiting for the worker')
    folder = root / ('attempt-' + uuid4().hex)
    folder.mkdir()
    print(folder, signature, flush=True)
    r2, = credentials(ssm_tools, ['r2-checkpoints'])
    store = archives(root.name, r2)['scratch']
    repairs = repair_pair(root, folder, jobs, signature, store, repair_simulator)
    if repairs:
        payload[1] = folder / 'jobs.json'
        payload.append(folder / 'repaired-sim')
    native_pending = {}
    if native_root:
        native_stores = archives(native_root.name, r2)
        seed_folder = folder / 'native'
        seed_folder.mkdir()
        native_pending = cloud_train.restore(native_root, native_stores, seed_folder)
        for file in cloud_train.PAYLOAD:
            if not (native_root / file).is_file() or (native_root / file).is_symlink():
                raise ValueError('Missing native input')
    restored = {}
    pending = []
    for i, job in enumerate(jobs):
        name = job['name']
        archive = QueueArchive(store, name, repairs.get(name, signature))
        path = folder / (name + '.tar.gz')
        previous = archive.restore(path)
        if previous:
            contents(path, job, terminal=previous['complete'])
            restored[name] = path
            print('recovered', name, previous['step'], previous['complete'], flush=True)
        if not previous or not previous['complete']:
            pending.append((i, job, archive, previous))
    if follow_job is not None and (not reuse or restore_only or native_pending or not pending
                                   or pending[0][1]['name'] != follow_job):
        raise ValueError('Expected the first incomplete job on an existing lease')
    if restore_only or not (pending or native_pending or reuse):
        return
    import paramiko
    vast = Vast(*credentials(ssm_tools, ['vast-api-key']))
    cmd = [str(Path(__file__).with_name('cloud_train.py').resolve()),
           '--ssm-tools', str(ssm_tools.resolve()), str(root)]
    scope = dict(queue=signature, native=native_root.name if native_root else None)
    with session(vast, folder, cmd, 32, IMAGE, minutes, ceiling, market, scope,
                 reuse=reuse, until_done=until_done, follow=follow_job is not None) as (connection, workers):
        if native_pending:
            ssh = cloud_train.worker(connection, native_root, seed_folder, native_pending, native_stores,
                                     workers, reuse=bool(reuse))
            for lane in native_pending:
                print('retired', lane, native_stores[lane].prune(), flush=True)
        elif pending:
            ssh = connection()
        if not pending:
            return
        # Runtime identity and cache keys contain absolute worker paths.
        directory = '/tmp/trace7-' + signature[:24]
        prefix = (f'cd {directory} && export PATH="$PWD:/opt/conda/bin:$PATH" '
                  'CUBLAS_WORKSPACE_CONFIG=:4096:8 OMP_NUM_THREADS=2 MKL_NUM_THREADS=2 '
                  'PYTHONNOUSERSITE=1 && ')
        if follow_job is not None:
            check_detached(ssh, prefix, directory, payload, pending)
        else:
            ssh = deploy(connection, ssh, prefix, directory, folder, jobs, pending, payload, restored, reuse, repairs)
        for i, job, archive, previous in pending:
            env = 'export TRACE7_REPLAY_REJECTIONS=1 && ' if job['name'] in repairs else ''
            ssh = snapshot_job(connection, ssh, prefix + env, directory, folder, i, job, archive, previous,
                               attached=job['name'] == follow_job)


class InputSeed(NamedTuple):
    directory: str
    sha256: str
    jobs_sha256: str


def stage_controls(connection, ssh, directory, inputs, budget):
    """Transfer a fresh lane's small control files together. Preserve the per-file manifest."""
    names = set()
    hashes = []
    remaining = 4 * 1024**2
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / '_controls.tar.gz'
        with path.open('xb') as raw, gzip.GzipFile(filename='', mode='wb', fileobj=raw, mtime=0) as out, \
                tarfile.open(fileobj=out, mode='w', format=tarfile.GNU_FORMAT) as archive:
            for src, name in inputs:
                if (name in names or not re.fullmatch(r'(?:jobs|lanes)\.json|[a-z][a-z0-9_]*\.py', name)
                        or src.name != name or len(name) > 96 or not src.is_file()
                        or src.resolve(strict=True) != src.absolute() or src.stat().st_size > remaining):
                    raise ValueError('Invalid deployment control')
                names.add(name)
                with src.open('rb') as handle:
                    data = handle.read(remaining + 1)
                remaining -= len(data)
                if remaining < 0:
                    raise ValueError('Deployment controls too large')
                entry = tarfile.TarInfo(name)
                entry.size = len(data)
                archive.addfile(entry, io.BytesIO(data))
                hashes.append(f'{hashlib.sha256(data).hexdigest()}  {name}')
        expected = f'{digest(path)}  {path.name}'
        ssh, sent = stage(connection, ssh, directory, [(path, path.name)], budget=budget)
        if sent != [expected]:
            raise ValueError('Deployment controls changed in transit')
        unpack = (f"test -f {path.name} && ! test -L {path.name} && "
                  f"echo '{expected}' | sha256sum -c --quiet - && tar xkzf {path.name} && ")
        return ssh, hashes, unpack


def deploy(connection, ssh, prefix, directory, folder, jobs, pending, payload, restored, reuse, repairs,
           *, budget=None, manifest='uploaded.sha256', seed=None):
    # Recheck the actual two GPU traces on every route deployment, including
    # re-entry. Packaging and CPU rehearsals can proceed before qualification.
    if any(job['name'] in ROUTE for job in jobs):
        if tuple(job['name'] for job in jobs) != ROUTE:
            raise ValueError('Incomplete route deployment')
        import route_admission
        route_admission.admission()
    if seed:
        if (not all(re.fullmatch('/tmp/trace7-[a-f0-9]{24}', d) for d in (directory, seed.directory))
                or seed.directory == directory
                or not re.fullmatch('[a-f0-9]{64}', seed.sha256)
                or [p.name for p in payload[:2]] != ['inputs.tar.gz', 'jobs.json']):
            raise ValueError('Invalid shared input source')
        # Keep the original payload intact for signatures and detached-job checks.
        payload = payload[1:]
        if reuse:
            # Preserve interrupted results without importing anything from the old lane.
            prior = directory + '-prior-' + uuid4().hex
            execute(ssh, f'! test -L {directory} && if test -d {directory}; then mv -T -- {directory} {prior}; fi')
    workspace(ssh, directory, ['reports'], ['inputs.tar.gz'] if reuse and not seed else [])
    needed = {'/'.join(a.split('/')[:2]) for _, j, _, _ in pending for a in j['args'] if a.startswith('.neural/')}
    inputs = [(src, src.name) for src in payload]
    unpack = ['inputs.tar.gz']
    for job in jobs:
        name = job['name']
        if name in restored and (needed.intersection(job['outputs']) or any(
                name == j['name'] for _, j, _, _ in pending)):
            src = restored[name]
            inputs.append((src, src.name))
            unpack.append(src.name)
    if seed and any(name == 'inputs.tar.gz' for _, name in inputs):
        raise ValueError('Shared input name collision')
    controls = ''
    if seed and budget is not None and not restored and not repairs and len(inputs) >= 4:
        ssh, hashes, controls = stage_controls(connection, ssh, directory, inputs, budget)
    else:
        ssh, hashes = stage(connection, ssh, directory, inputs, budget=budget)
    copy = ''
    if seed:
        if hashes[0] != f'{seed.jobs_sha256}  jobs.json':
            raise ValueError('Queue plan changed during deployment')
        # Never link the workspaces. Verify the copy alongside this lane's own recovery files.
        source = seed.directory + '/inputs.tar.gz'
        copy = (f'! test -L {seed.directory} && test -f {source} && ! test -L {source} && '
                f'cp -PT --remove-destination -- {source} inputs.tar.gz && '
                'test -f inputs.tar.gz && ! test -L inputs.tar.gz && ')
        hashes = [f'{seed.sha256}  inputs.tar.gz', *hashes]
    checks = '\n'.join(hashes)
    (folder / manifest).write_text(checks + '\n')
    unpack_cmd = ' && '.join('tar xzf ' + name for name in unpack)
    if repairs:
        unpack_cmd += ' && install -m 700 repaired-sim .neural/repaired-sim'
    info = execute(ssh, prefix + controls + copy + f"echo '{checks}' | sha256sum -c --quiet - && {unpack_cmd} && "
                   "bun --version && python -c 'import torch,numpy; print(torch.__version__, "
                   "torch.cuda.get_device_name(0))' && (command -v ncu || true)")
    print('worker', repr(info[-200:]), flush=True)
    for _, job, _, _ in pending:
        if job['name'] in LATE:
            import late_cache
            ssh = late_cache.deploy(connection, ssh, directory, job['name'], budget)
    return ssh


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--ssm-tools', required=True, type=Path)
    p.add_argument('root', type=Path)
    p.add_argument('action', choices=('run', 'restore'))
    p.add_argument('--native-first', type=Path)
    p.add_argument('--reuse-lease', type=Path)
    p.add_argument('--wait-idle', action='store_true',
                   help='Wait for the previous queue to finish on --reuse-lease without renting')
    p.add_argument('--follow-job', help='Reattach to this detached job after a controller interruption')
    p.add_argument('--repair-reuse-simulator', type=Path)
    p.add_argument('--minutes', type=int)
    p.add_argument('--max-hourly', type=float)
    p.add_argument('--market', choices=('on-demand', 'bid'), default='on-demand')
    p.add_argument('--until-done', action='store_true',
                   help='Keep this on-demand worker across queues while supervised and within the rolling budget')
    args = p.parse_args()
    if args.until_done and (args.market != 'on-demand' or args.action != 'run'):
        p.error('Use --until-done with an on-demand run')
    root = args.root.resolve(strict=True)
    if root.parent != Path(__file__).resolve().parents[2] / '.neural':
        p.error('Expected experiment directory directly below game/.neural')
    if args.repair_reuse_simulator and not args.reuse_lease:
        p.error('Pin an unstarted Reuse pair only while repairing a retained lease')
    if args.reuse_lease:
        if args.action != 'run' or args.minutes is not None or args.max_hourly is not None:
            p.error('Use run without new spending limits to resume an existing lease')
    elif args.action == 'run' and not (args.minutes and 1 <= args.minutes <= 1440 and
                                     args.max_hourly and 0 < args.max_hourly < float('inf')):
        p.error('Specify an hourly ceiling and at most one day')
    native = args.native_first.resolve(strict=True) if args.native_first else None
    if native and (native.parent != root.parent or native == root):
        p.error('Expected a separate native experiment under game/.neural')
    run_queue(root, args.ssm_tools, args.minutes, args.max_hourly, args.market, args.action == 'restore',
              native, args.reuse_lease, args.repair_reuse_simulator, until_done=args.until_done,
              follow_job=args.follow_job, wait_idle=args.wait_idle)
