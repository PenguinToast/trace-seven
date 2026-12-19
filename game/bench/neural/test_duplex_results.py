"""Unique games, not summed simultaneous rates, determine E348 throughput."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from duplex_results import pooled


class RateTests(unittest.TestCase):
    def test_shape_and_independence(self):
        devices = []
        for slot in (0, 1):
            devices.append(dict(initial='base', seeds=(2*slot, 2*slot+1),
                                endpoints={i: str((i, slot)) for i in (0, 1)},
                                openings={i: dict.fromkeys(('rollout', 'actions', 'behavior'), (slot, i))
                                          for i in (0, 1)},
                                training={i: dict(decisions=1000) for i in (0, 1)},
                                totals=dict(games=3456, seconds=100+200*slot)))
        stats = pooled(devices)
        self.assertEqual(stats['gpu_seconds'], 400)
        self.assertEqual(stats['decisions_per_gpu_second'], 10)
        self.assertEqual(stats['games_per_gpu_hour'], 62208)
        for key in ('initial', 'seeds', 'endpoints', 'openings'):
            copies = deepcopy(devices)
            copies[1][key] = 'other' if key == 'initial' else copies[0][key]
            with self.assertRaises(ValueError):
                pooled(copies)
