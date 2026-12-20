"""Export the exact regions typeset by localPrint.py for the stock HD zoom."""
import json
import sys
from collections import defaultdict
from pathlib import Path

from printAreas import corners, rules_area
from printHeaders import headers

here = Path(__file__).resolve().parent


def load(file):
    return json.loads((here / file).read_text())


def panel(card, key):
    rules = rules_area(card, key)
    # The inset corners keep the strength, trash and faction badges on
    # the original image. Subtract those rectangles with the even-odd rule.
    cutouts = []
    for x, y, right, bottom in corners(card, key):
        rect = (max(x, rules[0]), max(y, rules[1]),
                min(right, rules[2]), min(bottom, rules[3]))
        if rect[0] < rect[2] and rect[1] < rect[3]:
            cutouts.append(rect)
    boxes = (*headers(card, key).values(), rules, *cutouts)
    for x, y, right, bottom in boxes:
        if not (0 <= x < right <= 450 and 0 <= y < bottom <= 630):
            raise ValueError(key)
    return boxes


def generate():
    cards = {c['code']: c for c in load('cards.json')}
    corrected = set(load('earlierRules.json'))
    titles = load('printedTitles.json')
    groups = defaultdict(list)
    for code, faces in sorted(load('cardArt.json').items()):
        card = cards[code]
        if card['id'] in corrected:
            continue  # A corrected historical template already owns this code.
        for i in range(len(faces)):
            key = f'{code}/{i}' if i else code
            if any(key not in sheet for sheet in titles.values()):
                groups[panel(card, key)].append(key)
    return [[mask, ' '.join(codes)] for mask, codes in sorted(groups.items())]


if __name__ == '__main__':
    path = here.parent / 'server/printDetails/currentPanels.json'
    panels = '[\n  ' + ',\n  '.join(json.dumps(group) for group in generate()) + '\n]\n'
    if sys.argv[1:] == ['--check']:
        if path.read_text() != panels:
            raise SystemExit('Localized printing areas changed. Regenerate currentPanels.json.')
    elif sys.argv[1:]:
        raise SystemExit('Expected stockPanels.py [--check]')
    else:
        path.write_text(panels)
