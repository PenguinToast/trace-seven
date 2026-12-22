"""The one capped rollout cannot change experiments, evaluation or deck order."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_retry as retry


class InterruptedRollout(unittest.TestCase):
    def test_draws_change_for_two_seats_of_one_deal_only(self):
        keys = [(i, s) for i in range(102) for s in ('corp', 'runner')]
        streams = retry.game.batch.streams
        with patch.object(retry.game.batch, 'collect',
                          side_effect=lambda **kw: streams(keys, **kw)) as collector:
            for i in range(2, 8):
                label = retry.wide.label(i)
                original = streams(keys, label, None)
                repeated = retry.collect(label=label, retry=None)
                changed = {k for k in keys if original[k].getstate() != repeated[k].getstate()}
                self.assertEqual(changed, {(30, 'corp'), (30, 'runner')} if i == 2 else set())
            for name, value in [('catalog-rivals-e1467-2', None), (retry.wide.label(1), None),
                                (retry.wide.label(2), 30)]:
                with self.assertRaises(ValueError):
                    retry.collect(label=name, retry=value)
            self.assertEqual(collector.call_count, 6)

    def test_ancestry_and_recovery_are_disjoint_after_interruption(self):
        for i in range(8):
            self.assertEqual(retry.folder(i) == retry.wide.folder(i), i < 2)
            self.assertEqual(retry.folder(i).parent, Path('.neural'))
            self.assertNotEqual(retry.folder(i), retry.score.classic.folder(i))
        self.assertIs(retry.recover.__globals__['folder'], retry.folder)
        self.assertIs(retry.train.__globals__['folder'], retry.folder)
        args = (2, [{'seed': f'{retry.wide.label(2)}/{i}'} for i in range(102)],
                retry.PARENT, 1403098, retry.wide.prior.RESERVED)
        base = retry.wide.record(*args, {'a': 1})
        with patch.object(retry, 'evidence', return_value=base):
            config = retry.record(*args, {'a': 1, 'retry_adapter': 'pin'})
            self.assertEqual(config['retry'], 30)
            self.assertEqual(config['cap_log'], retry.FAILURE)
            with self.assertRaises(ValueError):
                retry.record(*args, {'a': 2, 'retry_adapter': 'pin'})
            with self.assertRaises(ValueError):
                retry.record(2, args[1][::-1], *args[2:], {'a': 1, 'retry_adapter': 'pin'})
