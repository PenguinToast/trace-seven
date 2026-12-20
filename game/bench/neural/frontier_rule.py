"""E849. Fork four independent shared learners from the later E712 endpoints."""
from hashlib import sha256

from frontier_parents import PARENTS
from stream_epoch import verify


SEEDS = {'frontier-a': (1327, 1361), 'frontier-b': (1367, 1373)}
WORKLOADS = {
    'frontier-a-0': '0b36893efacae8065c8d72156195aca3a3b2143865932d60358543ffdfd2a92d',
    'frontier-a-1': '36fb05fa785fe579bc7a7a2968a2892c93ff7130380bb653fadbff2a741e6e7e',
    'frontier-b-0': '5b7dff044f414dd172f46155cadd1492106665cc9a3e0c30179e389ed7a4c1dd',
    'frontier-b-1': 'fae151a90aa159c161f82069ebe348144bac5bd1bc05a470a4066e1a303b6cca',
}
WARM = '7640d194e860c42856f93a0086dccfe3e54d112fdb3ab205895c78aead31f0e6'
# The sealed E844 queue uses this module name for its admission checks.
BRIDGE = b'from frontier_rule import SEEDS, PARENTS, WORKLOADS, check_workloads, assignment, require, verify\n'


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid frontier assignment')
    name, = [job for job, pair in SEEDS.items() if seed == pair[int(arm[-1])]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, shared=True)


def check_workloads(name, lane, raw, sibling, small):
    require(name in SEEDS and lane in ('lane0', 'lane1') and raw != sibling, 'Expected distinct schedules')
    if not small:
        slot = int(lane[-1])
        require(sha256(raw).hexdigest() == WORKLOADS[f'{name}-{slot}']
                and sha256(sibling).hexdigest() == WORKLOADS[f'{name}-{1-slot}'],
                'Changed frontier workload')


def inject(raw):
    """Keep restart accounting unchanged. The starting policy now has 240 updates."""
    require(sha256(raw).hexdigest() == WARM, 'Expected E844 handoff')
    before = b"state['step'] == 80 and meta['games'] == 17280"
    after = b"state['step'] == 2*parent['update'] and meta['games'] == 432*parent['update']"
    require(raw.count(before) == 1, 'Changed inherited update check')
    return raw.replace(before, after).replace(b'E475', b'E712')
