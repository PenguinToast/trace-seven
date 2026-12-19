"""Offline checks of an E391 rotation log, independent of the trainer.

The caller verifies the original input, same-arm checkpoint chain, repair
artifacts and audit files. A log binds their identifiers and counts but
cannot reconstruct the private actor probabilities or gradients.
"""
from hashlib import sha256
import json
from math import fsum, isclose, isfinite
import re


def _require(condition, message):
    if not condition:
        raise ValueError('Lagged rotation: ' + message)


def _keys(row, fields):
    _require(type(row) is dict and row.keys() == set(fields.split()), 'expected ' + fields)


def _count(n, minimum=0):
    return type(n) is int and n >= minimum


def _number(n):
    return type(n) in (int, float) and isfinite(n)


def _digest(s):
    return type(s) is str and re.fullmatch('[0-9a-f]{64}', s)


def _roles(seed, index, games):
    # Recreate the public assignment independently of lagged_credit.rotation.
    ranked = sorted((sha256(f'scratch-rotation-v1/{seed}/{index}/{i}'.encode()).digest(), i)
                    for i in range(games))
    slots = [None] * games
    for offset, side in enumerate(('corp', 'runner')):
        for _, i in ranked[offset:games//4:2]:
            slots[i] = side
    return sha256(json.dumps(slots, separators=(',', ':')).encode()).hexdigest()


def _epoch(event, rows, decisions, seats):
    _keys(event, 'ppo')
    p = event['ppo']
    _keys(p, 'steps choices policy_loss value_mse entropy padding change_loss behavior_kl clip_fraction')
    _require(_count(p['steps']) and p['steps'] == rows and _count(p['choices']) and p['choices'] == decisions
             and _number(p['policy_loss']) and all(_number(p[k]) and p[k] >= 0 for k in
                 ('value_mse', 'entropy', 'change_loss', 'behavior_kl', 'clip_fraction'))
             and p['clip_fraction'] <= 1, 'invalid learner exposure or PPO statistics')
    padding = p['padding']
    _keys(padding, 'steps board actions')
    for item in padding.values():
        _keys(item, 'live allocated multiple')
        n, alloc = item['live'], item['allocated']
        _require(_count(n, rows) and _count(alloc, n) and _number(item['multiple'])
                 and item['multiple'] == round(alloc/n, 3), 'invalid padding')
    total = padding['steps']['allocated']
    _require(padding['steps']['live'] == rows and padding['actions']['live'] >= rows + decisions
             and total % 16 == 0 and total <= rows + 15*seats, 'wrong recurrent or menu coverage')
    return total, padding['board']['live'], padding['actions']['live']


def _timing(timer, graph, audit, update):
    _keys(timer, 'total_s decisions_s games_s rollout_s credit_s staging_s epochs_s save_s '
                 'driver_cpu_s effective_lr ppo_no_prefill peak_MiB')
    for key in ('total_s', 'decisions_s', 'games_s', 'rollout_s', 'credit_s', 'staging_s', 'save_s',
                'driver_cpu_s', 'effective_lr'):
        _require(_number(timer[key]) and timer[key] > 0, 'invalid ' + key)
    epochs = timer['epochs_s']
    phases = [timer[k] for k in ('rollout_s', 'credit_s', 'staging_s', 'save_s')]
    _require(type(epochs) is list and len(epochs) == 2 and all(_number(t) and t > 0 for t in epochs)
             and isclose(timer['total_s'], fsum(phases + epochs), rel_tol=1e-12)
             and timer['effective_lr'] == 3e-6 and timer['ppo_no_prefill'] is True
             and _number(update['decisions_per_second'])
             and isclose(update['decisions_per_second'], update['decisions']/timer['rollout_s'])
             and isclose(timer['decisions_s'], update['decisions']/timer['total_s'])
             and isclose(timer['games_s'], update['games']/timer['total_s']), 'invalid clock or rate')
    times = [audit[k] for k in ('native_s', 'audit_s', 'recovery_s')]
    _require(all(_number(t) and t >= 0 for t in times) and times[0] > 0
             and fsum(times) <= timer['rollout_s'] + 1e-8, 'invalid verifier timing')
    peak = timer['peak_MiB']
    _require(_count(peak) and bool(peak) == (graph is not None), 'missing or unexpected graph log')
    if graph is not None:
        _keys(graph, 'graphs oom replays dynamic peak_MiB')
        _require(all(_count(n) for n in graph.values()) and 0 < graph['peak_MiB'] <= peak
                 and graph['replays'] + graph['dynamic'] > 0, 'invalid graph counters')


def verify_rotation(label: str, index: int, seed: int, games: int, initial: str,
                    prior: list[str], log: list[dict]) -> dict:
    """Validate one queue_catalogue ready marker against its own arm prefix."""
    _require(label in ('control', 'older') and _count(index) and _count(seed)
             and _count(games, 8) and games % 8 == 0 and type(prior) is list and len(prior) == index
             and _digest(initial) and all(map(_digest, prior)), 'invalid schedule or checkpoint chain')
    _require(type(log) is list and len(log) in (5, 6) and all(type(r) is dict for r in log),
             'expected verifier, optional graphs, iteration, two passes and timer')
    audit, *graphs, update, first, second, timer = log
    _keys(audit, 'native_s replayed verified disputed streamed recovery_s audit_s')
    _require(audit['streamed'] is True and _count(audit['verified']) and audit['verified'] == games,
             'incomplete independent audit')
    for ids in (audit['replayed'], audit['disputed']):
        _require(type(ids) is list and all(_count(i) and i < games for i in ids)
                 and ids == sorted(set(ids)), 'invalid repair indices')
    _require(set(audit['disputed']) <= set(audit['replayed']), 'unrepaired dispute')
    _keys(update, 'iteration teacher_free rollout_sha256 behavior_sha256 rotation forced_passes games '
                  'corp_wins decisions decisions_per_second')
    _require(_count(update['iteration']) and update['iteration'] == index and update['teacher_free'] is True
             and _count(update['games']) and update['games'] == games and _count(update['forced_passes'])
             and _count(update['corp_wins']) and update['corp_wins'] <= games, 'wrong iteration or outcomes')
    info = update['rotation']
    _keys(info, 'all_behavior_sha256 all_decisions roles_sha256 seats rival_lag rival_version rival_sha256')
    lag = 0 if label == 'control' else 8
    version = max(0, index - lag)
    _require(_count(info['rival_lag']) and info['rival_lag'] == lag and _count(info['rival_version'])
             and info['rival_version'] == version and info['rival_sha256'] == (prior[version-1] if version else initial)
             and info['roles_sha256'] == _roles(seed, index, games), 'incorrect opponent or rotation')
    _keys(info['seats'], 'corp runner')
    seats = games * 7 // 8
    rows = decisions = excluded = 0
    for seat in info['seats'].values():
        _keys(seat, 'seats rows decisions excluded')
        # Ordinary registered starts (no raid/setup) offer keep or redraw
        # to both seats before turn one. Only sole Continue is bypassed.
        _require(all(_count(n) for n in seat.values()) and seat['seats'] == seats
                 and seats <= seat['decisions'] <= seat['rows'] and seat['excluded'] >= games//8,
                 'unbalanced or impossible seat exposure')
        rows += seat['rows']
        decisions += seat['decisions']
        excluded += seat['excluded']
    _require(_count(update['decisions']) and update['decisions'] == decisions and _count(info['all_decisions'])
             and info['all_decisions'] == decisions + excluded
             and rows + excluded + update['forced_passes'] <= games * 24_000, 'invalid decision totals')
    _require(_epoch(first, rows, decisions, 2*seats) == _epoch(second, rows, decisions, 2*seats),
             'changed live population between passes')
    _timing(timer, graphs[0] if graphs else None, audit, update)
    hashes = {k: update[k] for k in ('behavior_sha256', 'rollout_sha256')}
    hashes.update({k: info[k] for k in ('all_behavior_sha256', 'roles_sha256', 'rival_sha256')})
    _require(all(map(_digest, hashes.values())) and len(set(hashes.values())) == len(hashes),
             'invalid or conflated digests')
    return dict(decisions=decisions, all_decisions=decisions+excluded, rows=rows, **hashes)
