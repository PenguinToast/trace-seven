"""E844. Independent Scratch streams for the indexed upload crossover.

The TS registration rotation is common. Each learner receives a private
chance namespace and training seed. Upload mode never selects a loss,
parent or optimizer. Both seats use the E763 shared two-pass recipe.
"""
from hashlib import sha256

from span_parents import PARENTS as SOURCES
from stream_epoch import verify


SEEDS = {'stream-a': (1321, 1303), 'stream-b': (1307, 1319)}
PARENTS = {'stream-a': SOURCES['span-a'], 'stream-b': SOURCES['span-b']}
WORKLOADS = {
    'stream-a-0': '6595391035209536ec6787a165d16d7a048a329e21f687e0f14785ab7eec5218',
    'stream-a-1': '45bd99df223e829bfa85aac6dab33da9a97333e26c5bde1f7dded82acf44d8b8',
    'stream-b-0': '82b5d8029b5431424bf2b3c35fe0bdd400b273a948c208a32cf85b2faa7321c2',
    'stream-b-1': 'db38f49a3f9dc3f4af48b1475447d7b49185ea71c09448f7cd2d98f4c3165dff',
}
WARM = 'b4effce898d9803dbdc2886189c4bcdece3f419b60cd2a65605a09175a2f7ae7'


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def assignment(seed, arm, workload):
    require(type(seed) is int and arm in ('lane0', 'lane1'), 'Invalid stream assignment')
    slot = int(arm[-1])
    name, = [k for k, pair in SEEDS.items() if seed == pair[slot]]
    return dict(parent=PARENTS[name].copy(), seed=seed, workload=workload, rate=3e-6,
                entropy=.003, shared=True)


def check_workloads(name, lane, raw, sibling, small):
    """Both files are generated before either child starts, including after restart."""
    require(name in SEEDS and lane in ('lane0', 'lane1') and raw != sibling,
            'Expected independent stream workloads')
    if not small:
        slot = int(lane[-1])
        require(sha256(raw).hexdigest() == WORKLOADS[f'{name}-{slot}']
                and sha256(sibling).hexdigest() == WORKLOADS[f'{name}-{1-slot}'],
                'Changed stream workloads')


def inject(raw):
    """Adapt the sealed warm handoff to both independent lanes in a disposable copy."""
    require(sha256(raw).hexdigest() == WARM, 'Expected E763 warm adapter')
    text = raw.decode()
    for old, new in (
        ('from shared_rule import SEEDS, PARENTS, TREATMENT, assignment, require, verify',
         'from stream_rule import SEEDS, PARENTS, check_workloads, assignment, require, verify'),
        ("f'{root.name}-0/{i}/0'", "f'{root.name}-{lane[-1]}/{i}/0'"),
        ("require((root/(sibling+'-workload.json')).read_bytes() == raw, 'Different lane workloads')",
         "check_workloads(root.name, lane, raw, (root/(sibling+'-workload.json')).read_bytes(), small)"),
        ('SEEDS[folder.parent.name][0]', 'SEEDS[folder.parent.name][int(folder.name[-1])]'),
    ):
        require(text.count(old) == 1, 'Changed independent stream hook')
        text = text.replace(old, new)
    compile(text, 'warm_rate.py', 'exec')
    return text.encode()
