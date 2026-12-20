"""E782. Measure an exact one-update refresh over two accepted E769r tapes.

Run in E733's environment on the local GPU. A timing study only. Score
recorded actions under the subsequent weights, which have fit these deals.
Do not infer behavior shift, credit quality or strength from this replay.
"""
from hashlib import sha256
import json
from pathlib import Path
from statistics import fmean
import sys
from time import perf_counter

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import frame_scatter as frames
import tail_pairs as tapes
from dual_report import require


def record(output, answers, logits, values, hidden):
    # Same unpadded menu width as sequential dispatch. Record the pre-action
    # histories required at PPO segment starts, including singleton prompts.
    output[:, :1].copy_(logits.float().log_softmax(-1).gather(1, answers))
    output[:, 1].copy_(values)
    output[:, 2:].copy_(hidden)


def reference(actor, batches, answers, cache=None):
    """Use ordinary blocking frame dispatch, which may reuse the host buffer."""
    rows = []
    at = 0
    for batch in batches:
        logits, values, hidden, _ = actor.step(batch, bf16=True)
        n, b, a = actor.shape
        require(n == len(batch) and actor.ordered and logits.shape == (n, a), 'Uncaptured frame')
        scores = logits.float().log_softmax(-1)
        full = torch.cat((scores, values[:, None], hidden), 1).cpu()
        selected = full[:, :a].gather(1, answers[at:at+n])
        rows.append(torch.cat((selected, full[:, a:]), 1))
        if cache is not None:
            key = frames.bucket(n, b, a, compact=True)
            size = n*(4+48+32*b+36*a)
            raw = actor._host[:size]
            require(raw[1:4].tolist() == [n, b, a], 'Missing packed header')
            cache.append((actor.tails[key], at, n, a, torch.empty_like(raw, pin_memory=True).copy_(raw)))
        at += n
    require(at == len(answers) and actor.stats['ordinary'] == 0, 'Incomplete reference')
    return torch.cat(rows)


def refresh(actor, cache, answers, output):
    """Replay without reading intermediate states or choosing new moves."""
    for entry, at, n, a, packet in cache:
        entry.layout.packet[:len(packet)].copy_(packet, non_blocking=True)
        logits, values, hidden = entry.launch(actor, n, a)
        record(output[at:at+n], answers[at:at+n], logits, values, hidden)
    torch.cuda.synchronize()
    return output


def trial(arm, update=21):
    batches = tapes.extract(arm, update)
    _, weights, _, _ = tapes.inputs(arm, update+1)
    spec = torch.load(weights, map_location='cpu', weights_only=True)['schema']
    net, state = frames.speed.load(weights, spec, 'cuda')
    net.eval()
    require(spec['profile'] == 'manual-compact-9-pass' and state['metadata']['teacher_free'] is True
            and net.width == 192 and net.relation is None, 'Wrong refresh model')
    answers = torch.tensor([r['move'] for b in batches for r in b], dtype=torch.long)[:, None]
    actor = frames.ScatterActor(net, 432, 384)
    host = []
    expected = reference(actor, batches, answers, host)
    final = actor._history.clone()
    require(torch.isfinite(expected).all() and expected.shape == (len(answers), 194)
            and all(p.is_pinned() for *_, p in host), 'Invalid refresh inputs')
    device = [(entry, at, n, a, p.cuda()) for entry, at, n, a, p in host]
    selected = answers.cuda()
    output = torch.empty_like(expected, device='cuda')
    trials = []
    for i in range(3):
        order = ('blocking', 'pinned', 'resident')
        for mode in (order if (i % 2 == 0) == (arm == 'a') else reversed(order)):
            actor._history.zero_()
            output.fill_(float('nan'))
            torch.cuda.synchronize()
            start = perf_counter()
            if mode == 'blocking':
                actual = reference(actor, batches, answers)
            else:
                actual = refresh(actor, host if mode == 'pinned' else device, selected, output)
            elapsed = perf_counter()-start
            require(torch.equal(actor._history, final) and torch.equal(actual.cpu(), expected),
                    'Changed recurrent state, value or log probability')
            trials.append(dict(mode=mode, rep=i, seconds=elapsed))
    return dict(arm=arm, update=update, games=432, rows=len(answers), calls=len(batches),
                digest=sha256(expected.numpy().tobytes()+final.cpu().numpy().tobytes()).hexdigest(),
                packet_bytes=sum(p.nbytes for *_, p in host), output_bytes=output.nbytes, trials=trials,
                warm={m: fmean(r['seconds'] for r in trials if r['rep'] and r['mode'] == m) for m in order})


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    with frames.device_lock(), frames.ordered():
        for arm in 'ab':
            with torch.inference_mode(), frames.speed.prefill(None):
                print(json.dumps(trial(arm), allow_nan=False), flush=True)
            torch.cuda.empty_cache()
