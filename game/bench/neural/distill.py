"""Adapt a full policy to compact manual play using only its own self-play.

Generate both projections at the same seat decision. Transfer soft policy
and value targets, with separate recurrent histories for each projection.
There are no human moves, scripted actions, search labels or hidden targets.
"""
import argparse
from itertools import groupby
from collections import defaultdict
from copy import deepcopy
import json
from pathlib import Path
import random
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from arena import play
from input_probe import paired_rows, parts
from model import CORP_PROFILE, HISTORY_PROFILE, LIVE_PROFILE, SUB_PROFILE, TEXT_PROFILE, PROFILE, batch_rows, load, save, schema
from native import schedules
from native_audit import POLICY_LIMIT, audit_games
from panel import digest
from timing import assignments, summary, timing_probe
from train import reference_hash
from workers import WorkerPool


def check_pairs(history):
    side = history[0][0][4]
    for a, b in history:
        if (side != a[4] or side != b[4] or a[1] != b[1] or
                not np.array_equal(parts(a)[2][:, 1], parts(b)[2][:, 1])):
            raise ValueError('Incompatible seats or menus')
        for row in (a, b):
            if row[2] != -1 or row[3] or (row[-int(row[0]):] != -1).any():
                raise ValueError('Unexpected action, outcome or hidden label')


@torch.no_grad()
def targets(teacher, pairs, size=96, forced_passes=False):
    """One contiguous seat history, including all single-action decisions."""
    check_pairs(pairs)
    history = torch.zeros(1, teacher.width)
    result = []
    for start in range(0, len(pairs), size):
        rich, small = zip(*pairs[start:start+size])
        logits, value, _, history = teacher(*batch_rows(rich, teacher.device, teacher.spec), hidden=history)
        if forced_passes:
            # Kind 12 is Continue. A sole other response can update memory,
            # and a menu with a pass and any alternative is always voluntary.
            keep = [i for i, row in enumerate(small) if row[1] != 1 or parts(row)[2][0, 1] != 12]
            if not keep:
                continue
            small = tuple(small[i] for i in keep)
            logits, value = logits[keep, :max(int(r[1]) for r in small)], value[keep]
        result.append((small, logits, value))
    return result


def divergences(logits, ref, temperature):
    legal = ref.isfinite()
    if not torch.equal(legal, logits.isfinite()) or not legal.any(dim=1).all():
        raise ValueError('Unaligned logits')
    t = (ref / temperature).log_softmax(1)
    s = (logits / temperature).log_softmax(1)
    kl = (t.exp() * (t - s).masked_fill(~legal, 0.)).sum(1)
    return kl, legal.sum(1) > 1


def epoch(net, data, optimizer=None):
    net.train(optimizer is not None)
    totals = defaultdict(lambda: np.zeros(5))
    with torch.set_grad_enabled(optimizer is not None):
        for history in data:
            hidden = torch.zeros(1, net.width)
            for rows, ref, value in history:
                logits, pred, _, hidden = net(*batch_rows(rows, net.device, net.spec), hidden=hidden)
                hidden = hidden.detach()
                kl, voluntary = divergences(logits, ref, .6)
                err = (pred - value).square()
                side = ('corp', 'runner')[int(rows[0][4])]
                changes = (logits.argmax(1) != ref.argmax(1)) & voluntary
                totals[side] += [float(kl.detach().sum()), float(changes.sum()), float(voluntary.sum()),
                                 float(err.detach().sum()), len(rows)]
                if optimizer is not None:
                    # Fit the untempered policy. Forced rows still carry memory
                    # and value, but provide no action-selection signal.
                    fit, _ = divergences(logits, ref, 1.)
                    loss = fit.sum() / voluntary.sum().clamp_min(1) + .5 * err.mean()
                    optimizer.zero_grad(set_to_none=True)
                    loss.backward()
                    torch.nn.utils.clip_grad_norm_(net.parameters(), 1., error_if_nonfinite=True)
                    optimizer.step()
    return {s: dict(decisions=int(n), kl=round(k/max(n, 1), 6), changed=round(c/max(n, 1), 6),
                    value_mse=round(v/m, 6)) for s, (k,c,n,v,m) in totals.items()}


def compact_student(teacher, forced_passes, live_ice=False, subroutines=False, captions=False, run_history=False, corp_text=False):
    """Transfer a full policy only. Native replay requires the exact input and history profile."""
    if teacher.config.get('relation_attention'):
        raise ValueError('Relation attention requires the full v2 observation profile')
    if teacher.spec['version'] != 2 or 'profile' in teacher.spec or teacher.config.get('route_features'):
        raise ValueError('Compact transfer requires a full v2 policy without a route head')
    base = (CORP_PROFILE if corp_text else HISTORY_PROFILE if run_history else TEXT_PROFILE if captions else SUB_PROFILE if subroutines
            else LIVE_PROFILE if live_ice else PROFILE)
    profile = base + ('-pass' if forced_passes else '')
    student = deepcopy(teacher).requires_grad_(True)
    student.spec['profile'] = profile
    return student


def panel(net, args, filename):
    jobs = assignments(args.deals)
    config = dict(seed=args.prefix, pool='starter', parallel=96, maxSteps=6000, runtime=args.runtime,
                  workers=2, binary=True, headless=True, manual=True, selective=False,
                  temperature=.6, timingProbe=timing_probe(True, args.forced_passes, getattr(args, 'live_ice', False),
                                                          getattr(args, 'subroutines', False),
                                                          getattr(args, 'captions', False),
                                                          getattr(args, 'run_history', False),
                                                          getattr(args, 'corp_text', False)))
    with WorkerPool() as pool:
        results, _ = play(config, jobs, {'net': net.eval()}, sample=True, pool=pool)
    path = args.output / (filename + '.json')
    path.write_text(json.dumps(results), encoding='utf8')
    return results


def _check_copy(path, parent, source, profile):
    # profile_trial.transfer carries only the raw policy and the new schema.
    # Compare raw storage before load_state_dict can silently cast a tensor.
    copy = torch.load(path, map_location='cpu', weights_only=True)
    metadata = dict(teacher_free=parent['metadata']['teacher_free'],
                    transfer_from=source, profile=profile)
    if (set(copy) != {'schema', 'metadata', 'step', 'catalog_hash', 'config', 'model'}
            or parent['config'].get('route_features') or parent['config'].get('relation_attention')
            or copy['metadata'] != metadata
            or copy['metadata']['teacher_free'] is not metadata['teacher_free']
            or copy['schema'] != dict(parent['schema'], profile=profile)
            or any(copy[k] != parent[k] for k in ('step', 'catalog_hash', 'config'))):
        raise ValueError('Not an initial evaluation copy of this full checkpoint')
    weights = copy['model']
    if (weights.keys() != parent['model'].keys()
            or any(v.dtype != weights[k].dtype or not torch.equal(v, weights[k])
                   for k, v in parent['model'].items())):
        raise ValueError('Changed policy weights in the compact copy')


def _check_rollout(folder, n, scratch, runtime):
    """Require the final accepted transcripts, never a provisional or retry subset."""
    audit = json.loads((folder / '0000.audit.json').read_bytes())
    choices = json.loads((folder / '0000.choices.json').read_bytes())
    rows = audit['checked']
    if (audit['streamed'] is not True or not isinstance(rows, list) or len(rows) != n
            or not isinstance(choices, list) or len(choices) != n):
        raise ValueError('Missing complete initial audit')
    for key in ('replayed', 'disputed'):
        ids = audit[key]
        if (not isinstance(ids, list) or any(type(i) is not int or not 0 <= i < n for i in ids)
                or len(set(ids)) != len(ids)):
            raise ValueError('Invalid recovery IDs')
    if not set(audit['disputed']) <= set(audit['replayed']):
        raise ValueError('Unrepaired disputes')
    results = []
    for i, (row, seq) in enumerate(zip(rows, choices, strict=True)):
        if (not isinstance(row, dict) or set(row) != {'deal', 'winner', 'steps', 'passes', 'digest'}
                or type(row['deal']) is not int or row['deal'] != i or row['winner'] not in ('corp', 'runner')
                or type(row['steps']) is not int or type(row['passes']) is not int
                or not 0 <= row['passes'] < row['steps'] <= POLICY_LIMIT
                or not isinstance(seq, list) or len(seq) != row['steps'] - row['passes']
                or any(type(a) is not int or a < 0 for a in seq)):
            raise ValueError(f'Invalid initial audit for deal {i}')
        results.append(dict(i=i, winner=row['winner'], steps=row['steps'], forced_passes=row['passes']))

    # An audit proves a legal terminal game, not who played it. Bind it to
    # the lane's original pre-update log as well as its initialization.
    log = [json.loads(line) for line in folder.with_suffix('.log').read_bytes().splitlines()]
    update = next((r for r in log if 'iteration' in r), {})
    report = next((r for r in log if 'verified' in r), {})
    passes = sum(r['passes'] for r in rows)
    if (update.get('iteration') != 0 or update.get('teacher_free') is not scratch
            or update.get('games') != n or update.get('forced_passes') != passes
            or update.get('corp_wins') != sum(r['winner'] == 'corp' for r in rows)
            or report.get('verified') != n
            or any(report.get(k) != audit[k] for k in ('streamed', 'replayed', 'disputed',
                                                       'native_s', 'audit_s', 'recovery_s'))):
        raise ValueError('Initial audit does not match the lane log')
    # Recompute every digest and terminal result with the original projection,
    # even when the student consumes only a prefix or uses a newer profile.
    verified = audit_games(folder / '0000.json', runtime, 2, results, choices, [r['digest'] for r in rows])
    if verified != rows:
        raise ValueError('Different initial replay evidence')
    return dict(games=n, steps=sum(r['steps'] for r in rows), passes=passes)


def _audited_initial(args, trace, parent, lane, source, inputs):
    folder = args.trace
    plan = json.loads((folder.parent / 'experiment.json').read_bytes())
    trial = plan['arguments']
    full_games = parent['metadata'].get('games')
    profile = {'v5-pass': TEXT_PROFILE, 'v6-pass': HISTORY_PROFILE, 'v7-pass': CORP_PROFILE}.get(plan['arm'])
    if (not profile or type(full_games) is not int or full_games <= 0
            or folder.name != lane or folder.resolve() != (Path(trial['directory']) / lane).resolve()
            or Path(trace['output']).resolve() != folder.resolve()
            or Path(trial[lane]).resolve() != args.checkpoint.resolve() or plan['frozen'][lane] != source
            or Path(trace['checkpoint']).resolve() != (folder.parent / f'{lane}.pt').resolve()
            or trace['checkpoint_sha256'] != inputs[f'../{lane}.pt']
            or Path(trace['workload']).resolve() != (folder.parent / 'workload.json').resolve()
            or trace['workload_sha256'] != inputs['../workload.json'] or plan['workload'] != inputs['../workload.json']):
        raise ValueError('Wrong lane, full policy, compact checkpoint or workload')
    # Only the original native.py net-vs-net driver. Unknown flags could
    # introduce another pilot, a resumed policy, or nonstandard sampling.
    allowed = set('''workload output exe runtime reference audit_workers stream_audit repair_mismatches
        pump_gae live_ice subroutines captions run_history corp_text forced_passes checkpoint transfer
        seed iterations parallel epochs device cuda_graphs compact_graphs packed_rollout defer_hashes bf16 batch length width depth
        lr resident pack_readout entropy kl_penalty profile bucket belief_mode checkpoint_sha256 workload_sha256'''.split())
    history, corp_text = profile != TEXT_PROFILE, profile == CORP_PROFILE
    if (set(trace) - allowed or trace['transfer'] is not False or trace['reference'] is not False
            or type(trial.get('defer_hashes', False)) is not bool
            or trace.get('defer_hashes', False) is not trial.get('defer_hashes', False)
            or trial.get('defer_hashes') and not trial.get('packed_rollout')
            or type(trial.get('packed_rollout', False)) is not bool
            or trace.get('packed_rollout', False) is not trial.get('packed_rollout', False)
            or trial.get('validate', False) is not False or trial.get('corp_text', False) is not corp_text
            or (trial.get('run_history', False) or corp_text) is not history
            or trace['stream_audit'] is not True or trace['repair_mismatches'] is not True
            or trace['audit_workers'] != trial['workers'] or trial['workers'] < 1
            or trace['iterations'] != trial['iterations'] or trace['parallel'] != trial['slots']
            or trace['profile'] != profile + '-pass' or trace['forced_passes'] is not True
            or trace['captions'] is not True or trace.get('corp_text', False) is not corp_text
            or trace.get('run_history', False) is not (history and not corp_text)):
        raise ValueError('Expected an audited native_trial self-play configuration')
    _check_copy(folder.parent / f'{lane}.pt', parent, source, trace['profile'])
    workload = json.loads((folder.parent / 'workload.json').read_bytes())
    if 'rounds' not in workload:
        raise ValueError('Expected a native_trial registration schedule')
    first = schedules(workload, trace['iterations'], trace['parallel'])[0]
    expected = dict(first, forced_passes=True, live_ice=True, subroutines=True,
                    captions=True, mode='policy', warmup=0)
    if history:
        expected['run_history'] = True
    if corp_text:
        expected['corp_text'] = True
    if (first['seed'] != trial['seed'] + '/0/0' or not 0 < args.games <= first['games']
            or json.loads((folder / '0000.json').read_bytes()) != expected):
        raise ValueError('Expected exactly the first scheduled self-play round')
    report = _check_rollout(folder, first['games'], lane == 'scratch', args.runtime)
    return dict(parent_games=full_games, source_profile=trace['profile'], **report)


def _unchanged(args, meta):
    if 'simulator' in meta and meta['simulator'] != reference_hash():
        raise ValueError('Self-distillation simulator changed')
    if 'audited_initial' in meta and (
            digest(args.checkpoint) != meta['source']
            or any(digest(args.trace / name) != sha for name, sha in meta['inputs'].items())):
        raise ValueError('Self-distillation inputs changed')


def admit(args):
    """Return only the original full teacher after checking the trace's recorded provenance."""
    audited = getattr(args, 'audited_initial', False)
    names = ['0000.json', '0000.choices.json', 'args.json']
    if audited:
        if args.trace.name not in ('scratch', 'imitation'):
            raise ValueError('Expected the original native_trial lane directory')
        names.extend(['0000.audit.json', '../experiment.json', '../workload.json',
                      f'../{args.trace.name}.pt', f'../{args.trace.name}.log'])
    inputs = {name: digest(args.trace / name) for name in names}
    trace = json.loads((args.trace / 'args.json').read_bytes())
    source = digest(args.checkpoint)
    if not audited and (trace['transfer'] is not True or Path(trace['checkpoint']).resolve() != args.checkpoint.resolve()
                        or trace.get('checkpoint_sha256') != source):
        raise ValueError('Use initial self-play of this same full policy')
    teacher, ck = load(args.checkpoint, schema(2, args.runtime), 'cpu')
    teacher.eval().requires_grad_(False)
    ancestry = ck['metadata'].get('teacher_free')
    if type(ancestry) is not bool:
        raise ValueError('Unknown policy ancestry')
    lane = 'scratch' if ancestry else 'imitation'
    meta = dict(teacher_free=ancestry, lane=lane, source=source, inputs=inputs)
    if audited:
        meta['audited_initial'] = _audited_initial(args, trace, ck, lane, source, inputs)
        _unchanged(args, meta)
    return teacher, meta


def validation_deals(games, count, spread):
    """Hold both seats out together, optionally sampling across the registration schedule."""
    if not 0 < count < games:
        raise ValueError('Expected separate fit and validation games')
    if not spread:
        return list(range(games - count, games))
    rng = random.Random(17)
    return [rng.randrange(i * games // count, (i+1) * games // count) for i in range(count)]


def examples(args, teacher, holdout):
    train, valid = [], []
    batches = groupby(paired_rows(args), key=lambda item: item[0][0])
    for i, (deal, seq) in zip(range(args.games), batches, strict=True):
        if deal != i:
            raise ValueError('Expected ordered contiguous deal histories')
        seats = [[], []]
        for (_, side), full, small in seq:
            # The paired frame shares storage. Release the full input after this deal.
            seats[side].append((full, small.copy()))
        group = valid if i in holdout else train
        for history in seats:
            if not history:
                raise ValueError('Missing seat history')
            group.append(targets(teacher, history, forced_passes=args.forced_passes))
    return train, valid


def run(args):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(17)
    rng = random.Random(17)
    args.output.mkdir(parents=True, exist_ok=False)
    teacher, meta = admit(args)
    lane = meta['lane']
    student = compact_student(teacher, args.forced_passes, getattr(args, 'live_ice', False),
                              getattr(args, 'subroutines', False), getattr(args, 'captions', False),
                              getattr(args, 'run_history', False), getattr(args, 'corp_text', False))
    opt = torch.optim.AdamW(student.parameters(), lr=args.lr, weight_decay=0.)
    holdout = validation_deals(args.games, args.validation, args.spread_validation)
    meta.update(validation_deals=holdout, simulator=reference_hash(), profile=student.spec['profile'], torch=str(torch.__version__),
                arguments=json.loads(json.dumps(vars(args), default=str)))
    (args.output / 'study.json').write_text(json.dumps(meta), encoding='utf8')
    start = perf_counter()
    train, valid = examples(args, teacher, set(holdout))
    _unchanged(args, meta)
    print(json.dumps(dict(lane=lane, epoch=0, validation=epoch(student, valid), seconds=perf_counter()-start)))
    for step in range(1, args.epochs+1):
        rng.shuffle(train)
        rows = epoch(student, train, opt)
        print(json.dumps(dict(lane=lane, epoch=step, train=rows, validation=epoch(student, valid),
                              seconds=perf_counter()-start)))
    guard = (lambda _: _unchanged(args, meta)) if 'audited_initial' in meta else None
    save(args.output / 'student.pt', student, opt, args.epochs, before_publish=guard, **meta)
    if args.deals:
        for net, title in ((teacher, 'transferred'), (student, 'distilled')):
            results = panel(net, args, title)
            if net is teacher:
                reference = results
            print(json.dumps(dict(lane=lane, model=title, seconds=perf_counter()-start,
                                  **summary(assignments(args.deals), results, reference))))
        _unchanged(args, meta)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('trace', type=Path)
    p.add_argument('output', type=Path)
    p.add_argument('--checkpoint', type=Path, required=True)
    p.add_argument('--games', type=int, default=64)
    p.add_argument('--validation', type=int, default=16)
    p.add_argument('--spread-validation', action='store_true',
                   help='Hold out one deal per consecutive block across the schedule')
    p.add_argument('--epochs', type=int, default=2)
    p.add_argument('--lr', type=float, default=3e-5)
    p.add_argument('--deals', type=int, default=32)
    p.add_argument('--prefix', default='timing-a')
    p.add_argument('--runtime', default='node')
    p.add_argument('--audited-initial', action='store_true', default=argparse.SUPPRESS,
                   help='Recheck the first complete native_trial rollout of the same full policy')
    p.add_argument('--forced-passes', action='store_true', help='Bypass sole Continue only for the compact model')
    p.add_argument('--corp-text', action='store_true', default=argparse.SUPPRESS, help='Use compact 7 with extra Corp captions')
    p.add_argument('--run-history', action='store_true', default=argparse.SUPPRESS,
                   help='Distill both seats to compact v6, with optional --forced-passes')
    p.add_argument('--captions', action='store_true', default=argparse.SUPPRESS,
                   help='Distill both seats to compact v5, with optional --forced-passes')
    p.add_argument('--subroutines', action='store_true', default=argparse.SUPPRESS,
                   help='Distill both seats to compact v4, with optional --forced-passes')
    p.add_argument('--live-ice', action='store_true', default=argparse.SUPPRESS,
                   help='Distill both seats to compact v3, with optional --forced-passes')
    args = p.parse_args()
    if not 0 < args.validation < args.games or args.epochs < 1 or args.lr <= 0:
        p.error('Expected separate fit and validation games, positive epochs and learning rate')
    if args.deals:
        assignments(args.deals)
    run(args)
