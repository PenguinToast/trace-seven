"""Mix A1 and B0 within each audited Corp batch, retaining original deal IDs.

Mask values select the Runner only. They never enter network inputs, the
simulator or the callers' RNG streams. A retry gets fresh recurrent histories.
"""
from contextlib import contextmanager
from hashlib import sha256

from response_plan import ROUNDS, SMOKE, canonical, digest, require


GAMES = 432
# E1186 expands each round in this exact order, including both shared lessons.
FORMATS = ('standard',)*161 + ('open',)*269 + ('starter', 'boosted')


def validate_rounds(rounds, *, games=GAMES):
    """Check the actual registered labels in addition to the worker's workload hash."""
    require(type(games) is int and games in (GAMES, SMOKE[1])
            and len(rounds) == (ROUNDS if games == GAMES else SMOKE[0]),
            'Unexpected mixed study dimensions')
    for row in rounds:
        require(row['games'] == len(row['pairs']) == games and all(
            len(pair) == 2 and all(d['format'] == label for d in pair)
            for pair, label in zip(row['pairs'], FORMATS[:games], strict=True)),
            'Changed mixed study registration strata')


def assignment(seed, iteration, replicate, *, games=GAMES):
    """0 selects A1 and 1 selects B0. Replicate 1 reverses every pairing."""
    require(type(seed) is int and 0 < seed < 2**63 and type(iteration) is int and 0 <= iteration < ROUNDS
            and type(replicate) is int and replicate in (0, 1)
            and type(games) is int and games in (GAMES, SMOKE[1]), 'Invalid mixed schedule')

    def rank(i):
        return sha256(f'response-mix-v1/{seed}/{iteration}/{i}'.encode()).digest()

    # Alternate which Runner receives the odd extra Standard match. Both
    # Runners also play each lesson exactly 20 times across 40 updates.
    odd = iteration % 2
    if games == GAMES:
        strata = ((0, 161, 80+odd), (161, 430, 135-odd))
        selected = {430+odd}
    else:
        strata = ((0, 2, 1),)
        selected = set()
    for start, stop, quota in strata:
        selected.update(sorted(range(start, stop), key=rank)[:quota])
    return tuple(int(i in selected) ^ replicate for i in range(games))


def schedule_hash(seed, replicate, *, games=GAMES, updates=ROUNDS):
    require(type(updates) is int and 0 < updates <= ROUNDS, 'Invalid mixed horizon')
    return digest(canonical([assignment(seed, i, replicate, games=games) for i in range(updates)]))


def _balanced(mask):
    require(type(mask) is tuple and len(mask) in (GAMES, SMOKE[1])
            and all(type(n) is int and n in (0, 1) for n in mask) and 2*sum(mask) == len(mask),
            'Expected a balanced binary Runner assignment')


def local_mask(jobs, mask):
    """TS recovery batches can be arbitrarily unbalanced subsets of original deals."""
    from lagged_credit import local_roles
    _balanced(mask)
    return local_roles(jobs, mask)


@contextmanager
def use_mixed(rivals, rival_graphs, jobs, mask):
    """Use E842's guarded Corp/Runner split and split only the Runner stream again."""
    import native_forward
    from lagged_actors import LaggedForward, use_opponent

    selected = local_mask(jobs, mask)
    first, second = rivals
    a, b = rival_graphs
    # The outer split retains the Corp batch and every Corp history intact.
    # The inner one sees only Runners. Both reuse the same device-side order
    # restoration and -inf menu padding before arena samples the joined rows.
    roles = tuple('runner' if v else None for v in selected)
    with use_opponent(first, a, ('runner',)*len(selected)):
        outer = native_forward.Forward

        def create(model, graphs, games, *, optimized=False):
            actor = outer(model, graphs, games, optimized=optimized)
            # The split constructors check Corp/A1 and A1/B0. Also disallow
            # any parameter storage shared between the Corp and B0.
            storage = {p.untyped_storage().data_ptr() for p in model.parameters()}
            require(all(p.untyped_storage().data_ptr() not in storage for p in second.parameters()),
                    'Runner shares parameters with Corp')
            actor._old = LaggedForward(first, a, games, rival=second, rival_graph=b,
                                       roles=roles, optimized=optimized)
            return actor

        # use_opponent owns the one-play/thread checks and restores the
        # original Forward even on an exception during a repair.
        native_forward.Forward = create
        yield selected


def tag(jobs, tapes, mask):
    """After identify(), bind both seats to the original Runner before replacement."""
    selected = local_mask(jobs, mask)
    for tape in tapes:
        i = tape.job
        require(type(i) is int and 0 <= i < len(jobs) and not hasattr(tape, 'mixed_runner')
                and tape.rotation[0] == jobs[i]['index'], 'Wrong mixed trajectory or deal')
        tape.mixed_runner = selected[i]


def verify(tapes, mask):
    """Check every accepted pair before PPO and return its assignment digest."""
    _balanced(mask)
    require(len(tapes) == 2*len(mask), 'Missing mixed seat')
    for i, tape in enumerate(tapes):
        deal, seat = divmod(i, 2)
        require(tape.rotation == (deal, ('corp', 'runner')[seat], seat == 1)
                and getattr(tape, 'mixed_runner', None) == mask[deal], 'Changed mixed seat or rival')
    return digest(canonical(mask))
