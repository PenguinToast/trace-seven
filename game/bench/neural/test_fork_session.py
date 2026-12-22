"""Adversarial checks on real sealed E1363 games, no policy inference."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fork_session import Session, exchange, receipts
from fork_session_bench import fixture, prefix


class Replay(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        root = Path('.neural/verify-e1401')
        cls.work = root/'work.json'
        if not cls.work.is_file():
            raise unittest.SkipTest('Needs the E1363 transcript fixture in .neural/verify-e1401')
        cuts = json.loads((root/'cuts.json').read_bytes())
        fixture(cls.work, cuts)
        cls.sample = min((c for c in cuts if c['end'] == 'bootstrap' and len(c['choices']) > c['root']+2),
                         key=lambda c: c['steps'])
        cls.terminal = next(c for c in cuts if c['end'] == 'runner')

    def test_dispute_replacement_and_rotation(self):
        a, b = sorted([self.sample, self.terminal], key=lambda c: c['deal'])
        batch = [a, b]
        wrong = [dict(a, digest='0'*64), dict(b, end='retired')]
        with Session(3) as worker:
            worker.begin(self.work, list(map(prefix, batch)), report=True)
            self.assertEqual(worker.finish(wrong), {a['deal']: a['steps']})
            before = worker.processes
            for _ in range(8):
                worker.begin(self.work, list(map(prefix, batch)))
                self.assertEqual(worker.finish(batch), {})
            self.assertTrue(all(p.poll() == 0 for p in before))
            self.assertIsNot(before, worker.processes)
            self.assertEqual(worker.generation, 1)

    def test_changed_schedule(self):
        a = self.sample
        with self.assertRaisesRegex(ValueError, 'coverage'), Session(1) as worker:
            worker.begin(self.work, [prefix(a)])
            worker.finish([])

    def test_unsealed(self):
        with self.assertRaisesRegex(RuntimeError, 'Unverified'), Session(1) as worker:
            worker.begin(self.work, [prefix(self.sample)])
            worker.ready()

    def test_reject_corruption(self):
        c = self.sample
        opening = prefix(c)
        altered = deepcopy(c)
        altered['choices'][c['root']] += 1
        malformed = deepcopy(c)
        malformed['choices'][c['root']+1] = 32767
        malformed['choices'][-1] = -1
        for name, packet, cut, report in [
            ('untrusted opening', dict(opening, opening='0'*64), c, True),
            ('different move', opening, altered, True),
            ('malformed ordinal after disagreement', opening, malformed, True),
            ('wrong strict receipt', opening, dict(c, digest='0'*64), False),
            ('retired replacement', opening, dict(c, end='retired'), False),
        ]:
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'Incomplete session'), Session(1) as s:
                s.begin(self.work, [packet], report=report)
                s.finish([cut])

    def test_bad_reply(self):
        c = self.sample
        for reply in [[], [None], [dict(deal=c['deal'], mismatch=True, step=c['root'])],
                      [dict(deal=c['deal']+1, mismatch=True, step=c['steps'])]]:
            with self.assertRaises(ValueError):
                receipts([c], reply, True)
        frame = b'{"generation":1,"op":"finish","result":[]}\n'
        for generation, op in [(2, 'finish'), (1, 'begin')]:
            with self.assertRaisesRegex(ValueError, 'Stale'):
                exchange(SimpleNamespace(stdin=BytesIO(), stdout=BytesIO(frame)), dict(generation=generation, op=op))


if __name__ == '__main__':
    unittest.main()
