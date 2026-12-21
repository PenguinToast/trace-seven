"""E1042. Compare physical and title variety, then qualify a paired training field.

Run context_registration.py from the operator game directory with pinned Bun
on PATH. No games are scheduled. Use only the published training packages,
the private E859 expander and the training sampler. No outcome inputs.
"""
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cache_registration as cache
import credit_live_registration as credit
from test_verified_referee import unpack
from verified_referee import BASE, digest, read, require


START, ROUNDS = 2152, 40
TABLE = BASE+'bench/rust/range.json'
LABELS = ('context-a-0', 'context-b-0')
PINS = {'control': '29fe7e65de069bfcfbdc0c1b778fc2d316bcc0428e3bbe33b74d2a4717a497c9',
        'context': '24c8bf0c72fd2d42cd3b5f3de6268be1599408cb63ab86f5fac8101ef18ace26'}


FIELDS = {
    'control': (
        '2f068ed0d30a31dadc3227ee9b8bbebead2a97ee3967cc33b5d2c0bb74904e5d',
        '219073380c6490ecfa12e769e12a321afa60446a277b003c78c0e1c08014c869',
        '8b3ce998ae13bd70ba256c3ec084d126d4a8071aa4035dc73372e9ab491f83e4',
        '0e0833a3eea61330c6078a414e673c33ac549fbbda1785bb54ba73511bdb7c1b'),
    'context': (
        '978e707d8abda8a3bfe07d31fdd5d3a9a0ca676b9806c1646db6ca0c5b1591f5',
        '23c5e65d56e611fcc84646379dd220120e781809221a0a54f7eba28a02cdc199',
        'cda28bffe6820dbfc5b986ca2d72e5170f2565c7e21364839065cd812d86ac20',
        'f982b2c45779887f94629d8dd1162bbf22028fd9e74580776fdde9377031eb53'),
}


def training(name, pin):
    path = Path('.neural')/name/'inputs.tar.gz'
    require(path.resolve(strict=True) == path.absolute() and path.is_file(), 'Unsafe training archive')
    with tarfile.open(path, 'r|gz') as stream:
        for item in stream:
            if item.name != TABLE:
                continue
            require(item.isfile() and 0 < item.size < 16 << 20, 'Invalid registration source')
            raw = stream.extractfile(item).read()
            require(digest(raw) == pin, 'Changed registration source')
            return json.loads(raw)
    raise ValueError('No training table')


def keys(deck):
    return deck['identity'], tuple(sorted(deck['cards'].items()))


def titles(deck):
    return deck['identity'], tuple(sorted(deck['cards']))


def records(doc, rounds):
    decks, rows = doc['decks'], doc['registrations']
    require(len(rows) == rounds and all(len(row) == 432 for row in rows)
            and all(type(j) is int and 0 <= j < len(decks) for row in rows for pair in row for j in pair),
            'Incomplete or unindexed schedule')
    return [[(decks[i], decks[j]) for i, j in row] for row in rows]


def compare(first, second):
    """Ignore names, key order and repeated lessons. Count both occurrences and distinct pairings."""
    def field(doc):
        pool = doc['decks']
        indexed = [(keys(d), titles(d)) for d in pool]
        return [[(indexed[a], indexed[b]) for a,b in r[:430]] for r in doc['registrations']]

    a, b = field(first), field(second)
    require(len(a) == len(b) == 240 and all(len(r) == 430 for r in a+b), 'Incomplete archive')
    results = {}
    for label, lo, hi in [('standard', 0, 161), ('open', 161, 430), ('all', 0, 430)]:
        old, new = ([p for row in group for p in row[lo:hi]] for group in (a, b))
        seen = {(x[0], y[0]) for x,y in old}
        pairs = {(x[0], y[0]) for x,y in new}
        existing = {(x[1], y[1]) for x,y in old}
        fresh = [(x[1], y[1]) for x,y in new if (x[1], y[1]) not in existing]
        sides = []
        for i in range(2):
            left = {p[i][1] for p in old}
            right = {p[i][1] for p in new}
            sides.append(dict(before=len(left), after=len(right), new=len(right-left)))
        results[label] = dict(occurrences=len(new), new_physical=len(pairs-seen), sides=sides,
                              fresh_title_pairs=len(set(fresh)), fresh_occurrences=len(fresh))
    return results


def build(arm):
    require(START == cache.START+cache.ROUNDS and arm in PINS, 'Wrong field')
    file = 'runner_context.ts' if arm == 'context' else 'diverse_rotation.ts'
    raw = subprocess.check_output(['bun', '--no-env-file', '--no-install', HERE/'offline'/file,
                                   '--start', str(START), '--count', str(ROUNDS)])
    require(raw.endswith(b'\n') and digest(raw[:-1]) == PINS[arm], 'Changed E1042 slice')
    return raw


def verify(pairs, control, catalog, excluded):
    """Independently check the intervention in physical slot order."""
    played, novel = set(), Counter()
    changes = Counter()
    for left, right in zip(control, pairs, strict=True):
        counts = Counter()
        printed = set()
        reverse = Counter()
        local = set()
        for i, ((c, old), (opponent, new)) in enumerate(zip(left, right, strict=True)):
            require(c == opponent and old['side'] == new['side'] == 'runner' and c['side'] == 'corp'
                    and {k:v for k,v in new.items() if k != 'cards'} ==
                        {k:v for k,v in old.items() if k != 'cards'}, 'Changed registration metadata')
            if i == 430:
                require(catalog.keys()-printed == {'the_catalyst_convention_breaker',
                                                   'the_syndicate_profit_over_principle'},
                        'Changed 611-print ordinary field')
            for d in (c, new):
                printed.update((d['identity'], *d['cards']))
            if i >= 430:
                require(old == new, 'Changed lesson')
                continue
            game = (keys(c), keys(new))
            require(game not in played, 'Repeated physical matchup')
            played.add(game)
            fmt, faction = new['format'], catalog[new['identity']]['faction']
            require(fmt == c['format'] == ('standard' if i < 161 else 'open'), 'Changed format')
            changed = False
            for (x, n), (y, m) in zip(old['cards'].items(), new['cards'].items(), strict=True):
                require(n == m > 0, 'Changed stack size')
                if x == y:
                    continue
                a, b = catalog[x], catalog[y]
                require(not changed and x not in new['cards'] and y not in old['cards']
                        and all(a[k] == b[k] for k in ('type', 'faction', 'influence', 'cost', 'memory', 'unique'))
                        and all('icebreaker' not in t['subtypes'] for t in (a,b)), 'Unmatched title exchange')
                changed = True
                counts[fmt, faction, x] -= n
                counts[fmt, faction, y] += m
                reverse[fmt, faction, n, x, y] += 1
            if changed:
                key = titles(new)
                require(key not in excluded and key not in local, 'Reused title set within a round or stock')
                local.add(key)
                novel[key] += 1
                changes[fmt] += 1
        require(all(n == reverse[f,s,k,y,x] for (f,s,k,x,y),n in reverse.items())
                and not any(counts.values()) and printed == catalog.keys(), 'Changed marginal or print coverage')
    return dict(physical=len(played), changes=dict(changes), new=len(novel), peak=max(novel.values()))


def expand(folder, raw, rows):
    """Compare the deployed Bun schedule generator and an independent Python expansion."""
    with (folder/TABLE).open('wb') as dest:
        dest.write(raw)
    result = {}
    for label in LABELS:
        output = subprocess.check_output(['bun', '--no-env-file', '--no-install',
            folder/BASE/'bench/rust/policy_probe.ts', '--seed', label, '--rounds', str(ROUNDS),
            '--shards', '1', '--shard', '0'])
        parsed = json.loads(output)['rounds']
        require(len(parsed) == ROUNDS and all(row['seed'] == f'{label}/{i}/0'
                and row['games'] == 432 and row['parallel'] == 128
                and row['pairs'] == [list(pair) for pair in rows[i]] for i,row in enumerate(parsed)),
                'Wrong physical or chance schedule')
        result[label] = [len(output), digest(output)]
    return dict(table=digest(raw), registrations=digest(json.dumps(rows, separators=(',', ':')).encode()),
                workloads=result)


def main():
    first = training('cloud-credit-e991', credit.TABLE)
    second = training('cloud-cache-e1027', cache.TABLE)
    print(json.dumps(compare(first, second)), flush=True)
    excluded = {titles(d) for doc in (first, second) for d in doc['decks'] if d['side'] == 'runner'}
    raw = {arm:build(arm) for arm in PINS}
    rows = {k:records(json.loads(v), ROUNDS) for k,v in raw.items()}
    with TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()/'overlay'
        folder.mkdir()
        unpack(Path('.neural/cloud-relay-e859').absolute(), folder)
        cards = {c['id']: c for c in json.loads(read(folder/BASE/'data/cards.json'))}
        require(len(cards) == 613, 'Unexpected print pool')
        print(json.dumps(verify(rows['context'], rows['control'], cards, excluded)), flush=True)
        for arm in PINS:
            result = expand(folder, raw[arm], rows[arm])
            table, registrations, *workloads = FIELDS[arm]
            require(result == dict(table=table, registrations=registrations,
                        workloads={label: [16597124, pin] for label, pin in zip(LABELS, workloads, strict=True)}),
                    'Changed physical or chance expansion')
            print(arm, json.dumps(result), flush=True)


if __name__ == '__main__':
    main()
