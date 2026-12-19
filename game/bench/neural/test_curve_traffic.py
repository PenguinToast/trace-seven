"""Recovery coverage and multipart accounting for the offline curve experiment."""
import unittest
from unittest.mock import patch

import curve_traffic as traffic


class FreezeTests(unittest.TestCase):
    def test_every_possible_interruption(self):
        self.assertEqual(traffic.retain(1), {'scratch.pt', 'lane0/0000.pt'})
        for count in range(1, 81):
            retained = traffic.retain(count)
            committed = [f'lane{j%2}/{j//2:04d}.pt' for j in range(count)]
            expected = {'scratch.pt', *committed[-2:], *committed[30:32]}
            self.assertEqual(retained, expected)
        for bad in (True, 0, 81, 2.5):
            with self.assertRaises(ValueError):
                traffic.retain(bad)

    @patch.object(traffic, 'PART_SIZE', 4)
    def test_prefix_parts_ignore_chunking_and_exclude_incomplete_tail(self):
        first, second = traffic.Parts(), traffic.Parts()
        for chunk in (b'abc', b'defghij'):
            first.write(chunk)
        second.write(b'abcdefghkl')
        self.assertEqual(first.parts, second.parts)
        self.assertEqual(len(first.parts), 2)
        self.assertEqual(first.size, 10)
        first.write(b'kl')
        second.write(b'kl')
        self.assertNotEqual(first.parts, second.parts)

    @patch.object(traffic, 'PART_SIZE', 4)
    def test_reconcile_copy_and_uploaded_ranges(self):
        items = [dict(step=1, size=9), dict(step=2, size=16)]
        rows = ['ranges test 1 1 2 3 123', 'copied test 2 2 ranges within R2 129',
                'ranges test 2 4 3 135']
        def measure(lines):
            return traffic.traffic('test', items, [s.split() for s in lines])
        self.assertEqual(measure(rows), 17)
        for altered in (rows[:-1], rows+rows[-1:], rows[1:], rows+rows[1:2],
                        rows[:1]+['copied test 2 3 ranges within R2 129', 'ranges test 2 4 135']):
            with self.assertRaises(ValueError):
                measure(altered)


if __name__ == '__main__':
    unittest.main()
