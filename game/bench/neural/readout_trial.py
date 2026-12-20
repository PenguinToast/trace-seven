"""Compare the ordered actor and fixed readout on a pinned E573 tape.

CPU smoke runs a prefix after validating all 432 games. The CUDA comparison
requires every archived draw and bit-identical log-probability, value and
hidden-state evidence before reporting a speed ratio.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stream_fixture as fixture
from stream_fixture import require


def estimate(records):
    """Apply the capacity rule to measured totals, assuming ordered routing."""
    from actor_capacity import macs, bucket
    from actor_readout import capacity
    frames = packed = dynamic = overflow = slots = kept = ops = 0
    for record in records:
        require(record['proof']['complete'] == 432 and
                sum(f[0] for f in record['frames']) == record['proof']['rows'], 'Incomplete counts')
        for n, b, a, _, legal in record['frames']:
            require(0 < n <= 384 and min(b, a) > 0 and n <= legal <= n*a, 'Invalid compact frame')
            key = bucket(n, b, a, compact=True)
            shape = key or (n, b, a)
            dense = shape[0]*shape[2]
            limit = capacity(key) if key else dense
            if legal + shape[0] - n > limit:
                overflow += 1
                limit = dense
            frames += 1
            dynamic += key is None
            packed += limit < dense
            slots += dense
            kept += limit
            ops += macs(shape)
    # Two width x 4*width FF layers followed by width x width and two scores.
    saved = (slots-kept)*(9*192*192+2*192)
    return dict(frames=frames, dynamic=dynamic, overflow=overflow, packed=packed,
                dense=slots, computed=kept, dense_macs=ops, omitted_macs=saved)


def compare(folder, tag, exe, gpu):
    import torch
    import model, actor_speed
    from actor_readout import CompactReadout
    require(all(Path(sys.modules[name].__file__).parent == folder/'bench/neural'
                for name in ('model', 'actor_speed', 'actor_compact', 'arena', 'inference',
                             'link_reduce', 'native_forward', 'native_replay')),
            'Expected the frozen E573 actor and replay sources')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    if gpu:
        require(torch.cuda.device_count() == 1 and torch.cuda.is_bf16_supported(), 'Expose one BF16 GPU')
    raw = fixture.checked(folder/'scratch.pt', fixture.PARENT)
    path, seed, _ = fixture.tape(folder, tag)
    schedule = json.loads(path.read_bytes())['seed']
    spec = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = model.load(BytesIO(raw), spec, 'cuda' if gpu else 'cpu')
    require(state['metadata']['teacher_free'] is True and
            net.config == dict(width=192, depth=3, mechanics=True), 'Wrong actor')
    net.eval().requires_grad_(False)
    frames, proof = actor_speed.capture(path, exe, net, 432, 0 if gpu else 4)
    target = actor_speed.archived(path, frames)
    actors = [actor_speed.OrderedForward(net, 432), CompactReadout(net, 432)]
    timings, reference, route = [], None, None
    passes = []
    first = int(tag[0] == 'b')
    for iteration in range(5 if gpu else 2):
        elapsed = [None, None]
        for i in (0, 1):
            arm = (i+first+iteration) % 2
            actor = actors[arm]
            if arm:
                actor.coverage.clear()
            start = perf_counter()
            outcome = actor_speed.trial(actor, frames, seed, schedule, 'links')
            end = perf_counter()
            evidence = outcome['evidence']
            if reference is None:
                reference = evidence
            require(evidence == reference and (not gpu or evidence['answers'] == target),
                    'Changed ordered actor or archived CUDA draws')
            if arm:
                if route is None:
                    route = dict(actor.coverage)
                require(route == actor.coverage and route.get('packed', 0) and not route.get('eager'),
                        'Unexpected packing or capture fallback')
            elapsed[arm] = outcome['wall_s']
            if gpu:
                passes.append(dict(arm=arm, start=start, end=end, evidence=evidence, wall_s=elapsed[arm]))
        timings.append(elapsed)
    ordinary, packed = map(sum, zip(*timings[1:]))
    device = dict(passes=passes, device=torch.cuda.get_device_name(0), torch=torch.__version__,
                  cuda=torch.version.cuda, peak_bytes=torch.cuda.max_memory_allocated()) if gpu else {}
    return dict(tag=tag, gpu=gpu, simulator=sha256(exe.read_bytes()).hexdigest(),
                frames=len(frames), proof=proof, evidence=reference, coverage=route,
                seconds=timings, ratio=ordinary/packed if gpu else None, **device)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--counts', type=Path)
    mode.add_argument('--fixture', type=Path)
    parser.add_argument('--tag', choices=fixture.PINS, default='a0')
    parser.add_argument('--exe', type=Path)
    parser.add_argument('--cuda', action='store_true')
    args = parser.parse_args()
    if args.counts:
        data = json.loads(args.counts.read_bytes())['records']
        require(not args.cuda and len(data) >= 4 and len(set(d['workload'] for d in data)) == len(data),
                'Expected separate measured schedules')
        output = dict(fit=estimate(data[:2]), held=estimate(data[2:]))
    else:
        require(args.exe is not None, 'Provide the simulator executable')
        os.environ.update(CUBLAS_WORKSPACE_CONFIG=':4096:8', OMP_NUM_THREADS='1',
                          MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1', TRACE7_POLICY_THREADS='1')
        if not args.cuda:
            os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
        with TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()/'inputs'
            # Authenticate every source before importing the frozen actor. Only
            # the experiment's fixed readout and driver come from this checkout.
            fixture.stage(args.fixture, folder)
            sys.path.insert(0, str(folder/'bench/neural'))
            output = compare(folder, args.tag, args.exe.resolve(strict=True), args.cuda)
    print(json.dumps(output, allow_nan=False))
