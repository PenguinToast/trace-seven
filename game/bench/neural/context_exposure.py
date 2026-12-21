"""E1090. How many novel Runner title combinations reached new co-occurrences?

Measure the sealed E1047 training inputs only. Within each identity count
distinct two-title and three-title subsets, irrespective of copies. Also
compare the coverage of titles and combinations in development lists,
without reading results, using fixed E1030 deck definitions. Never use
these lists or statistics for training or sampling.
"""
from collections import Counter
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
import context_schedule as spec
import registration_support as reference


def lists(arm):
    raw = regular(Path('.neural/context-input-e1047')/(arm+'.json')).read_bytes()
    require(sha256(raw).hexdigest() == spec.FIELDS[arm][0], 'Changed E1047 input')
    table = json.loads(raw)
    rounds, decks = table['registrations'], table['decks']
    require(len(rounds) == 40 and all(len(pairs) == 432 for pairs in rounds), 'Wrong course')
    return [decks[i] for tokens in rounds for _, i in tokens[:430]]


def exposures(decks, k):
    """Count registrations, including repeats. Multiplicity within one list is irrelevant."""
    require(k in (1, 2, 3), 'Unexpected order')
    freq = Counter()
    for d in decks:
        require(d['side'] == 'runner' and len(d['cards']) >= k, 'Wrong deck')
        freq[d['identity'], tuple(sorted(d['cards']))] += 1
    counts = Counter()
    for (identity, titles), times in freq.items():
        for subset in combinations(titles, k):
            counts[identity, subset] += times
    return counts


def compare(stock, exchanged, test):
    """Effective support is the inverse probability two draws coincide."""
    def metrics(counts, other):
        mass = sum(counts.values())
        total = sum(test.values())
        return dict(distinct=len(counts), occurrences=mass,
                    effective=mass**2/sum(n*n for n in counts.values()),
                    exclusive=sum(1 for key in counts if key not in other),
                    exclusive_mass=sum(n for key, n in counts.items() if key not in other),
                    dev_total=total, dev_covered=sum(n for key, n in test.items() if key in counts),
                    dev_only_here=sum(n for key, n in test.items() if key in counts and key not in other))
    return dict(control=metrics(stock, exchanged), context=metrics(exchanged, stock))


def report():
    control, treatment = map(lists, ('control', 'context'))
    require(len(control) == len(treatment) == 17200
            and all((d['format'], d['identity']) == (e['format'], e['identity'])
                    for d, e in zip(control, treatment, strict=True)), 'Changed Runner assignment')
    dev, pairs = reference.development()
    indices = Counter(r for c, r in pairs)
    require(len(indices) == 24 and set(indices.values()) == {6}, 'Unexpected development mix')
    test = [dev[i] for i in sorted(indices)]
    return {k: compare(exposures(control, k), exposures(treatment, k), exposures(test, k)) for k in (1, 2, 3)}


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
