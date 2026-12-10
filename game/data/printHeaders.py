"""Editable header rectangles on the 450 × 630 English card faces."""


def headers(card, key):
    kind = card['type']
    modern = card['set'] in ('elevation', 'vantage_point')
    if kind == 'identity':
        if card['side'] == 'runner':
            return {
                'title': (19, 13, 362, 39) if modern else (113, 25, 368, 54),
                'subtitle': (19, 50, 226, 69) if modern else (138, 61, 333, 78),
                'type': (54, 422, 390, 446) if modern else (80, 421, 370, 446),
            }
        if modern:
            # The Méliès U backs have a server badge beside the faction emblem.
            end = 292 if key.startswith('36036/') else 354
            return {'title': (20, 14, end, 39), 'subtitle': (20, 50, 282, 69),
                    'type': (98, 436, 352, 459)}
        end = 320 if card['set'] == 'parhelion' else 368
        subtitle = (34, 56, 263, 73)
        if key == '33057':
            subtitle = (34, 57, 251, 74)
        if key == '34039':
            subtitle = (34, 55, 263, 72)
        return {'title': (74, 19, end, 45), 'subtitle': subtitle,
                'type': (96, 437, 352, 459) if key.startswith('33') else (96, 436, 352, 457)}

    shift = 6 if modern else 0
    title = {
        'agenda': (17, 23 + shift, 339, 51 + shift),
        'asset': (141, 26, 447, 53),
        'event': (120, 23, 417, 51),
        'hardware': (140, 32, 447, 58),
        'ice': (95, 18, 445, 47),
        'operation': (127, 28, 447, 55),
        'program': (126, 33, 388, 59),
        'resource': (128, 22, 447, 49),
        'upgrade': (131, 31, 447, 58),
    }
    types = {
        'agenda': (51, 347 + shift, 393, 371 + shift),
        'event': (38, 380, 406, 406),
        'hardware': (38, 349, 403, 373),
        'ice': (19, 99, 47, 444),
        'program': (38, 349, 377, 373),
        'resource': (38, 349, 403, 373),
    }
    return {'title': title[kind], 'type': types.get(kind, (51, 347, 402, 371))}
