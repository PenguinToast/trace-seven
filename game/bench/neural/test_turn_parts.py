"""Check phase handoffs on voluntary and forced Runner observations."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_parts as parts


def game(job):
    current = parts.Game(job, None, 'test')
    # Windows can precede the first main menu. Forced main rows never
    # consume the opening and skipped public rounds do not carry it over.
    events = ((1, False, 2), (1, True, 1), (1, True, 2), (1, False, 2),
              (1, True, 2), (1, True, 2), (3, False, 1), (3, True, 2))
    played = []
    for step, (turn, main, count) in enumerate(events):
        frame = dict(side='runner', branch='live', world=-1, kind='decision', steps=step,
                     turn=turn, main=main, count=count, row='x')
        played.append(current.act(frame, (0, count-1), .25 if count > 1 else 0.))
    current.end = dict(steps=len(events), winner='corp')
    return played, current.result()


class PhaseTest(unittest.TestCase):
    def test_masks_control_only_their_own_voluntary_choices(self):
        cfg = parts.config('test', 0, 1)
        self.assertEqual([j['arm'] for j in cfg['jobs'] if j['corp'] == parts.FIELD[0]],
                         ['000','001','010','011','100','101','110','111'])
        rows = []
        for job in cfg['jobs']:
            a, b, c = map(int, job['arm'])
            expected = [c, 0, a, c, b, b, 0, a]
            moves, row = game(job)
            self.assertEqual(moves, expected)
            self.assertEqual(row['phases'], '23021130')
            self.assertEqual(row['route'], sha256(bytes(expected)).hexdigest())
            self.assertEqual(row['tally']['late_rows'], sum(expected))
            rows.append(row)
        self.assertEqual(parts.validate(rows, cfg), 8*len(rows))

    def test_equal_counts_do_not_hide_a_swapped_controller(self):
        cfg = parts.config('test', 0, 1)
        rows = [game(j)[1] for j in cfg['jobs']]
        self.assertEqual(rows[2]['tally']['late_rows'], rows[4]['tally']['late_rows'])
        rows[2]['route'] = rows[4]['route']
        with self.assertRaisesRegex(ValueError, 'phase assignments'):
            parts.validate(rows, cfg)

    def test_forced_rows_cannot_be_credited_as_late(self):
        cfg = parts.config('test', 0, 1)
        rows = [game(j)[1] for j in cfg['jobs']]
        rows[-1]['tally']['late_rows'] += 1
        with self.assertRaisesRegex(ValueError, 'phase assignments'):
            parts.validate(rows, cfg)


if __name__ == '__main__':
    unittest.main()
