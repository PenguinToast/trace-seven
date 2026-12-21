"""Block changed registrations and incomplete expanded self-play before PPO."""
from copy import deepcopy
import unittest

from catalog_rollout import verify, workload


class Audit(unittest.TestCase):
    def setUp(self):
        self.games = [dict(deal=i, winner='runner', steps=3, passes=1, digest=f'{i:064x}') for i in range(12)]
        self.traces = [[0, 1] for _ in self.games]

    def test_changed_registration(self):
        with self.assertRaisesRegex(ValueError, 'registrations'):
            workload(b'{"games":12}', 'e1182')

    def test_shorter_suite_cannot_replace_the_expanded_workload(self):
        with self.assertRaisesRegex(ValueError, 'Unverified'):
            verify(self.games, {'checked': self.games}, self.traces, vanilla=True)
        games = [dict(self.games[0], deal=i) for i in range(15)]
        verify(games, {'checked': games}, [[0, 1] for _ in games], vanilla=True)

    def test_disagreement_in_final_game(self):
        audit = deepcopy(self.games)
        verify(self.games, {'checked': audit}, self.traces)
        for change in (dict(digest='f'*64), dict(winner='corp'), dict(steps=4), dict(passes=0)):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, 'Unverified'):
                verify(self.games, {'checked': audit[:-1]+[dict(audit[-1], **change)]}, self.traces)

    def test_agreement_alone_cannot_authorize_incomplete_play(self):
        for change in (dict(winner=None), dict(deal=1), dict(steps=2)):
            games = self.games[:-1]+[dict(self.games[-1], **change)]
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, 'Unfinished'):
                verify(games, {'checked': games}, self.traces)
        with self.assertRaisesRegex(ValueError, 'Unverified'):
            verify(self.games[:-1], {'checked': self.games[:-1]}, self.traces[:-1])
