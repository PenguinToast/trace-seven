"""Independent stream assignments must survive the switch from paired deals."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stream_rule as rule


class StreamAssignment(unittest.TestCase):
    def test_only_the_optimizer_and_chance_streams_change_within_a_pair(self):
        seeds, draws = set(), set()
        for name, pair in rule.SEEDS.items():
            rows = []
            for slot, seed in enumerate(pair):
                workload = rule.WORKLOADS[f'{name}-{slot}']
                row = rule.assignment(seed, f'lane{slot}', workload)
                self.assertEqual(row['parent'], rule.PARENTS[name])
                self.assertIs(row['shared'], True)
                seeds.add(row.pop('seed'))
                draws.add(row.pop('workload'))
                rows.append(row)
                with self.assertRaises(ValueError):
                    rule.assignment(seed, f'lane{1-slot}', workload)
            self.assertEqual(*rows)
        self.assertEqual((len(seeds), len(draws)), (4, 4))

    def test_swapped_corrupted_and_repeated_workloads_are_rejected(self):
        pair = (b'first schedule', b'second schedule')
        pins = {f'stream-a-{slot}': sha256(data).hexdigest() for slot, data in enumerate(pair)}
        with patch.dict(rule.WORKLOADS, pins):
            for slot in range(2):
                lane = f'lane{slot}'
                own, peer = pair[slot], pair[1-slot]
                rule.check_workloads('stream-a', lane, own, peer, False)
                for raw, sibling in ((own, own), (peer, own), (own, peer+b'!'), (own+b'!', peer)):
                    with self.assertRaises(ValueError):
                        rule.check_workloads('stream-a', lane, raw, sibling, False)
                with self.assertRaises(ValueError):
                    rule.check_workloads('stream-a', lane, own, own, True)


if __name__ == '__main__':
    unittest.main()
