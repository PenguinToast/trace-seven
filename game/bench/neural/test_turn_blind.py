"""The later-click control uses the original candidates and no action values."""
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from turn_blind import Blind, Player, plans, schedule, uniform, validate


class BlindTest(unittest.TestCase):
    def setUp(self):
        config = schedule('a', 0)
        self.job = config['jobs'][0]
        self.config = dict(config, jobs=[self.job])
        self.initial = dict(round=0, moves=[4, 3], chosen=4, values=[.1, -.1], searched=True,
                            clicks=4, prefix='a', kinds=['x', 'y'])
        self.later = dict(round=1, moves=[2, 5], clicks=3, prefix='b', kinds=['a', 'b'])
        self.bit = uniform(self.config['seed'], self.job, 1)

    def test_no_second_query_or_policy_draw(self):
        player = Blind(SimpleNamespace(width=2), self.config, 'adaptive', [self.initial])
        player.pending[0] = self.later
        chosen = self.later['moves'][self.bit]
        with patch.object(Player, 'respond', return_value=[self.later['moves']]):
            self.assertEqual(player.respond([dict(branch='live', i=0, round=1)]), [chosen])
        self.assertFalse(player.pending)
        self.assertFalse(player.streams)
        self.assertFalse(self.later['searched'])
        self.assertNotIn('values', self.later)
        with self.assertRaisesRegex(ValueError, 'later'):
            uniform(self.config['seed'], self.job, 0)

    def test_different_forecast_at_identical_first_click_is_not_a_control(self):
        later = dict(self.later, searched=False, chosen=self.later['moves'][self.bit])
        game = dict(winner='runner', kind='terminal', digest='end', steps=17,
                    roots=[self.initial, later])
        data = [dict(self.job, first=game, adaptive=game)]
        self.assertEqual(plans(data, self.config), [self.initial])
        validate(self.config, data, [game])
        bad = dict(self.initial, values=[.2, .1])
        with self.assertRaisesRegex(ValueError, 'first'):
            validate(self.config, data, [dict(game, roots=[bad, later])])
        for change in (dict(values=[1., 0.]), dict(chosen=self.later['moves'][1-self.bit])):
            with self.assertRaisesRegex(ValueError, 'coin'):
                validate(self.config, data, [dict(game, roots=[self.initial, dict(later, **change)])])
