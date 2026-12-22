"""Only the exact expired seed and closed copies may fund Stitch admission."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stitch_space as s


class StitchSpace(unittest.TestCase):
    def setUp(self):
        self.bases = [(p.TARGET.absolute(), p.LAUNCH) for p in s.BASES]
        self.current = {}
        for name, (plan, n, size) in s.PRIVATE.items():
            slots = {k: dict(files=n, bytes=size, missing=0) for k in ('0','1')}
            self.current[name] = dict(launch=plan.LAUNCH, committed=False, seed=False,
                                      total_bytes=2*size, slots=slots)
        old = {k: dict(files=0, bytes=0, missing=675) for k in ('0','1')}
        old['inputs'] = dict(files=1, bytes=146_443_830, missing=0)
        self.current['route'] = dict(launch=s.route_plan.LAUNCH, committed=False, seed=True,
                                     total_bytes=146_443_830, slots=old)
        slots = {k: dict(files=144, bytes=50_000_000, missing=0) for k in ('0','1')}
        parts = [dict(launch=s.reach_plan.LAUNCH, committed=False, seed=False, token=f'{i:064x}',
                      total_bytes=100_000_000, slots=deepcopy(slots)) for i in range(10)]
        self.current['tapes'] = dict(launch=s.reach_plan.LAUNCH, committed=False,
                                     total_bytes=1_000_000_000, files=2880, batches=parts)

    def test_repair_evidence_counts_only_when_complete(self):
        self.assertEqual(s.validate(self.bases, self.current), 3_069_438_610)
        tapes = self.current['tapes']
        row = tapes['batches'][3]['slots']['1']
        row['files'] += 2
        with self.assertRaises(RuntimeError):
            s.validate(self.bases, self.current)
        tapes['files'] += 2
        self.assertEqual(s.validate(self.bases, self.current), 3_069_438_610)
        row['missing'] = 1
        with self.assertRaises(RuntimeError):
            s.validate(self.bases, self.current)

    def test_keep_four_bases_and_all_live_inputs(self):
        bad = self.bases[:3]+[(s.route_plan.TARGET.absolute(), s.route_plan.LAUNCH)]
        for bases in (bad, self.bases[1:], self.bases[::-1]):
            with self.assertRaises(RuntimeError):
                s.validate(bases, self.current)
        for name in self.current:
            row = deepcopy(self.current)
            row[name]['committed'] = True
            with self.assertRaises(RuntimeError):
                s.validate(self.bases, row)
            if name != 'tapes':
                row[name]['committed'] = False
                row[name]['seed'] = not row[name]['seed']
                with self.assertRaises(RuntimeError):
                    s.validate(self.bases, row)
                row = deepcopy(self.current)
                row[name]['slots']['1']['files'] += 1
                with self.assertRaises(RuntimeError):
                    s.validate(self.bases, row)


if __name__ == '__main__':
    unittest.main()
