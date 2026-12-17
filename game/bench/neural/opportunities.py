"""Post-game counts of explicit agenda moves in recorded legal menus."""

from functools import cache
import json
from pathlib import Path


@cache
def _agendas():
    path = Path(__file__).resolve().parents[2] / 'data' / 'cards.json'
    return {c['id'] for c in json.loads(path.read_text(encoding='utf8')) if c['type'] == 'agenda'}


class Opportunities:
    """Read the projected action table only. No reward or private targets."""

    def __init__(self, spec):
        if spec['version'] not in (1, 2):
            raise ValueError('Check action kinds for the new encoder')
        self.dims = spec['dimensions']
        self.agendas = {i for i, key in enumerate(spec['cardIds'], 1) if key in _agendas()}

    def observe(self, row, choice=None):
        """Map each offered move to whether it was selected, once per prompt.

        Use the recorded choice by default or pass a replay policy's index.
        Selecting a move does not guarantee its resolution. Card effects and
        generic target pickers have no unambiguous action kind and are omitted.
        """
        choice = int(row[2]) if choice is None else int(choice)
        if not 0 <= choice < int(row[1]):
            raise ValueError('Expected a selected action')
        return {move: choice in indices for move, indices in self.positions(row).items()}

    def positions(self, row):
        """Group legal indices so probabilities sum over equivalent options."""
        n, count = int(row[0]), int(row[1])
        start = 4 + self.dims['state'] + n * self.dims['board']
        stride = self.dims['actions']
        runner = bool(row[4])
        offered = {}
        # encode.ts and encode2.ts start each action with [print, kind].
        # Only basic play and advance also need a known printed card type.
        for i, at in enumerate(range(start, start + count * stride, stride)):
            kind = int(row[at + 1])
            if runner and kind == 112:
                move = 'steal'
            elif not runner and kind == 6:
                move = 'score'
            elif not runner and kind in (4, 5) and int(row[at]) in self.agendas:
                move = 'play_agenda' if kind == 4 else 'advance_agenda'
            else:
                continue
            offered.setdefault(move, []).append(i)
        return offered


def opportunity_stats(indexed, jobs, spec):
    """Count ordinary learner prompts and distinct completed seats per move.

    A forced menu has one legal action. A voluntary menu has alternatives,
    including possible replacements for the usual mandatory free steal.
    """
    scan = Opportunities(spec)
    stats = {}
    for side, moves in [('corp', ('play_agenda', 'advance_agenda', 'score')), ('runner', ('steal',))]:
        stats[side] = dict(seats=0)
        for move in moves:
            stats[side][move] = {split: dict(offered=0, chosen=0, seats_offered=0, seats_chosen=0)
                                 for split in ('forced', 'voluntary', 'total')}
    for i, seq in indexed:
        side = ('corp', 'runner')[int(seq.rows[0][4])]
        if jobs[i].get('practice') or jobs[i][side] != 'net':
            continue
        seat = stats[side]
        seat['seats'] += 1
        seen = set()
        for row in seq.rows:
            for move, chosen in scan.observe(row).items():
                for split in ('forced' if row[1] == 1 else 'voluntary', 'total'):
                    counts = seat[move][split]
                    counts['offered'] += 1
                    counts['chosen'] += chosen
                    seen.add((move, split, 'seats_offered'))
                    if chosen:
                        seen.add((move, split, 'seats_chosen'))
        for move, split, field in seen:
            seat[move][split][field] += 1
    return stats
