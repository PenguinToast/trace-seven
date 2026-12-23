"""Apply the segment credit only to the verified batch of the assigned Voyage learner."""
from contextlib import ExitStack, contextmanager
from pathlib import Path
import re
from unittest.mock import patch

from stock_gate import require
from voyage_rule import SEEDS, LANES, ROUNDS, rate


# First-step digests in Voyage recovery generation 5. Check the data from before
# the first optimization, after which the policies can change their own histories.
INITIAL = {
    2089: (179306, 'caa5e8010dbfe6afb7f04b1aff7ca7859fa8c8b3abbbd8f5610cb00d52fd8cc8',
           '8fb8dc18c4d5632c3e8471825baaeec77d1db20dfa9cf8286f3e791b278b1bac'),
    2099: (197618, 'd1753da578fdba0926f5bade6d484dd4ff0f5f53d74b6cf9e1c0e9b0bb318c1c',
           '261e6fa32683c4b97799f2113f1b7baa7db057a7eb4cc56f70b4351a69f3e55f'),
    2111: (196383, '77ba999572685db3ab1767564e8f17d8dfe23a8fe924ad8cd5a116e5f391c3a1',
           '1386b686b6370f1645a8d6f6c680308e75ae11c9c2180fae8cc396fa0dd23c42'),
    2113: (183057, '6884da7254ddaf6afee3e50d10b48c5dc4bfe7488bd755df20de5a2ef797f135',
           'f551973701f8e5c91cf8060fecd796bb44b73717629d6c8d8adf643a63b4e20c'),
}
COUNTS = {'learner', 'update', 'blocks', 'games', 'roots', 'later', 'terminals', 'following', 'changed'}
HASHES = {'ordinary_sha256', 'opening_sha256', 'line_sha256', 'applied_sha256',
          'rollout_sha256', 'behavior_sha256'}


def verify(row, job, lane, i, *, smoke=False):
    p = row.get('line')
    require(job in SEEDS and lane in LANES and type(smoke) is bool and type(i) is int
            and 0 <= i < (4 if smoke else ROUNDS) and type(p) is dict
            and not {'outlook', 'stitch', 'unroll', 'age', 'placement'} & row.keys()
            and set(p) == COUNTS | HASHES | {'arm', 'passes'} and p['arm'] == 'line'
            and all(type(p[k]) is int for k in COUNTS) and p['update'] == i
            and p['learner'] == SEEDS[job][LANES.index(lane)], 'Wrong line assignment')
    log = row['log']
    update, timer = log[-4], log[-1]
    require(update['iteration'] == i and update['teacher_free'] is True
            and p['games'] == update['games'] == (2 if smoke else 432)
            and p['blocks'] == timer['shared']['blocks'] > 0
            and timer['shared']['device'] == ('cpu' if smoke else 'cuda')
            and timer['effective_lr'] == rate(job, LANES.index(lane))
            and all(e['ppo']['choices'] == update['decisions'] > 0
                    and e['ppo']['padding']['steps']['allocated'] == 16*p['blocks'] for e in log[-3:-1])
            and 0 <= p['terminals'] <= p['roots'] <= p['games']
            and 0 <= p['following'] <= p['later']
            and 0 <= p['changed'] <= p['roots']+p['later'] <= update['decisions']
            and (p['roots'] or not p['later']), 'Invalid line coverage')
    require(type(p['passes']) is list and len(p['passes']) == 2
            and all(type(h) is str and re.fullmatch('[0-9a-f]{64}', h)
                    for h in [*p['passes'], *(p[k] for k in HASHES)])
            and p['line_sha256'] == p['applied_sha256']
            and (p['line_sha256'] != p['ordinary_sha256']) == bool(p['changed'])
            and all(p[k] == update[k] for k in ('rollout_sha256', 'behavior_sha256')),
            'Unverified label or pass')
    if not smoke:
        require(0 < p['following'] and 0 < p['changed'] and p['line_sha256'] != p['opening_sha256'],
                'Missing later decisions')
        if i == 0:
            require((update['decisions'], p['rollout_sha256'], p['behavior_sha256']) == INITIAL[p['learner']],
                    'Different initial Voyage rollout')


@contextmanager
def install(folder, slot, queue, device):
    import duplex_worker
    import line_credit
    import outlook_credit

    info = queue.read(folder/'run.json')
    lane = Path(info['commands'][slot][1])
    job = lane.parent.name
    smoke, cursor = info['smoke'], info['starts'][slot]
    require(type(smoke) is bool and type(cursor) is int and 0 <= cursor <= info['rounds']
            and info['rounds'] == (4 if smoke else ROUNDS)
            and lane.name == LANES[slot] and job == tuple(SEEDS)[device], 'Wrong line worker')
    seed = SEEDS[job][slot]
    create, publish = duplex_worker._Gate, queue.receipt
    pending = None

    def attach(*args, **kwargs):
        gate = create(*args, **kwargs)
        import stream_epoch
        prepare = stream_epoch.prepare

        def checked(args, sequences, spec, teacher_free, shared):
            nonlocal pending
            require(pending is None and gate.index == 2*cursor+slot and teacher_free is shared is True
                    and len(sequences) == (4 if smoke else 864) and args.epochs == 2
                    and args.seed == seed and args.lr == rate(job, slot) and args.output == lane
                    and args.device == ('cpu' if smoke else 'cuda'), 'Wrong line staging boundary')
            cache, ordered = prepare(args, sequences, spec, teacher_free, shared)
            require(gate.step == 3 and 'verified' in gate.windows[gate.index]
                    and ordered.plan.layout.cache is cache and cache.sequences is sequences
                    and cache.length == 16 and cache.targets.device.type == args.device,
                    'Unverified segment history')
            pending = dict(blocks=len(cache.index), passes=[],
                           **line_credit.labels(cache, 'line', seed, cursor))
            return cache, outlook_credit.Passes(ordered, cache, pending)

        hooks.enter_context(patch.object(stream_epoch, 'prepare', checked))
        return gate

    def receipt(path, row):
        nonlocal pending, cursor
        require(path == lane/f'{cursor:04d}.ready.json' and 'line' not in row and pending is not None,
                'Missing or repeated line marker')
        proof = dict(pending, **{k: row['log'][-4][k] for k in ('rollout_sha256', 'behavior_sha256')})
        record = dict(row, line=proof)
        verify(record, job, lane.name, cursor, smoke=smoke)
        publish(path, record)
        pending = None
        cursor += 1

    with ExitStack() as hooks, patch.object(duplex_worker, '_Gate', attach), patch.object(queue, 'receipt', receipt):
        yield
        require(pending is None and cursor == info['rounds'], 'Unpublished line pass')
