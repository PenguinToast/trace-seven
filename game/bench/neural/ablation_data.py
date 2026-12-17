"""Select matched, complete games from the training split for small ablations."""

from collections import defaultdict
from math import fsum
import random

from learning import designs


def balanced_subset(sequences, spec, games, seed):
    """Cover all training designs, then fill the budget with random deals.

    The caller supplies the training half of learning.dataset, in Corp/Runner
    pairs. Selection uses only registered lists and identities, never outcomes.
    """
    size, odd = divmod(len(sequences), 2)
    if odd or not 0 < games <= size:
        raise ValueError(f'Expected complete seat pairs and 1 to {size} games')
    rng = random.Random(seed)
    order = list(range(size))
    rng.shuffle(order)
    cards = {}
    sources = defaultdict(list)
    for i in order:
        corp, runner = sequences[2*i:2*i+2]
        if not corp.rows or not runner.rows or corp.rows[0][4] != 0 or runner.rows[0][4] != 1:
            raise ValueError('Expected Corp then Runner in each pair')
        ids = designs(corp, spec)
        if ids != designs(runner, spec):
            raise ValueError('Mismatched decklists within a pair')
        cards[i] = ids
        for key in ids:
            sources[key].append(i)

    # Start with the scarcest print. Prefer a pairing that covers other
    # rare prints too. Equal scores follow the seeded deal order.
    weight = {k: 1 / len(group)**2 for k, group in sources.items()}
    needed = set(sources)
    chosen = []
    for key in sorted(sources, key=lambda k: (len(sources[k]), k)):
        if key in needed:
            best = max(sources[key], key=lambda i: fsum(weight[k] for k in cards[i] & needed))
            chosen.append(best)
            needed.difference_update(cards[best])
    if len(chosen) > games:
        raise ValueError(f'Greedy coverage needs {len(chosen)} games for this seed, budget is {games}')

    reserved = set(chosen)
    rest = [i for i in range(size) if i not in reserved]
    rng.shuffle(rest)
    chosen.extend(rest[:games - len(chosen)])
    rng.shuffle(chosen)
    return [seq for i in chosen for seq in sequences[2*i:2*i+2]]
