from hashlib import sha256
from io import BytesIO
from pathlib import Path
import struct
import sys
import tempfile
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve_replay import check_frames, _receipt


def frame(i, mark):
    # A compact board row, two legal options and a hidden prior target.
    size = 52+33+2*36
    data = struct.pack('<6h', 1, 2, -1, 0, i % 2, mark)+bytes(2*size-14)+b'\xff\xff'
    return struct.pack('<II', i, size)+data


def batch(choices, done=()):
    data = b''.join(struct.pack('<4I', *result) for result in done)+b''.join(choices)
    return struct.pack('<4I', 0x37545003+31, len(data), len(choices), len(done))+data


def fixture(changed=0):
    tape = (batch([frame(1, 12), frame(0, 1+changed)])
            + batch([frame(2, 7), frame(1, 13)], [(0, 1, 5, 4)])
            + batch([], [(1, 0, 4, 2), (2, 0, 2, 1)]))
    deals = []
    for i, actions in enumerate((((1, 1),), ((12, 0), (13, 1)), ((7, 0),))):
        h = sha256()
        for mark, pick in actions:
            raw = frame(i, mark)[8:]
            h.update(struct.pack('<I', len(raw))+raw+struct.pack('<I', pick))
        deals.append(dict(deal=i, steps=[5, 4, 2][i], passes=[4, 2, 1][i],
                          winner='runner' if i == 0 else 'corp', digest=h.hexdigest()))
    return tape, [[1], [0, 1], [0]], deals


class ReplayTests(unittest.TestCase):
    def test_intermediate_requires_unique_receipt_bound_to_plan_and_attempt(self):
        spec = SimpleNamespace(root='run', launch='pin', seeds={'a', 'b'}, rounds=40)
        folder = Path(self.enterContext(tempfile.TemporaryDirectory()))/'attempt-1'
        folder.mkdir()
        header = ['dual plan run pin', r'attempt D:\test\attempt-1']
        row = 'b backed up 2 31 sha 1.5'

        def check(lines):
            (folder/'campaign.log').write_text('\n'.join(lines))
            return _receipt(folder, spec, 'sha')

        self.assertEqual(check([*header, row]), ('b', 2, 31))
        for lines in ([*header, row, row], [*header, row.replace('31', '81')],
                      [*header, 'b completed 2 80 sha 1.5'], [*header, row, *header],
                      ['dual plan run other', header[1], row], [header[0], 'attempt /wrong', row]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                check(lines)

    def test_reordered_refill_preserves_per_deal_hashes(self):
        wire, choices, expected = fixture()
        output = BytesIO()
        counts = check_frames(BytesIO(wire), output, choices, expected, 2)
        self.assertEqual(counts, dict(games=3, steps=11, rows=4, passes=7))
        self.assertEqual(output.getvalue(), struct.pack('<4I', 0, 1, 0, 1))

    def test_drift_despite_matching_results(self):
        for case in ('observation', 'choice', 'illegal', 'incomplete', 'winner'):
            with self.subTest(case=case):
                wire, choices, expected = fixture(int(case == 'observation'))
                if case == 'choice':
                    choices[1][1] = 0
                if case == 'illegal':
                    choices[2][0] = 2
                if case == 'incomplete':
                    choices[0].append(1)
                if case == 'winner':
                    expected[2]['winner'] = 'runner'
                with self.assertRaises(ValueError):
                    check_frames(BytesIO(wire), BytesIO(), choices, expected, 2)


if __name__ == '__main__':
    unittest.main()
