"""English rules and flavor panels in 450 × 630 pixels, with exclusive right and bottom edges."""

# Player and playtest team credits sit inside the panel on these printings.
above_credit = {
    '26092': 546, '33034': 561, '33038': 534, '33042': 549,
    '33051': 519, '33064': 534, '34021': 556, '34044': 266,
    '34070': 555, '34083': 541, '35077': 561, '36028': 290, '36040': 279,
}


def rules_area(card, key):
    kind = card['type']
    # Elevation introduced wider Runner identities and a lower agenda divider.
    recent = key[:2] >= '35'
    if kind == 'identity':
        if card['side'] == 'corp':
            return 17, 473, 433, 602 if key == '26120/1' else 601
        return (57, 458, 396, 587) if recent else (82, 455, 367, 601)
    if kind == 'ice':
        return 77, 75, 404, above_credit.get(key, 315)
    bottom = above_credit.get(key, 585)
    if card['side'] == 'runner':
        top = {'event': 419, 'hardware': 386, 'resource': 384, 'program': 388}[kind]
        return 35, top, 408, bottom
    top = 384 if card['faction'] == 'jinteki' else 383
    return 48, 389 if kind == 'agenda' and recent else top, 401, bottom


def corners(card, key):
    """Portions of the badges that extend into the panel, in card coordinates."""
    if card['type'] == 'program':
        return [(35, 558, 90, 585), (393, 388, 408, 394), (400, 394, 408, 398)]
    if card['type'] == 'identity' and card['side'] == 'runner' and key[:2] >= '35':
        return [(57, 580, 59, 587), (393, 580, 396, 587)]
    if card['trash'] is not None and key not in above_credit:
        return [(392, 561, 401, 568), (389, 568, 401, 585)]
    return []
