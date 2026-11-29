"""Join the outcome indexes, browser checks and routing samples by catalog ID."""
import csv
import json
import sys
from collections import Counter, defaultdict


def rows(filename):
    with open(filename) as source:
        yield from csv.DictReader(source)


def tested(part):
    result = Counter()
    for row in rows(f'bench/{part}-outcomes.csv'):
        if row['status'] != 'asserted' or not row['test']:
            raise ValueError(f"Missing witness for {row['id']}/{row['handler']}")
        result[row['id']] += 1
    return result


browser_file, *route_files = sys.argv[1:]
browser = defaultdict(dict)
for row in rows(browser_file):
    browser[row['card']][row['width']] = (row['path'], row['follow'])

routes = defaultdict(set)
for path in route_files:
    for row in rows(path):
        if row['card'] and row['source']:
            routes[row['card']].add(row['route'] if row['source'] == 'action' else 'focus')

effects, modifiers = tested('handler'), tested('modifier')
deck_only = {'ampere_cybernetics_for_anyone', 'nova_initiumia_catalyst_impetus',
             'the_catalyst_convention_breaker', 'the_syndicate_profit_over_principle'}
with open('data/cards.json') as source:
    cards = json.load(source)
pool = {c['id'] for c in cards}
if pool != browser.keys() or pool != effects.keys() | modifiers.keys() | deck_only or not routes:
    raise ValueError('Incomplete browser, outcome or routing data')

report = csv.writer(sys.stdout, lineterminator='\n')
report.writerow(['id', 'set', 'type', 'effects', 'modifiers', 'deck_only', 'faces',
                 'desktop_and_touch', 'follow_up', 'sampled_routes'])
for card in cards:
    key = card['id']
    desktop = browser[key]['1440']
    if desktop != browser[key]['390']:
        raise ValueError(f'Different routes on desktop and touch for {key}')
    report.writerow([key, card['set'], card['type'], effects[key], modifiers[key],
                     int(key in deck_only), 1 + len(card['faces']), *desktop, ' '.join(sorted(routes[key]))])
