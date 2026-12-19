"""Independently verify peer assignments and seat exposure on committed E538 updates."""
from lagged_proof import _count, _digest, _epoch, _roles
from ordered_learner import verify
from peer_league import PARENT, PEERS, SEEDS, ROLE_SEED, require


def check(log, seed, lane, step, games):
    require(type(seed) is int and seed in SEEDS and lane in ('lane0', 'lane1')
            and type(step) is int and 0 <= step < 40
            and games in (8, 432), 'Invalid peer trial')
    index = SEEDS.index(seed)
    rotating = (index, lane) in ((0, 'lane1'), (1, 'lane0'), (2, 'lane1'), (3, 'lane0'))
    peer = (index + step) % 4 if rotating else index
    audit, *graphs, update, first, second, timer = log
    record = timer['warm_rate']
    opening = record['opening']
    require(record['seed'] == seed and record['parent']['checkpoint'] == PARENT
            and record['rate'] == timer['effective_lr'] == 3e-6 and opening['rotating'] is rotating
            and opening['peer'] == index and opening['peer_sha256'] == PEERS[index]
            and opening['iteration'] == 0, 'Changed warm start or arm')
    require(len(graphs) == int(games == 432) and audit['streamed'] is True
            and audit['verified'] == update['games'] == games and update['teacher_free'] is True
            and update['iteration'] == step, 'Incomplete peer audit')
    r = update['rotation']
    require(r.keys() == {'peer', 'peer_sha256', 'iteration', 'rotating', 'roles_sha256', 'seats',
                         'all_behavior_sha256', 'all_decisions'}
            and _count(r['peer']) and r['peer'] == peer and r['peer_sha256'] == PEERS[peer]
            and r['rotating'] is rotating and _count(r['iteration']) and r['iteration'] == step
            and r['roles_sha256'] == _roles(ROLE_SEED, step, games), 'Changed opponent or seat schedule')
    hashes = (update['behavior_sha256'], r['all_behavior_sha256'], update['rollout_sha256'])
    require(len(set(hashes)) == 3 and all(map(_digest, hashes)), 'Invalid full or masked digest')
    n = 7*games//8
    require(r['seats'].keys() == {'corp', 'runner'}, 'Missing peer seat')
    rows = decisions = excluded = 0
    for seat in r['seats'].values():
        require(seat.keys() == {'seats', 'rows', 'decisions', 'excluded'}
                and all(map(_count, seat.values())) and seat['seats'] == n
                and n <= seat['decisions'] <= seat['rows']
                and seat['excluded'] >= games//8, 'Wrong peer exposure')
        rows += seat['rows']
        decisions += seat['decisions']
        excluded += seat['excluded']
    require(update['decisions'] == decisions and r['all_decisions'] == decisions+excluded
            and _epoch(first, rows, decisions, 2*n) == _epoch(second, rows, decisions, 2*n)
            and verify(log)['observations'] == rows, 'Wrong learner population')
    return dict(peer=peer, rotating=rotating, rows=rows, decisions=decisions, excluded=excluded)
