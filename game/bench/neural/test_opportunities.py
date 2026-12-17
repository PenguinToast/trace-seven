from array import array
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from opportunities import Opportunities, opportunity_stats


SPEC = dict(version=2, dimensions=dict(state=48, board=32, actions=36),
            cardIds=['anthill_excavation_contract', 'above_the_law', 'azef_protocol'])


def menu(side, choice, *actions):
    # Two board rows, then legal actions and two private targets.
    row = array('h', [0]) * (4 + 48 + 2 * 32 + len(actions) * 36 + 2)
    row[0], row[1], row[2], row[4] = 2, len(actions), choice, side
    for i, (card, kind) in enumerate(actions):
        at = 4 + 48 + 2 * 32 + 36 * i
        row[at], row[at+1] = card, kind
    return row


class OpportunitiesTest(unittest.TestCase):
    def test_only_explicit_moves_with_visible_information(self):
        scan = Opportunities(SPEC)
        # Asset play/advance, unknown advance, generic advance picker and
        # Runner access ability are not explicit agenda moves.
        row = menu(0, 0, (1, 4), (1, 5), (0, 5), (2, 91))
        self.assertEqual(scan.observe(row), {})
        self.assertEqual(scan.observe(menu(1, 0, (2, 115), (2, 114))), {})
        row = menu(0, 1, (2, 4), (3, 4), (2, 4), (2, 5), (3, 6))
        before = row[:]
        self.assertEqual(scan.observe(row), dict(play_agenda=True, advance_agenda=False, score=False))
        self.assertEqual(row, before)
        row[3], row[-2], row[-1] = -1, 2, 6
        self.assertEqual(scan.observe(row), dict(play_agenda=True, advance_agenda=False, score=False))
        self.assertEqual(scan.observe(row, choice=3), dict(play_agenda=False, advance_agenda=True, score=False))
        row[2] = -1
        with self.assertRaises(ValueError):
            scan.observe(row)

    def test_count_prompts_and_seats_separately_and_exclude_practice_and_opponents(self):
        jobs = [dict(index=72, corp='net', runner='net'), dict(index=73, corp='net', runner='past'),
                dict(index=74, practice=True, corp='net', runner='net')]
        corp = SimpleNamespace(rows=[menu(0, 0, (2, 4), (2, 4), (2, 5)),
                                     menu(0, 1, (2, 4), (2, 5)), menu(0, 0, (2, 6), (0, 22))])
        runner = SimpleNamespace(rows=[menu(1, 0, (0, 112)), menu(1, 1, (0, 112), (0, 114))])
        games = [(0, corp), (0, runner), (1, SimpleNamespace(rows=[menu(0, 0, (1, 4))])),
                 (1, runner), (2, corp), (2, runner)]
        stats = opportunity_stats(games, jobs, SPEC)
        self.assertEqual(stats['corp']['seats'], 2)
        self.assertEqual(stats['runner']['seats'], 1)
        once = dict(offered=1, chosen=1, seats_offered=1, seats_chosen=1)
        for event in ('play_agenda', 'advance_agenda'):
            self.assertEqual(stats['corp'][event]['voluntary'], dict(once, offered=2))
        self.assertEqual(stats['corp']['score']['total'], once)
        self.assertEqual(stats['runner']['steal']['forced'], once)
        self.assertEqual(stats['runner']['steal']['voluntary'], dict(once, chosen=0, seats_chosen=0))
        self.assertEqual(stats['runner']['steal']['total'], dict(once, offered=2))


if __name__ == '__main__':
    unittest.main()
