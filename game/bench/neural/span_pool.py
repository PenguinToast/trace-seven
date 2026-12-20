"""E625. Is the second half of E542 still introducing new registrations?

Read only the authenticated schedule shared across the four learners. A printed
card in a deck is no evidence that it was drawn, played or resolved.
"""
from collections import Counter
import json
from pathlib import Path
from statistics import median
import subprocess
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import curve_results
from dual_report import digest, require
from opening_tapes import ordinary_ids
import span_plan
import span_results


def registration(deck):
    return deck['identity'], tuple(sorted(deck['cards'].items()))


def addresses(lists):
    return {digest(json.dumps(d, separators=(',', ':')).encode())[:16] for d in lists}


def count(records, catalog, dev):
    result = dict(games=len(records))
    pairs = Counter(tuple(map(registration, pair)) for pair in records)
    result.update(matchups=len(pairs), most_common=max(pairs.values()))
    for side, name in enumerate(('corp', 'runner')):
        lists = {p[side] for p in pairs}
        require(not addresses(lists) & dev, 'Training includes a measured development list')
        by_card = Counter()
        for pair, occurrences in pairs.items():
            identity, cards = pair[side]
            by_card[identity] += occurrences
            for card, _ in cards:
                by_card[card] += occurrences
        require(all(catalog[k][0] == name for k in by_card), 'Unknown print or wrong side')
        banned = {c for c, (s, ban) in catalog.items() if s == name and ban}
        result[name] = dict(lists=len(lists), prints=len(by_card), rarest=min(by_card.values()),
                            median=median(by_card.values()), banned=len(banned & by_card.keys()),
                            missing=sorted(c for c, (s, _) in catalog.items() if s == name and c not in by_card))
    return result


def compare(first, second):
    def keys(data):
        return {tuple(map(registration, pair)) for pair in data}
    a, b = keys(first), keys(second)
    return dict(first=len(a), second=len(b), shared=len(a & b), new=len(b-a),
                new_lists=[len({p[i] for p in b}-{p[i] for p in a}) for i in (0,1)])


def audit(archive, field):
    target = '.neural/span-a/lane0-workload.json'
    with tarfile.open(archive, mode='r|gz') as source:
        entry = next(m for m in source if m.name == target)
        require(entry.isfile() and 0 < entry.size < 160 << 20, 'Invalid registration file')
        raw = source.extractfile(entry).read()
    plan = curve_results.schedule(raw, 'span-a-0', span_plan, span_results.protocol())
    require(len(plan) == 240, 'Incomplete E542 schedule')
    dev = {key for arm in 'ab' for row in json.loads((field/(arm+'-hard.json')).read_bytes())['results']
           for key in row['lists']}
    require(len(dev) == 48, 'Incomplete development list coverage')
    catalog = json.loads(subprocess.check_output(['bun', '-e', """
        import { cards, cardLegality } from './catalog.ts'
        console.log(JSON.stringify(Object.fromEntries(Object.values(cards).map(c =>
          [c.id, [c.side, cardLegality(c,'standard') === 'banned']]))))
        """]))
    report = dict(registrations=span_plan.REGISTRATIONS, development_lists=len(dev),
                  prints=len(catalog), banned=sum(x[1] for x in catalog.values()))
    records = []
    for step in plan:
        pairs = step['pairs']
        require(len(ordinary_ids(pairs)) == 430 and len(pairs) == 432, 'Wrong schedule')
        records.extend(pairs)
    for name, formats in [('standard', {'standard'}), ('open', {'open'}), ('ordinary', {'standard', 'open'}),
                          ('all', {'standard', 'open', 'starter', 'boosted'})]:
        def select(batch):
            return [p for p in batch if p[0]['format'] in formats]
        first, later = select(records[:120*432]), select(records[120*432:])
        stats = count(first, catalog, dev)
        if name == 'all':
            require(len(first) == len(later) == 120*432, 'Unrecognized training format')
            require(not addresses({registration(d) for pair in later for d in pair}) & dev,
                    'Later training includes a measured development list')
            require(sum(stats[k]['prints'] for k in ('corp', 'runner')) == len(catalog)
                    and sum(stats[k]['banned'] for k in ('corp', 'runner')) == report['banned'],
                    'Missing prints in midpoint registrations')
        report[name] = dict(half=stats, comparison=compare(first, later))
    return report


if __name__ == '__main__':
    print(json.dumps(audit(Path(sys.argv[1]), Path(sys.argv[2]))))
