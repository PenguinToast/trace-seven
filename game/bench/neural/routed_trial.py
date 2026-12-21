"""E1158. Isolated seeded actor qualification on one otherwise idle device.

python -IB routed_trial.py sustain-a INPUTS.TAR.GZ sweep-a-deals.json libactor_route.so
Use the shared E1148 package, the E1112 training registration and router,
and the six adjacent source files below. Set CUDA_VISIBLE_DEVICES to one
GPU and CUBLAS_WORKSPACE_CONFIG=:4096:8. With --check and CUDA hidden,
only verify files and import the isolated runtime. No reference labels,
saved choices or stored histories drive play. No training or publication.
"""
import argparse
from contextlib import nullcontext
import gc
from hashlib import file_digest, sha256
import json
from math import isfinite
import os
from pathlib import Path
import random
import re
import sys
import tarfile
from tempfile import TemporaryDirectory
from time import perf_counter
from unittest.mock import patch


PACKAGE = '97992327e8da14397c609fc7e009a9285c6cbb2d5e4c21fe795be0f57fb483c8'
RUNTIME = 'e64ece605ab57b3b2d20f1c46e4b0a359e69c87936866b5ddf001d70083449d8'
ROUTER = '4a693f4581cfe3b5902aeb84fd3510b3a797d9add22910a38bdc661decde4845'
ACTOR = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
DECODER = '1a780cb0d4cfff8008eba0bf5d09c8eb567d10ae8aa737346d71b2c774c88d0f'
SOURCES = {
    'routed_upload.py': '2bcdced46b6161c13172cba41d5931cc38257485ddf70c94aa71004461af94a6',
    'actor_route.py': 'd2efb7cb0e4a6b2026a7c4335514c7371ce23ffce9127df2e9c9790af4c1d4fe',
    'actor_graph.py': 'b7c3410f605bbf2bc1c4ef932ba116e9b0c073d54a58316383b8f19a025e088a',
    'actor_receive.py': 'd97a9e572a052706e9cec45f76265715c35d13a13bd7eecda30625bf413cb6e2',
    'actor_drift.py': '6ca634624a4fbe1e90e08effff33a4c991ae5b0854c4644b73f6e60a5cab41a0',
    'dual_report.py': 'b102a183d056335691033562fd6a9dd6987e852bbfa2ffb610aa66cc07a0ad94',
}
# Original Sweep training draws on its *later* endpoints, one parent per device.
JOBS = {
    'sustain-a': (1601, 'cf92e7b6fe21be561bca242932a567c9eb8e577590525ee7e77568efce01fdb5',
                  'ea9680d68b2f2a4766b7099f0b569a09495c5c77c6ad284d7616bea6d507ba09'),
    'sustain-b': (1609, '504370301a87b84887b47ec0c5a7530960347046f3405807c5740e8bf0b99468',
                  'a8df47652143762531f2590898c74fca117a44edd4c26f6896f8f7b67076c5eb'),
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()).hexdigest()


def write(path, raw, pin):
    require(sha256(raw).hexdigest() == pin, 'Changed '+path.name)
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('xb') as output:
        output.write(raw)


def prepare(root, job, archive, deals, router):
    """Materialize a small allowlist, independent of retired per-device files."""
    _, workload, parent = JOBS[job]
    private = {'.neural/progress-e1147': ('actor', ACTOR),
               '.neural/libframe_offsets.so': ('decoder.so', DECODER),
               f'.neural/study/{job}/parent.pt': ('parent.pt', parent)}
    prefix, sources = '.neural/bounded-ab-source/', {}
    with archive.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() == PACKAGE, 'Changed E1148 package')
        f.seek(0)
        with tarfile.open(fileobj=f, mode='r|gz') as tar:
            for member in tar:
                if member.name in private:
                    name, pin = private.pop(member.name)
                    require(member.isfile(), 'Invalid binary or parent')
                    write(root/name, tar.extractfile(member).read(), pin)
                elif member.name.startswith(prefix):
                    name = member.name[len(prefix):]
                    if name == 'data/cards.json' or re.fullmatch(r'bench/neural/\w+\.py', name):
                        require(member.isfile() and name not in sources, 'Invalid actor source')
                        raw = tar.extractfile(member).read()
                        sources[name] = sha256(raw).hexdigest()
                        write(root/name, raw, sources[name])
    require(not private and len(sources) == 156 and digest(sources) == RUNTIME, 'Incomplete E1148 runtime')
    for name, pin in SOURCES.items():
        write(root/'bench/neural'/name, Path(__file__).with_name(name).read_bytes().replace(b'\r\n', b'\n'), pin)
    write(root/'deals.json', deals.read_bytes(), workload)
    write(root/'router.so', router.read_bytes(), ROUTER)


def schedule(job):
    warm = ('dense', 'routed', 'routed', 'dense')
    require(job in JOBS, 'Unknown training lane')
    return ('dense', 'checked', *(warm if job == 'sustain-a' else warm[2:]+warm[:2]))


def qualify(job, rows):
    """Check the cold replay and each repeat against one original dense primary."""
    require(tuple(r['arm'] for r in rows) == schedule(job), 'Missing or reordered trial')
    first = rows[0]['identity']
    hashes = {'observations', 'outcomes', 'choices', 'rollout', 'behavior'}
    require(first.keys() == hashes | {'rows', 'decisions'} and 0 < first['decisions'] <= first['rows']
            and all(re.fullmatch('[0-9a-f]{64}', first[k]) for k in hashes), 'Incomplete identity')
    for index, row in enumerate(rows):
        require(row['identity'] == first, 'Routed or repeated primary changed at call '+str(index))
        stats, upload, route = row['arena'], row['upload'], row['route']
        require(stats['games'] == 432 and stats['batches'] == upload['frames'] > 0
                and stats['neural_steps'] == upload['rows'] == first['rows']
                and stats['upload_bytes'] == upload['upload_bytes'] > 0
                and isfinite(row['seconds']) and row['seconds'] > 0, 'Wrong primary accounting')
        if row['arm'] == 'dense':
            require(route is None, 'Mixed reference path')
        else:
            require(route is not None and 0 < route['rows'] <= upload['indexed']
                    and 0 < route['calls'] <= stats['batches']
                    and route['calls'] + route['dense_calls'] == stats['batches']
                    and route['rows'] + route['dense_rows'] == first['rows']
                    and route['checked'] == (route['calls'] if index == 1 else 0)
                    and route['bytes'] + upload['indexed_bytes'] <= upload['upload_bytes'],
                    'Incomplete route coverage')
    times = {arm: sum(r['seconds'] for r in rows[2:] if r['arm'] == arm)
             for arm in ('dense', 'routed')}
    return dict(identity=first, times=times, saved_fraction=1-times['routed']/times['dense'],
                fully_warm=all(not r['new_graphs'] for r in rows[2:]))


def reset(seed):
    import numpy as np
    import torch
    random.seed(seed)
    np.random.seed(seed)
    torch.manual_seed(seed)
    require(torch.initial_seed() == seed, 'Changed per-seat RNG seed')


def identity(results, histories, sim, rows):
    import native
    import native_audit
    # Qualification concerns primary self-play only. Reject a retirement and
    # never claim this cross-implementation check is an independent TS audit.
    native_audit._complete(432, results, sim.trace, sim.digests)
    require(sum(map(len, sim.trace)) == rows
            and all(re.fullmatch('[a-f0-9]{64}', h) for h in sim.digests), 'Incomplete visible histories')
    _, _, rollout, behavior, decisions, _ = native._prepare_credit(results, histories, 432, False, None)
    return dict(choices=digest(sim.trace), observations=digest(sim.digests), outcomes=digest(results),
                rollout=rollout.hexdigest(), behavior=behavior.hexdigest(),
                rows=rows, decisions=decisions)


def primary(root, seed, arm, net, graphs):
    import torch
    import arena
    from descriptor_carry import Update
    import native
    import routed_upload
    import stock_upload

    sim = native.Manual(root/'deals.json', root/'actor', shadow=True, defer_hashes=True)
    config = dict(runtime='bun', parallel=384, seed=sim.spec['seed'], maxSteps=native.POLICY_LIMIT,
                  bf16=True, profile=True)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]
    mode = nullcontext() if arm == 'dense' else routed_upload.install(root/'router.so', verify=arm == 'checked')
    reports, update = [], Update(True)

    def capture(line, **kwargs):
        reports.append(json.loads(line)['arena'])

    gc.collect()
    reset(seed)
    net.eval()
    net._catalog = None
    graphs.invalidate_catalog()
    original = len(graphs.entries)
    torch.cuda.synchronize()
    torch.cuda.reset_peak_memory_stats()
    resident = torch.cuda.memory_allocated()
    start = perf_counter()
    with (patch.object(arena, 'print', capture, create=True), update.collect(), mode as route,
          stock_upload.upload(vars(native), root/'decoder.so') as active):
        results, histories = native.play(config, jobs, {'net': net}, sample=True, record=True,
                                         simulator=sim, graphs={'net': graphs}, packed_rollout=True)
        upload = active.finish()
    torch.cuda.synchronize()
    seconds = perf_counter()-start
    require(len(reports) == 1 and not graphs.oom and update.receipt['rows'] == upload['rows']
            and update.receipt['frames'] == upload['frames'], 'Incomplete descriptor trial')
    peak = torch.cuda.max_memory_allocated()
    proof = identity(results, histories, sim, upload['rows'])
    return dict(arm=arm, seconds=seconds, identity=proof, arena=reports[0], route=route, upload=upload,
                new_graphs=len(graphs.entries)-original+(route['captures'] if route else 0),
                resident_bytes=resident, peak_bytes=peak, incremental_bytes=peak-resident)


def run(root, job, check):
    sys.path.insert(0, str(root/'bench/neural'))
    import numpy as np
    import torch
    import arena
    import native
    import native_audit
    import descriptor_carry
    import routed_upload
    import stock_upload
    for module in (native, native_audit, arena, descriptor_carry, routed_upload, stock_upload):
        require(Path(module.__file__).resolve() == root/'bench/neural'/(module.__name__+'.py'),
                'Unexpected actor import')
    require(native.play is arena.play and hasattr(native.Driver, '_requests')
            and arena.descriptor_rows is None, 'Missing indexed rollout hooks')
    seed, workload, parent = JOBS[job]
    spec = native.Manual(root/'deals.json', root/'actor', shadow=True, defer_hashes=True).spec
    require(spec['games'] == len(spec['pairs']) == 432 and spec['parallel'] == 384, 'Changed registration')
    meta = dict(job=job, parent=parent, deals=workload, seed=seed, simulator=ACTOR, router=ROUTER,
                package=PACKAGE, torch=torch.__version__, numpy=np.__version__)
    if check:
        require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Hide CUDA during preparation checks')
        return dict(**meta, mode='package-only')
    require(os.environ.get('TRACE7_WIRE_LISTS') != '1', 'Expected full descriptor packets')
    require(torch.cuda.is_available() and torch.cuda.device_count() == 1 and torch.cuda.is_bf16_supported()
            and torch.__version__ == '2.9.1+cu128' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8',
            'Need a single pinned E1148 CUDA device')
    (root/'actor').chmod(0o700)
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.utils.deterministic.fill_uninitialized_memory = False
    torch.set_float32_matmul_precision('high')
    reset(seed)
    schema = torch.load(root/'parent.pt', map_location='cpu', weights_only=True)['schema']
    net, state = native.load(root/'parent.pt', schema, 'cuda')
    require(state['metadata']['teacher_free'] is True
            and state['config'] == dict(width=192, depth=3, mechanics=True)
            and net.spec['profile'] == 'manual-compact-9-pass', 'Unexpected Scratch policy')
    del state
    net.eval().requires_grad_(False)
    actors = {arm: native.RolloutGraphs(net, True, compact=True) for arm in ('dense', 'routed')}
    rows = []
    for arm in schedule(job):
        rows.append(primary(root, seed, arm, net, actors['dense' if arm == 'dense' else 'routed']))
        if len(rows) > 1:
            changed = sorted(k for k, v in rows[0]['identity'].items() if rows[-1]['identity'][k] != v)
            require(not changed, 'Different trajectory on '+arm+' in '+', '.join(changed))
    return dict(**meta, mode='primary-only', device=torch.cuda.get_device_name(), rows=rows,
                **qualify(job, rows))


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('job', choices=JOBS)
    for item in ('archive', 'deals', 'router'):
        cli.add_argument(item, type=Path)
    cli.add_argument('--check', action='store_true')
    args = cli.parse_args()
    require(sys.flags.isolated and sys.dont_write_bytecode, 'Use python -IB')
    with TemporaryDirectory(prefix='e1158-') as folder:
        root = Path(folder).resolve()
        prepare(root, args.job, args.archive, args.deals, args.router)
        print(json.dumps(run(root, args.job, args.check), allow_nan=False))
