"""Counterbalanced dual queue and partial receipt ordering."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import width_replicates as w


class WidthReplicates(unittest.TestCase):
    def test_width_is_only_change_within_seed(self):
        pins = {w.RIVAL: 'r', w.IMIT: 'i', 'bun': 'b'}
        jobs, lanes = w.design()
        self.assertEqual([j['name'] for j in jobs], lanes[0] + lanes[1])
        args = [w.arguments(j['args'][1:]) for j in jobs]
        self.assertEqual([a.scratch_width for a in args], [192, 256, 256, 192])
        self.assertEqual([a.training_seed for a in args], [173, 173, 179, 179])
        for a, b in (args[:2], args[2:]):
            self.assertEqual(a.deals, b.deals)
            self.assertEqual(a.lane, 'scratch')
            self.assertEqual((a.at, a.total, a.eval_every, a.block), (0, 32768, 32768, 2048))
            self.assertIsNone(a.from_run)
            self.assertIsNone(a.ready_ms)
            self.assertTrue(a.ordinary_beliefs and a.deterministic)
            left, right = [w.recipe(pins, arm.deals, arm.scratch_width) for arm in (a, b)]
            for arm, recipe in ((a, left), (b, right)):
                self.assertEqual(recipe['fixed']['config'].pop('width'), arm.scratch_width)
                self.assertEqual(recipe['fixed']['width_start']['seed'], arm.training_seed)
                self.assertEqual([s['past'] for s in recipe['steps'][:3]], [0, 0, 2048])
            self.assertEqual(left, right)

    def test_partial_lanes_are_prefixes_and_only_full_runs_count(self):
        with TemporaryDirectory() as tmp:
            log = Path(tmp) / 'controller.log'
            attempt = Path(tmp) / w.QUEUE / 'attempt-a'
            prefix = f'dual plan {w.QUEUE} {w.LAUNCH}\nattempt {attempt}\n'
            _, ((a, b), (c, d)) = w.design()

            def done(slot, name, blocks=16):
                return f'device {slot} {name} 1\n{name} completed 4 {blocks} {"a"*64} 2\n'

            log.write_text(prefix + done(1, c))
            hashes, pending = w.receipts(log, attempt, True)
            self.assertEqual(list(hashes), [c])
            self.assertEqual(pending, [a, b, d])
            with self.assertRaisesRegex(ValueError, 'Missing terminal'):
                w.receipts(log, attempt, False)
            for invalid in (done(0, b), done(1, d), done(0, c), done(1, c, 15), done(0, a) * 2):
                log.write_text(prefix + invalid)
                with self.assertRaises(ValueError):
                    w.receipts(log, attempt, True)
            log.write_text(prefix + done(1, c) + done(0, a) + done(0, b) + done(1, d))
            self.assertEqual(w.receipts(log, attempt, False)[1], [])


if __name__ == '__main__':
    unittest.main()
