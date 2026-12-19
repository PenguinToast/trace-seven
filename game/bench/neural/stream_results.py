"""Verify E573 JSON records on the operator without Torch or a simulator.

report(folder, devices) accepts the frozen stream_fixture directory and two
execution-ordered lists of stream_trial.benchmark results keyed by GPU slot.
The caller authenticates the worker image, deployment slots and outer clock.
"""
import json
import math
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stream_fixture as fixture
from stream_fixture import require
import stream_trial as trial


MODES = ('split', 'shared')
KINDS = ('serial', 'overlap')
RUNTIME = ('NVIDIA GeForce RTX 4090', '2.9.1+cu128', '12.8')
PARTS = ('pack_s', 'inference_s', 'sample_record_s', 'guard_s', 'overlap_work_s')
CLOCK = ('start', 'end', 'wall_s')


def _positive(value):
    return type(value) in (float, int) and 0 < value < math.inf


def _same(a, b):
    # Python equality conflates booleans and counts, and the sign of a zero.
    return json.dumps(a, sort_keys=True, allow_nan=False) == json.dumps(b, sort_keys=True, allow_nan=False)


def _expected(folder, tag):
    path, _, marker = fixture.tape(folder, tag)
    log = marker['log']
    rollout, graphs = log[-4], log[1]
    coverage = log[-1]['ordered_ppo']
    # E470 actor and both each routed every graphable frame through
    # ordered delivery on these four opening tapes. None was wide.
    actor = dict(choices_sha256=marker['files']['.choices.json'],
                 rollout_sha256=rollout['rollout_sha256'], behavior_sha256=rollout['behavior_sha256'],
                 rows=coverage['observations'], neural_steps=coverage['observations'],
                 games=rollout['games'], decisions=rollout['decisions'],
                 max_batch=json.loads(path.read_bytes())['parallel'], graphs=graphs['graphs'], oom=0,
                 frames=[graphs['replays'], 0, graphs['dynamic']], batches=graphs['replays']+graphs['dynamic'])
    checks = []
    for sweep in coverage['passes']:
        n = sweep['forward']
        checks.append(dict(gathers=n, norm_groups=[min(128, n-i) for i in range(0, n, 128)],
                           model_tensors=104, optimizer_tensors=300))
    learner = dict(stores_sha256=fixture.PINS[tag][2], shuffle=marker['shuffle'], checks=checks,
                   ppo=[item['ppo'] for item in log[-3:-1]], coverage=coverage)
    return actor, learner


def _timed(row, expected, keys):
    require(type(row) is dict and row.keys() == {*expected, *keys, *CLOCK}
            and _same({k: row[k] for k in expected}, expected), 'Changed archived work or routing')
    require(all(_positive(row[k]) for k in CLOCK)
            and row['wall_s'] == row['end']-row['start'], 'Bad measurement clock')


def _actor(row, expected):
    actor, learner = expected
    _timed(row, actor, (*PARTS, 'verification_s', 'upload_bytes', 'readback_bytes'))
    require(all(_positive(row[k]) for k in (*PARTS, 'verification_s'))
            and row['guard_s'] <= row['pack_s'] and row['overlap_work_s'] <= row['inference_s']
            and sum(row[k] for k in PARTS[:3]) <= row['wall_s'] + 1e-6, 'Bad actor component clock')
    # Readback contains 192 hidden floats, a value and each padded move score.
    # Upload contains 52 header/address words, plus board and menu per row.
    n = actor['rows']
    up, down = row['upload_bytes'], row['readback_bytes']
    require(type(up) is type(down) is int and down % 4 == 0, 'Bad transfer accounting')
    actions = down//4-193*n
    boards, rem = divmod(up-2*(52*n+36*actions), 64)
    live = learner['ppo'][0]['padding']
    max_board, max_actions = learner['coverage']['maxima']
    require(not rem and live['actions']['live'] <= actions <= n*max_actions
            and live['board']['live'] <= boards <= n*max_board, 'Impossible transfer sizes')
    return dict(upload_bytes=up, readback_bytes=down)


def _learner(row, expected):
    _timed(row, expected[1], ('epochs_s',))
    times = row['epochs_s']
    require(type(times) is list and len(times) == 2 and all(map(_positive, times))
            and math.isclose(sum(times), row['wall_s'], abs_tol=1e-8), 'Bad PPO pass clocks')


def _verify(slot, data, expected):
    require(type(data) is dict and data.keys() == {'mode', 'pair', 'reverse', 'actor', 'learner', 'summary'}
            and data['pair'] == 'ab'[slot] and data['mode'] in MODES and type(data['reverse']) is bool,
            'Unexpected GPU pair, mode or direction')
    mode, reverse = data['mode'], data['reverse']
    a, b = data['actor'], data['learner']
    keys = {'tag', 'device', 'torch', 'cuda', 'pid', 'stream', 'peak_bytes', 'warmup', 'trials'}
    require(type(a) is type(b) is dict and a.keys() == keys and b.keys() == keys | {'input'},
            'Incomplete actor or learner evidence')
    for lane, index in ((a, int(not reverse)), (b, int(reverse))):
        require(lane['tag'] == 'ab'[slot]+str(index)
                and (lane['device'], lane['torch'], lane['cuda']) == RUNTIME
                and all(type(lane[k]) is int and lane[k] > 0 for k in ('pid', 'stream', 'peak_bytes'))
                and lane['peak_bytes'] < 24 << 30 and type(lane['trials']) is list and len(lane['trials']) == 4,
                'Wrong lane, runtime or trial count')
    require((a['pid'] == b['pid']) == (mode == 'shared') and (mode == 'split' or
            (a['stream'] != b['stream'] and a['peak_bytes'] == b['peak_bytes'])), 'Wrong process layout')
    x, y = expected[a['tag']], expected[b['tag']]
    payload = {b['tag']: _actor(b['input'], y), a['tag']: _actor(a['warmup'], x)}
    _learner(b['warmup'], y)
    require(b['input']['end']+b['input']['verification_s'] <= b['warmup']['start']
            and b['warmup']['end'] <= a['warmup']['start'], 'Concurrent warmup')
    boundary = a['warmup']['end']+a['warmup']['verification_s']
    actors, learners = a['trials'], b['trials']
    for actor, learner in zip(actors, learners, strict=True):
        require(_actor(actor, x) == payload[a['tag']], 'Different transfer during timed replay')
        _learner(learner, y)
        require(boundary <= min(actor['start'], learner['start']), 'Trial overlaps setup or prior verification')
        boundary = max(actor['end'], learner['end'])+actor['verification_s']
    summary = trial.summarize(actors, learners, trial.REVERSE if reverse else trial.ORDER)
    require(_same(summary, data['summary']), 'Mismatched joint clock or treatment order')
    for row, actor, learner in zip(summary['trials'], actors, learners, strict=True):
        row.update({k: actor[k] for k in PARTS}, pass1_s=learner['epochs_s'][0], pass2_s=learner['epochs_s'][1],
                   start_skew_s=learner['start']-actor['start'])
    metrics = ('window_s', 'actor_s', 'learner_s', *PARTS, 'pass1_s', 'pass2_s')
    for kind in KINDS:
        summary['medians'][kind] = {k: median(t[k] for t in summary['trials'] if t['mode'] == kind)
                                    for k in metrics}
    return dict(mode=mode, reverse=reverse, actor=a['tag'], learner=b['tag'], transfers=payload,
                peak_bytes=[a['peak_bytes'], b['peak_bytes']], **summary)


def verify(folder, slot, data):
    """Check one raw measurement, including both warmups and the learner input."""
    require(type(slot) is int and slot in (0, 1), 'Wrong device')
    return _verify(slot, data, {tag: _expected(folder, tag) for tag in fixture.PINS if tag[0] == 'ab'[slot]})


def _compare(contests):
    # Each direction contributes one median per timing mode. Sum matched
    # times before dividing, preserving the same work on both sides.
    result = {}
    for kind in KINDS:
        total = {mode: {k: sum(c[mode]['medians'][kind][k] for c in contests)
                        for k in contests[0][mode]['medians'][kind]} for mode in MODES}
        speed = {k: v/total['shared'][k] for k, v in total['split'].items()}
        result[kind] = dict(**total, split_over_shared=speed)
    result['normalized_speedup'] = (result['overlap']['split_over_shared']['window_s'] /
                                    result['serial']['split_over_shared']['window_s'])
    return result


def report(folder, devices):
    """Pair like-for-like tape assignments before pooling directions or GPUs."""
    require(type(devices) is dict and all(type(i) is int for i in devices) and set(devices) == {0, 1},
            'Require two GPU records')
    expected = {tag: _expected(folder, tag) for tag in fixture.PINS}
    result, contests = [], []
    for slot in (0, 1):
        require(type(devices[slot]) is list and len(devices[slot]) == 4, 'Expected two directions and two modes')
        runs = [_verify(slot, data, expected) for data in devices[slot]]
        order = MODES if slot == 0 else MODES[::-1]
        require([(r['mode'], r['reverse']) for r in runs] ==
                [(m, False) for m in order]+[(m, True) for m in order[::-1]], 'Wrong counterbalance')
        require(all(r['transfers'] == runs[0]['transfers'] for r in runs), 'Different transfers between conditions')
        pairs = [{r['mode']: r for r in block} for block in (runs[:2], runs[2:])]
        result.append(dict(slot=slot, trials=runs, by_direction=[_compare([p]) for p in pairs],
                           combined=_compare(pairs)))
        contests.extend(pairs)
    return dict(devices=result, combined=_compare(contests),
                note='Times sum paired medians in seconds. Split/shared above one favors a shared context. '
                     'Normalized speedup divides that ratio in overlap by its serial counterpart. '
                     'Guard and deferred work lie within packing and inference. Shared peaks refer to one process. '
                     'Fixed replay excludes simulation, verification, credit, staging and checkpoint saves.')
