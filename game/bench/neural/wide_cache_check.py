"""E1412. Match dense output with all 19 paired graph sizes resident.

Run once per failure in the isolated E1405 environment. Both the
26% actor limit and an optional tighter quota are local to this process. Never mutate the cloud actor.
"""
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import inference
import wide_bench as bench
import wide_cache as cache


def resident():
    torch.cuda.synchronize()
    return [round(f()/2**20, 2) for f in (torch.cuda.memory_allocated, torch.cuda.memory_reserved)]


def outputs(graphs, inputs, *, control=False):
    with torch.autocast('cuda', dtype=torch.bfloat16):
        answer = inference.RolloutGraphs.__call__(graphs, *inputs) if control else graphs(*inputs)
    return tuple(None if x is None else x.detach().cpu() for x in answer)


def identical(ref, got):
    for x, y in zip(ref, got, strict=True):
        if x is None:
            require(y is None, 'Changed output fields')
        else:
            require(x.dtype == y.dtype and x.shape == y.shape and
                    torch.equal(x.contiguous().view(torch.uint8), y.contiguous().view(torch.uint8)),
                    'Changed dense inference')


def prime(graphs):
    # Exercise all shape classes. Copy the first actual observation from a
    # captured single-seat compact graph, pad the rest as in normal replay.
    candidates = [k for k in graphs.entries if k[1:] == (160, 32)]
    template = tuple(t[:1].clone() for t in graphs.entries[min(candidates)][0])
    result = {}
    for n, sizes in ((32, inference.COMPACT_SIZES), (64, inference.SIZES)):
        for size in sizes:
            if size > 512:
                break
            k = inference.bucket(size, 160, n, compact=True)
            if k not in graphs.entries:
                graphs._prepare(template, k)
            require(k in graphs.entries, 'Missing warm capture')
            if size == 512:
                data = inference.buffers(template, k)
                inference.populate(data, template)
                result[k] = (data, outputs(graphs, data))
    require(len(graphs.entries) == 19 and not graphs.oom and len(result) == 2, 'Wrong cache coverage')
    return result


def probe(graphs, inputs, counts, *, stress=False):
    rows, width = inputs[2].shape[:2]
    require(width == 251 and rows in (248, 384) and len(counts) == rows, 'Wrong failed frame')
    torch.cuda.set_per_process_memory_fraction(.34)
    pool = prime(graphs)
    torch.cuda.synchronize()
    torch.cuda.empty_cache()
    torch.cuda.reset_peak_memory_stats()
    before = resident()
    state = torch.cuda.get_rng_state()
    # Always obtain a successful full reference before constraining the allocator.
    reference = outputs(graphs, inputs, control=True)
    mask = torch.arange(width) < torch.tensor(counts)[:, None]
    require(torch.isfinite(reference[0][mask]).all() and reference[0][~mask].isneginf().all(),
            'Invalid wide action mask')
    peak = lambda: round(torch.cuda.max_memory_reserved()/2**20, 2)
    ref_peak = peak()
    torch.cuda.empty_cache()
    fraction = .19 if stress else .26
    torch.cuda.set_per_process_memory_fraction(fraction)
    # The injected quota is on this process only. Only this diagnostic
    # control catches allocation failure. Never resume inside an exception.
    failed = False
    try:
        control = outputs(graphs, inputs, control=True)
    except torch.cuda.OutOfMemoryError:
        failed = True
    if not failed:
        identical(reference, control)
    torch.cuda.synchronize()
    torch.cuda.empty_cache()
    if stress:
        require(failed, 'Tight quota failed to exercise the control')
    original = set(graphs.entries)
    torch.cuda.reset_peak_memory_stats()
    start = bench.trial.clock()
    identical(reference, outputs(graphs, inputs))
    require(original-set(graphs.entries) == set(pool) and len(graphs.entries) == 17, 'Wrong pressure relief')
    cost = bench.trial.clock()-start
    wide_peak = peak()
    torch.cuda.empty_cache()
    after = resident()
    # Require recapture under the original actor limit even after the stress case.
    torch.cuda.set_per_process_memory_fraction(.26)
    recapture = bench.trial.clock()
    for key, (payload, ref) in pool.items():
        identical(ref, outputs(graphs, payload))
        require(key in graphs.entries, 'Failed recapture')
    elapsed = bench.trial.clock()-recapture
    require(not graphs.oom and len(graphs.entries) == 19 and torch.equal(torch.cuda.get_rng_state(), state),
            'Changed shape coverage or random state')
    return dict(before=before, after=after, wide_full_peak=ref_peak, wide_trimmed_peak=wide_peak,
                cap_MiB=round(fraction*torch.cuda.get_device_properties(0).total_memory/2**20, 2),
                failed_control=failed, tight_quota=stress, restored=resident(), drop_and_score_s=cost, recapture_s=elapsed,
                exact=True)


if __name__ == '__main__':
    from functools import partial
    require(sys.argv[1:] in ([], ['--second'], ['--stress'], ['--second', '--stress']) and os.name == 'nt'
            and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8'
            and torch.cuda.device_count() == 1 and '4090' in torch.cuda.get_device_name()
            and torch.cuda.is_bf16_supported() and torch.cuda.mem_get_info()[0] >= 14*2**30,
            'Use a free local 4090 and E1405 deterministic environment')
    with bench.trial.device_lock(), TemporaryDirectory(dir=Path('.neural').absolute()) as tmp:
        bench.run(Path(tmp), second='--second' in sys.argv, graph_factory=cache.RolloutGraphs,
                  probe=partial(probe, stress='--stress' in sys.argv))
