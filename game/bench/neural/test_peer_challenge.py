import gzip
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peer_challenge as probe


class Challenge(unittest.TestCase):
    def test_only_learner_seats_from_assigned_deals_count(self):
        roles = probe.rotation(432, 743, 0)
        rows = [dict(deal=i, winner='runner' if role == 'corp' else 'corp')
                for i, role in enumerate(roles)]
        self.assertEqual(probe.wins(rows, 0), (54, 54))
        rows[0]['deal'] = 1
        with self.assertRaises(ValueError):
            probe.wins(rows, 0)

    def test_difficulty_and_matching(self):
        q = probe.draw([10, 54, 54, 54], 54)
        self.assertAlmostEqual(sum(q), 1)
        self.assertGreater(q[0], q[1])
        self.assertEqual(probe.draw([0]*4, 0), [.25]*4)
        block = [(i, [54 if i else 10, 21], [54 if i else 10, 21]) for i in range(4)]
        raw, paired = probe.contrast(block, 0, q)
        self.assertGreater(raw, 0)
        self.assertEqual(paired, 0)
        block[0][2][0] = 54
        self.assertAlmostEqual(probe.contrast(block, 0, q)[1], raw)
        self.assertAlmostEqual(probe.contrast(block, 1, q)[0], 0)
        with self.assertRaises(ValueError):
            probe.contrast(block[:-1]+[block[0]], 1, q)

    def test_concentration_splits_ties_without_losing_coverage(self):
        earlier = [[(i%4, [20 if i%2 else 40, 21], [0, 0]) for i in range(20)]]
        self.assertEqual(probe.weights(earlier, 0, concentrated=True), [.125, .375, .125, .375])
        self.assertEqual(probe.weights(earlier, 1, concentrated=True), [.25]*4)

    def test_no_lookahead_or_held_seed_influence(self):
        rows = [[(i%4, [27, 27], [27, 27]) for i in range(40)] for _ in range(4)]
        rows[0][0][1][0] = 0
        rows[0][-1][1][0] = 54
        local = probe.screen(rows, 0, False)
        self.assertGreater(local['weights'][0][0], .25)
        self.assertEqual(probe.screen(rows, 0, True)['weights'][0], [.25]*4)
        rows[0][-1][1][0] = 0
        self.assertEqual(local['weights'], probe.screen(rows, 0, False)['weights'])
        self.assertNotEqual(local['raw'], probe.screen(rows, 0, False)['raw'])

    def test_reject_changed_training_bytes_before_parsing(self):
        with tempfile.TemporaryDirectory() as folder:
            f = Path(folder).resolve()/'bad.tar.gz'
            f.write_bytes(gzip.compress(b'not an archive'))
            with self.assertRaisesRegex(ValueError, 'Changed E541'):
                probe.read_training(f, 'peer-a', '0'*64)


if __name__ == '__main__':
    unittest.main()
