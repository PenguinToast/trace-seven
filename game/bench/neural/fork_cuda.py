"""E1362. Disposable full-update check for paired two-round Runner targets.

From operator game/, run fork_cuda.py under the local CUDA setup with pinned
Bun. Use only Ascent's authenticated A0 training batch. Temporary weights are
read back and removed on exit. There is no continuation or evaluation path.
"""
from hashlib import sha256
from io import BytesIO
import gc
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from types import SimpleNamespace
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
import arena
import ascent_results as course
from checkpoint_window import require
import encoder_graph
import encoder_live
import fork_arena
import fork_batch
import fork_grouped
import fork_update
import fork_wire
import inference
import learning
import list_gradient
import model
import native
import native_audit
import native_resume
import native_schedule
from ppo_bench import state_digest
from span_window import _bind
import stratified_fork as source
import stream_epoch
import streaming_resident


GAMES, SEED, ADAM = 432, 1847, 1_102_564
PARENT = '5ad54e8d0ade79ee0ffd532ff5140bacdc3c18b88c151031ca66c5496223ba25'
WORK = 'fac8e9cb2f0ef359e5092469547e3849bb2ffb4e5ebad801d91bc4b8874019ae'
FORK = Path(__file__).resolve().parent.parent/'rust/target/fork-e1341/release/trace7-sim.exe'
FORK_SHA = '9465b621b9def0f578bbcb082ec382c9e1f0da31c87041f4f694017fd8ba695c'
ACTOR = source.base.source.EXE
CFG = SimpleNamespace(length=16, batch=1024, bucket=True, queued_ppo=True, audit_workers=3,
                      profile=True, bf16=True, entropy=.003, kl_penalty=.2, mechanics_weight=.2,
                      belief_mode='none', epochs=2, resident=True, reference=False, pump_gae=False,
                      catalogue_padding=True, action_attention_lr=None, pack_readout=False,
                      lr=3e-6, ppo_no_prefill=True)


def emit(**row):
    print(json.dumps(row, allow_nan=False), flush=True)


def clock():
    torch.cuda.synchronize()
    return perf_counter()


def pins():
    require(source.base.pin(ACTOR) == source.base.source.ACTOR and source.base.pin(FORK) == FORK_SHA
            and source.base.pin(streaming_resident.LIBRARY) == stream_epoch.LIBRARIES['cpu'],
            'Changed Windows simulator or streaming library')


def inputs(folder):
    attempt = source.course.ATTEMPT.absolute()
    require(source.base.pin(attempt/'selection.json') == source.course.SELECTION
            and course.protocol().launch == source.course.LAUNCH, 'Changed Ascent assignment')
    data, jobs, _ = _bind(list_gradient.sources, cache=course)(attempt, count=GAMES, slots=(0,))
    (job, lane, _, _, work, _, _), = jobs
    raw = _bind(list_gradient.parents, cache=course)(data)[job, lane]
    spec = json.loads(work)
    require((job, lane) == ('ascent-a', 'lane0') and course.plan.SEEDS[job][0] == SEED
            and data.parents[job][lane]['adam_steps'] == ADAM and data.pin == source.course.PARENTS
            and sha256(work).hexdigest() == WORK and sha256(raw).hexdigest() == PARENT
            and spec['games'] == len(spec['pairs']) == GAMES and spec['parallel'] == 384,
            'Unexpected Ascent training set')
    path = folder/'ordinary.json'
    path.write_bytes(work)
    return raw, path


def learner(raw):
    schema = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)['schema']
    net, state = model.load(BytesIO(raw), schema, torch.device('cuda'))
    params = dict(net.named_parameters())
    require(state['metadata']['teacher_free'] is True and state['step'] == 480
            and [k for k in state['model'] if k in params] == list(params)
            and all(s['step'].item() == ADAM for s in state['optimizer']['state'].values()),
            'Unexpected optimizer or ancestry')
    encoder_live.check(CFG, net, True)
    opt = native.native_optimizer(net, CFG.lr)
    native_resume._optimizer(state, net, opt, [list(params)], True)
    return net, opt


def collect(work, net, graphs, recorder):
    """Keep retired and disputed deals together through a single strict TS retry."""
    spec = json.loads(work.read_bytes())
    settings = dict(runtime='bun', seed=spec['seed'], parallel=spec['parallel'], bf16=True,
                    profile=True, maxSteps=native.POLICY_LIMIT)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(GAMES)]

    def play(sim, ids):
        return arena.play(dict(settings, parallel=sim.spec['parallel']), [jobs[i] for i in ids],
                          {'net': net}, True, record=True, simulator=sim, packed_rollout=True,
                          graphs={'net': graphs}, sample_observer=recorder)

    torch.manual_seed(SEED)
    before = clock()
    with native_audit.StreamAudit(work, 'bun', CFG.audit_workers, report_mismatch=True) as audit:
        sim = native.Manual(work, ACTOR, shadow=True, audit=audit, defer_hashes=True)
        ends, tapes = play(sim, range(GAMES))
        retired = [i for i, end in enumerate(ends) if end['winner'] is None]
        checked = dict(disputed=[], replayed=[])
        rolled = clock()

        def repair(disputed):
            nonlocal tapes
            ids = sorted([*retired, *disputed])
            kept = native_audit.retire_disputes(ends, tapes, disputed)
            retry = work.with_suffix('.retry.json')
            retry.write_text(json.dumps(dict(spec, games=len(ids), parallel=min(len(ids), spec['parallel']),
                                             pairs=[spec['pairs'][i] for i in ids], ordinals=ids)))
            replacement = native.Manual(retry, None, reference=True, retry=ids, defer_hashes=True)
            result, fresh = play(replacement, ids)
            tapes = native_audit.replace_games(ends, kept, sim, result, fresh, replacement)
            checked.update(disputed=sorted(disputed), replayed=ids)

        checked['checked'] = audit.finish(ends, sim.trace, sim.digests, repair=repair, retired=retired)
    verified = clock()
    require(len(checked['checked']) == GAMES and source.base.pin(work) == WORK, 'Unverified batch')
    seqs, _, rows, behavior, decisions, _ = native._prepare_credit(ends, tapes, GAMES, False, None)
    credited = clock()
    live = recorder.verified(sim, ends, checked) if recorder else None
    done = clock()
    proof = dict(inputs=rows.hexdigest(), behavior=behavior.hexdigest(), decisions=decisions,
                 tape=sha256(json.dumps(checked, sort_keys=True).encode()).hexdigest(),
                 observations=sum(map(len, sim.trace)), repairs=checked['replayed'])
    emit(observed=bool(recorder), proof=proof, actor_s=rolled-before, verification_wait_s=verified-rolled,
         credit_s=credited-verified, history_s=done-credited, total_s=done-before, graphs=len(graphs.entries),
         replays=graphs.replays, fallback=graphs.fallback)
    return proof, seqs, live


def alternatives(work, net, graphs, live, sequences):
    times = []
    check = fork_wire.referee

    def timed(*args, **kwargs):
        start = perf_counter()
        check(*args, **kwargs)
        times.append(perf_counter()-start)

    start = clock()
    with patch.object(fork_wire, 'referee', timed):
        values, cuts, extra = fork_batch.supplement(net.eval(), FORK, work, live, bf16=True, graphs=graphs)
    selected = fork_arena.align(live, sequences, values)
    end = clock()
    require(len(cuts) == len(selected) > 0 and len(times) == 1, 'Incomplete alternate batch')
    emit(branches=len(selected), forecasts=sum(c['end'] == 'bootstrap' for c in cuts), extra=extra,
         referee_s=times[0], total_s=end-start, graphs=len(graphs.entries), replays=graphs.replays,
         receipts=sha256(json.dumps(cuts, sort_keys=True).encode()).hexdigest())
    return selected


@torch.no_grad()
def probe(net, selected):
    """Compare changes to the log odds of the two openings at fixed incoming memories."""
    rows = [s.rows[k] for s, k, _, _ in selected]
    hidden = torch.from_numpy(np.stack([s.behavior[k][2] for s, k, _, _ in selected])).to(net.device)
    logits = net.eval()(*model.batch_rows(rows, net.device, net.spec), hidden=hidden)[0].cpu()
    return torch.tensor([r[p.live]-r[p.extra] for r, (_, _, p, _) in zip(logits, selected, strict=True)])


def vector(net):
    return torch.nn.utils.parameters_to_vector(net.parameters()).detach().cpu().double()


def train(folder, raw, seqs, selected, proof, mode, *, single_only=False):
    net, opt = learner(raw)
    initial = state_digest(net, opt)
    before = vector(net)
    prior = probe(net, selected)
    torch.manual_seed(SEED)
    rng = np.random.default_rng(SEED)
    torch.cuda.reset_peak_memory_stats()
    start = clock()
    layout = streaming_resident.stage(seqs, net.spec, net.device)
    plan = encoder_graph.Plan(layout, CFG, capture=True)
    ready = clock()
    data = fork_update.stage(seqs, [] if mode in ('empty', 'ordinary') else selected, net.device,
                             single_only=single_only)
    staged = clock()
    passes, times, orders = [], [], []
    update = plan.update
    index = layout.cache.index
    seen = []

    def track(net, opt, blocks, *args, **kwargs):
        seen.extend(index[id(s), k] for s, k in blocks)
        return update(net, opt, blocks, *args, **kwargs)

    plan.update = track
    net.configure_indexing('padding')
    try:
        with fork_grouped.objective(data, 'paired' if mode == 'empty' else mode):
            for _ in range(2):
                seen.clear()
                begin = clock()
                with native_schedule.epoch_scope(opt, **native_schedule.settings(CFG, 0)):
                    metrics = learning.epoch(net, opt, seqs, CFG, rng, rl=True, resident=layout.cache, encoder=plan)
                native.check_queued_state(net, opt)
                times.append(clock()-begin)
                require(sorted(seen) == list(range(len(index))), 'Missing or duplicated block')
                orders.append(sha256(np.asarray(seen, '<i4')).hexdigest())
                passes.append(metrics)
    finally:
        net.configure_indexing('dense')
    stats = encoder_live.finish(plan, opt, proof['observations'], proof['decisions'], passes)
    require(stats['captures'] > 0 and stats['eligible'] > stats['captures'] and orders[0] != orders[1],
            'Expected graph reuse and distinct permutations')
    path = folder/(mode+'.pt')
    saving = clock()
    model.save(path, net, opt, 2, teacher_free=True, games=GAMES, source=PARENT, diagnostic=mode)
    end = clock()
    digest = state_digest(net, opt)
    restored, state = model.load(path, net.spec, torch.device('cpu'))
    require(state['metadata']['diagnostic'] == mode and state['metadata']['source'] == PARENT
            and torch.equal(vector(restored), vector(net))
            and state_digest(restored, SimpleNamespace(state_dict=lambda: state['optimizer'])) == digest
            and {s['step'].item() for s in state['optimizer']['state'].values()} ==
                {ADAM+sum(p['batches'] for p in passes)}, 'Changed saved state or optimizer step')
    emit(mode=mode, initial=initial, orders=orders, digest=digest, stage_s=ready-start,
         targets_s=staged-ready, ppo_s=times, save_s=end-saving, peak_mib=torch.cuda.max_memory_allocated()//2**20,
         kl=[p['behavior_kl'] for p in passes], batches=[p['batches'] for p in passes], graph=stats)
    del plan.update
    return dict(start=initial, order=orders, digest=digest, step=vector(net)-before,
                odds=(probe(net, selected)-prior).double(), passes=passes)


def compare(records):
    base = records['ordinary']
    require(all((r['start'], r['order']) == (base['start'], base['order']) for r in records.values())
            and len({r['digest'] for r in records.values()}) == 3
            and records['empty']['digest'] == base['digest'] and records['empty']['passes'] == base['passes'],
            'Unmatched initial states, empty control or learning schedule')
    for left, right in (('single', 'ordinary'), ('paired', 'single'), ('paired', 'ordinary')):
        a, b = records[left], records[right]
        delta = a['step']-b['step']
        shift = a['odds']-b['odds']
        emit(left=left, right=right, relative_step=float(delta.norm()/base['step'].norm()),
             cosine=float(torch.cosine_similarity(a['step'], b['step'], dim=0)),
             rms_log_odds=float(shift.square().mean().sqrt()),
             relative_odds=float(shift.norm()/base['odds'].norm()))


def run(folder):
    pins()
    raw, work = inputs(folder)
    require(torch.cuda.device_count() == 1 and '4090' in torch.cuda.get_device_name(0)
            and torch.cuda.is_bf16_supported() and torch.cuda.mem_get_info()[0] >= 14*2**30,
            'Expected an available local 4090')
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    net, _ = learner(raw)
    net.eval()
    graphs = inference.RolloutGraphs(net, True, compact=True)
    emit(device=torch.cuda.get_device_name(0), torch=str(torch.__version__), parent=PARENT, work=WORK)
    proof = collect(work, net, graphs, None)[0]
    gc.collect()
    recorder = fork_arena.Recorder(GAMES, 'ascent-a/lane0', 0)
    observed, seqs, live = collect(work, net, graphs, recorder)
    require(proof == observed, 'Observer affected self-play or credit')
    selected = alternatives(work, net, graphs, live, seqs)
    emit(peak_options=max(recorder.history.options), retained_options=sum(recorder.history.options))
    del graphs, recorder, net, live
    results = {}
    for mode in ('ordinary', 'single', 'paired', 'empty'):
        gc.collect()
        torch.cuda.empty_cache()
        results[mode] = train(folder, raw, seqs, selected, proof, mode)
    pins()
    compare(results)


if __name__ == '__main__':
    require(os.name == 'nt' and os.environ.get('CUBLAS_WORKSPACE_CONFIG') == ':4096:8',
            'Use the deterministic Windows CUDA environment')
    with device_lock(), TemporaryDirectory(dir=Path('.neural').absolute()) as temp:
        run(Path(temp))
