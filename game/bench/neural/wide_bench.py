"""Profile the exact E1404 frame on a frozen local network, no training."""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import require
import fork_cuda as trial
import fork_frontier as frontier
import inference
import native
from native_forward import Forward
import wide_actions as wide


def measure(net, inputs, counts, tiled):
    start = trial.clock()
    torch.cuda.reset_peak_memory_stats()
    base = torch.cuda.memory_allocated()
    with torch.autocast('cuda', dtype=torch.bfloat16):
        result = wide.forward(net, inputs, counts) if tiled else net(*inputs)
    dt = trial.clock()-start
    peak = torch.cuda.max_memory_allocated()-base
    cpu = tuple(None if t is None else t.cpu() for t in result)
    return cpu, (round(dt*1000, 3), round(peak/2**20, 3))


def compare(net, inputs, counts):
    require(inference.bucket(len(counts), inputs[1].size(1), max(counts), compact=True) is None,
            'Expected uncaptured frame')
    data = {}
    times = {'dense': [], 'tiled': []}
    for k, mode in enumerate(['dense', 'tiled']+['dense', 'tiled', 'tiled', 'dense']*2):
        result, timing = measure(net, inputs, counts, mode == 'tiled')
        if mode in data:
            for a, b in zip(data[mode], result, strict=True):
                require((a is None and b is None) or torch.equal(a, b), 'Unstable evaluation')
        data[mode] = result
        if k >= 2:
            times[mode].append(timing)
    errors = {}
    for key, a, b in zip(('logits', 'value', 'belief', 'memory'), data['dense'], data['tiled'], strict=True):
        if a is None:
            require(b is None, 'Changed return values')
            continue
        valid = torch.ones_like(a, dtype=torch.bool)
        if key == 'logits':
            valid = torch.arange(a.shape[1]) < torch.tensor(counts)[:, None]
            require(a[~valid].isneginf().all() and b[~valid].isneginf().all(), 'Changed legal action mask')
            p, q = a.softmax(-1), b.softmax(-1)
            errors['greedy_changes'] = int((a.argmax(-1) != b.argmax(-1)).sum())
            errors['max_tv'] = float((p-q).abs().sum(1).max()/2)
            errors['sum_tv'] = float((p-q).abs().sum()/2)
        gap = (a[valid].float()-b[valid].float()).abs()
        require(torch.isfinite(gap).all(), 'Invalid network response')
        errors[key] = dict(unequal=int(gap.count_nonzero()), maximum=float(gap.max()))
    return dict(timings_ms_MiB=times, differences=errors,
                tiles=[vars(t) for t in wide.tiles(counts)], shape=[len(counts), inputs[1].size(1), max(counts)])


@torch.inference_mode()
def run(tmp, *, second=False, probe=None, graph_factory=inference.RolloutGraphs):
    _, _, attempt = frontier.fork_panels.study(0)
    job = json.loads((attempt.parent/'jobs.json').read_bytes())['jobs'][0]
    files, _, archive = frontier.published_window.read(attempt, job)
    stem, size, failed = ('lane1/0037', 239452, frontier.SECOND_FAILED) if second else (
        'lane1/0030', frontier.SIZE, frontier.FAILED)
    expected = ('031fb8a99c37a89f4809ee20ef1d5face2b4aeaed7a7b1e6fb1ace8ea7405b74' if second else
                'a64b510283bb4305fca696ae0ffd88752481ccdc6b74608250ec7fb5a8517174')
    require(frontier.pin(files[stem+'.ready.json']) == expected, 'Wrong recovery marker')
    work = tmp/'width.json'
    work.write_bytes(files[stem+'.json'])
    spec = json.loads(work.read_bytes())
    traces = json.loads(files[stem+'.choices.json'])
    proof = json.loads(files[stem+'.audit.json'])['checked']
    cut = frontier.interrupted(traces, spec['parallel'], size, failed)
    require(len(traces) == spec['games'] == len(proof) == 432 and (second or cut['frames'] == 453),
            'Different shadow schedule')
    del files
    trial.pins()
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    raw, _ = trial.inputs(tmp)
    with torch.inference_mode(False):
        net, _ = trial.learner(raw)
    graphs = graph_factory(net.eval(), True, compact=True)
    runner = Forward(net, graphs, 432, optimized=True)
    simulator = native.Manual(work, trial.ACTOR, shadow=True)
    config = dict(version=2, seed=spec['seed'], parallel=spec['parallel'], maxSteps=native.POLICY_LIMIT)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]
    areas, record = [], None
    with simulator(None, config, jobs, None) as driver:
        while driver.remaining[0]:
            batch = driver.receive(0)['batch']
            if not batch:
                break
            counts = wide.counts_for(batch)
            if len(areas) < cut['frames']:
                # Advance actual seat memories using the accepted histories.
                # Synchronize before reusing the input staging buffer.
                runner.step(batch, bf16=True)
                torch.cuda.synchronize()
            elif len(areas) == cut['frames']:
                slots = [2*x['i']+int(x['side'] == 'runner') for x in batch]
                inputs, index = runner._pack(batch, slots)
                hidden = runner._history.index_select(0, index)
                record = (probe(graphs, (*inputs, hidden), counts) if probe else
                          compare(net, (*inputs, hidden), counts))
                record.update(choices=sum(counts), next_largest=sorted(counts)[-2],
                              widest=batch[counts.index(max(counts))]['i'])
            areas.append(len(counts)*max(counts))
            driver.send(0, [traces[x['i']][len(driver.trace[x['i']])] for x in batch])
    require(simulator.trace == traces and all(
        row['deal'] == i and row['digest'] == simulator.digests[i] for i, row in enumerate(proof)),
        'Changed seat observations or actions')
    require(record is not None and (second or len(areas) == 1536) and areas.index(max(areas)) == cut['frames'],
            'Changed peak frame')
    trial.pins()
    trial.emit(archive=archive, base=trial.PARENT, peak=record, frames=len(areas), largest=sorted(areas)[-2:],
               spill=sum(a > wide.LIMIT for a in areas))


if __name__ == '__main__':
    require(os.name == 'nt' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8'
            and torch.cuda.device_count() == 1 and '4090' in torch.cuda.get_device_name()
            and torch.cuda.is_bf16_supported() and torch.cuda.mem_get_info()[0] >= 14*2**30,
            'Use an available 4090 in the E1365 deterministic environment')
    with trial.device_lock(), TemporaryDirectory(dir=Path('.neural').absolute()) as tmp:
        require(sys.argv[1:] in ([], ['--second']), 'Expected only --second')
        run(Path(tmp), second=len(sys.argv) == 2)
