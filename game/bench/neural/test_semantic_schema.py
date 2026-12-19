"""Compatibility applies only to the two observed compact-6/9 pass profiles."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import same_compact_inputs


class SemanticSchema(unittest.TestCase):
    def test_compact_replay_does_not_authorize_other_profiles_or_actors(self):
        old = dict(version=2, dimensions=dict(state=48, board=32, actions=36), cardIds=['a', 'b'],
                   encoder='8b54ae9ce53962cfb51b0ee516d616d0a778ddba83d5979373394894b54327a9')
        updated = dict(old, encoder='a00f4fce899a9c4e336bfe57ac31a0ac1f0113bb19271949da79613b5275ff9e')
        self.assertFalse(same_compact_inputs(old, updated))
        for profile in ('manual-compact-6-pass', 'manual-compact-9-pass'):
            prior, current = dict(old, profile=profile), dict(updated, profile=profile)
            self.assertTrue(same_compact_inputs(prior, current))
            self.assertFalse(same_compact_inputs(current, prior))
            for change in (dict(profile='manual-compact-8-pass'), dict(profile='manual-compact-9'),
                           dict(version=1), dict(encoder='newer'), dict(cardIds=['b', 'a']),
                           dict(dimensions=dict(state=48, board=32, actions=37))):
                self.assertFalse(same_compact_inputs(prior, dict(current, **change)))
            self.assertFalse(same_compact_inputs(dict(prior, encoder='older'), current))
        for profile in ('manual-compact-8-pass', 'manual-compact-6', 'manual-compact-9'):
            self.assertFalse(same_compact_inputs(dict(old, profile=profile), dict(updated, profile=profile)))
