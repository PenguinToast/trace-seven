"""E442. Full fixed-input compact-9 actor replay, separate from training.

Each slot times one cold and four alternating warm pairs. All seat histories
start clean on every pass. Archived moves drive the simulator. Independent
policy samples and behavior bytes must match between actors. A numerical
rejection is a completed *negative* result. Incomplete coverage, malformed
inputs, OOM, unsupported software and worker exceptions are job failures.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys
from time import perf_counter, time


DATA = Path('.neural/study/actor-e442')
EXE = '.neural/progress-e436'
SIM = 'dccddabc7c14ac70191ed8706468d1422e2a76830a06f0455d0e3c8ac0a1149b'
CHECKPOINT = 'e6968bf6d2c6954b3d7792743bf8bddcfc78350b35d2765363ec09038c648883'
TAPES = ('curve-a-0-0', 'curve-b-1-0')
SEEDS = (541, 563)
REPEATS = 4
PINS = {
    'curve-a-0-0.json': '7105aa09f84b0983a007c8c26f0c4da05c56c69e24bbc330d32cbb2d1266c72b',
    'curve-a-0-0.choices.json': '618716654edf3812c4fbfddf7fe9f13c320c436a782be0e93f0a7b7ed5789cd4',
    'curve-a-0-0.audit.json': '796ea6a0b5836a8c64d0fb5b2804f1435d7f0ea131faca0df9b2c079cf63165a',
    'curve-b-1-0.json': '2ad7fef51bf996b40522e45dedcbf3ecfff6887699a054abfd6f42e127f26c6b',
    'curve-b-1-0.choices.json': '35ee752adddca8eb4bc423b2d072211922c839723734d3911396b3e94ae42181',
    'curve-b-1-0.audit.json': 'f94cd4eacd61e092ce0629303701b319f78a1cc60a9c6b7328d8d14d174eb7cb',
    'scratch.pt': CHECKPOINT,
}
EXPECTED = (
    dict(frames=1182, observations=165752, slots=33844889, sends=2860503, dynamic=2326,
         wide=0, ordered=163426, ordered_slots=33528544, peak=26),
    dict(frames=1151, observations=167950, slots=34999392, sends=3044241, dynamic=0,
         wide=0, ordered=167950, ordered_slots=34999392, peak=25),
)


def emit(**record):
    print(json.dumps(record, allow_nan=False), flush=True)


def order(slot, iteration):
    return ('stock', 'links') if (slot + iteration) % 2 == 0 else ('links', 'stock')


def parity(results, archived):
    """Called after complete pairs only. Never accept malformed or missing measurements."""
    if not results or len(results) % 2 or any(
            {s['mode'] for s in results[i:i+2]} != {'stock', 'links'} for i in range(0, len(results), 2)):
        raise ValueError('Expected complete actor pairs')
    first = results[0]['evidence']
    reasons = []
    for row in results:
        proof = row['evidence']
        if (set(proof) != {'behavior', 'answers', 'dynamic', 'upload'}
                or proof['dynamic'] != first['dynamic'] or proof['upload'] != first['upload']
                or any(not re.fullmatch('[0-9a-f]{64}', proof[k]) for k in ('behavior', 'answers'))):
            raise ValueError('Changed dispatch, upload or malformed actor evidence')
        for key in ('behavior', 'answers'):
            if proof[key] != first[key] and key not in reasons:
                reasons.append(key)
    if archived is not None and any(r['mode'] == 'stock' and r['evidence']['answers'] != archived for r in results):
        reasons.append('archived_answers')
    return reasons


def guard(device):
    import link_reduce
    try:
        counts = link_reduce.prove(device)
    except AssertionError as error:
        # Only the explicit byte comparison from link_reduce._same is a
        # numerical rejection. Routing assertions and runtime failures escape.
        if re.fullmatch(r'(cuda|cpu) torch\.(float32|bfloat16) slots=\d+ fan=\d+ '
                        r'(forward|backward|upstream): \d+ unequal, \d+ sign differences, max error \S+',
                        str(error)):
            return str(error)
        raise
    if counts != dict(ordered=8, fallback=4):
        raise ValueError('Incomplete ordered link preflight')
    return counts


def dispatch(frames):
    from actor_speed import HEADER, bucket
    sizes = set()
    choices = full = tail = dynamic = upload = readback = 0
    for batch in frames:
        n = len(batch)
        b, a = zip(*(HEADER.unpack_from(x['row'])[:2] for x in batch))
        choices += sum(x > 1 for x in a)
        key = bucket(n, max(b), max(a), compact=True)
        if key is None:
            dynamic += 1
        else:
            sizes.add(key)
        full += n == 384
        tail += n < 64
        upload += 2*n*(4+48+32*max(b)+36*max(a))
        readback += 4*n*(192+1+max(a))
    return dict(frames=len(frames), observations=sum(map(len, frames)), choices=choices, full=full,
                tail=tail, dynamic=dynamic, graphs=len(sizes), upload=upload, readback=readback)


def check_trial(row, timed, ordered):
    proof = row['evidence']
    if (proof['dynamic'] != timed['dynamic'] or proof['upload'] != timed['upload']
            or row['graphs'] != timed['graphs'] or not 0 < row['pack_s'] <= row['wall_s']
            or row['mode'] == 'links' and (row['ordered'] != ordered
                or row.get('ordinary', 0) + ordered != timed['observations']
                or not 0 < row['guard_s'] <= row['pack_s'])):
        raise ValueError('Missing frame, graph or timed guard')


def run(slot, cpu_smoke=None):
    os.environ.setdefault('CUBLAS_WORKSPACE_CONFIG', ':4096:8')
    os.environ['TRACE7_POLICY_THREADS'] = '1'
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import torch
    import actor_speed as actor
    device = 'cpu' if cpu_smoke else 'cuda'
    cuda = device == 'cuda'
    path = DATA/(TAPES[slot]+'.json')
    exe = Path(EXE) if cuda else cpu_smoke
    for name, pin in PINS.items():
        file = DATA/name
        if file.resolve(strict=True) != Path.cwd()/file or sha256(file.read_bytes()).hexdigest() != pin:
            raise ValueError('Actor input hash mismatch: '+name)
    binary = sha256(exe.read_bytes()).hexdigest()
    if cuda and (binary != SIM or torch.cuda.device_count() != 1):
        raise ValueError('Expected one isolated GPU and the E436 simulator')
    torch.set_num_threads(1)
    torch.manual_seed(SEEDS[slot])
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    checkpoint = DATA/'scratch.pt'
    spec = torch.load(checkpoint, map_location='cpu', weights_only=True)['schema']
    net, state = actor.load(checkpoint, spec, device)
    if (spec['profile'] != 'manual-compact-9-pass' or net.width != 192 or net.relation is not None
            or state['metadata'].get('teacher_free') is not True):
        raise ValueError('Expected Scratch compact-9 transfer')
    net.eval()
    limit = 0 if cuda else 4
    frames, proof = actor.capture(path, exe, net, 432, limit)
    layout = proof['layout']
    if ({k: v for k, v in layout.items() if k != 'guard_s'} != EXPECTED[slot]
            or proof['audit']['steps'] != (328237, 331042)[slot]):
        raise ValueError('Changed actor replay')
    timed = dispatch(frames)
    if cuda and (timed['observations'] != layout['observations'] or not timed['tail'] or not timed['full']):
        raise ValueError('Expected the entire dispatch schedule')
    archived = actor.archived(path, frames)
    schedule = json.loads(path.read_bytes())['seed']
    repeats = REPEATS if cuda else 1
    emit(experiment='E442', slot=slot, device=device, precision='bf16' if cuda else 'fp32',
         checkpoint=CHECKPOINT, simulator=binary, seed=SEEDS[slot], schedule=schedule,
         archived_answers=archived, repeats=repeats, timed=timed, **proof)
    start = perf_counter()
    proof = guard(device)
    if isinstance(proof, str):
        emit(status='rejected', reasons=['device_proof'], comparison=proof)
        return
    actors = {'stock': actor.Forward(net, actor._graphs(net), 432, optimized=True),
              'links': actor.OrderedForward(net, 432)}
    if cuda:
        torch.cuda.synchronize()
    emit(preflight=proof, setup_s=perf_counter()-start)
    results = []
    for i in range(1+repeats):
        for mode in order(slot, i):
            model = actors[mode]
            if cuda:
                torch.cuda.reset_peak_memory_stats()
                before = torch.cuda.memory_allocated()
            unix = time()
            row = actor.trial(model, frames, SEEDS[slot], schedule, mode)
            graphs = (model.stock, model.fast) if mode == 'links' else (model.graphs,)
            row.update(iteration=i, graphs=sum(len(g.entries) for g in graphs),
                       unix_start=unix, unix_end=time())
            if cuda:
                row.update(before_bytes=before, peak_bytes=torch.cuda.max_memory_allocated(),
                           reserved_bytes=torch.cuda.max_memory_reserved())
            check_trial(row, timed, layout['ordered'] if cuda else timed['observations'])
            results.append(row)
            emit(**row)
        reasons = parity(results, archived if cuda else None)
        if reasons:
            emit(status='rejected', reasons=reasons, pairs=i+1)
            return
    emit(status='passed' if cuda else 'cpu-smoke', reasons=[], pairs=len(results)//2)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--slot', type=int, choices=(0, 1), required=True)
    parser.add_argument('--cpu-smoke', type=Path, metavar='LOCAL_EXE')
    args = parser.parse_args()
    run(args.slot, args.cpu_smoke)
