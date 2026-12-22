"""Guard both current staging bases and old deployments at the Reach handoff."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reach_space as r


class ReachSpace(unittest.TestCase):
    def setUp(self):
        self.bases = [(Path('.neural', x).absolute(), str(i)*64)
                      for i, x in enumerate((r.space.MIXED, r.space.GROW, r.space.RESPONSE))]
        self.bases.append((r.route_plan.TARGET.absolute(), r.route_plan.LAUNCH))
        self.preview = {}
        for name, plan, n, size, extra in (('lag', r.lag_plan, 669, 304_474_198, 146_244_670),
                                            ('route', r.route_plan, 675, 304_758_031, 0)):
            slots = {s: dict(files=n, bytes=size, missing=0) for s in ('0', '1')}
            if extra:
                slots['inputs'] = dict(files=1, bytes=extra, missing=0)
            self.preview[name] = dict(slots=slots, total_bytes=2*size+extra, committed=False,
                                      launch=plan.LAUNCH, seed=bool(extra))

    def test_has_only_one_expired_seed(self):
        self.assertEqual(r.validate(self.bases, self.preview), 1_364_709_128)
        for index in range(4):
            with self.subTest(index=index), self.assertRaises(RuntimeError):
                r.validate(self.bases[:index] + self.bases[index+1:], self.preview)
        self.bases[1] = (self.bases[1][0], r.lag_plan.LAUNCH)
        with self.assertRaisesRegex(RuntimeError, 'staging base'):
            r.validate(self.bases, self.preview)

    def test_reject_removed_or_added_files_and_changed_launch(self):
        for name in self.preview:
            for key, new in (('seed', name != 'lag'), ('committed', True), ('launch', 'f'*64)):
                with self.subTest(name=name, key=key), self.assertRaises(RuntimeError):
                    r.validate(self.bases, dict(self.preview, **{name: {**self.preview[name], key: new}}))
            row = deepcopy(self.preview)
            row[name]['slots']['0']['bytes'] += 1
            row[name]['total_bytes'] += 1
            with self.assertRaises(RuntimeError):
                r.validate(self.bases, row)
            row = deepcopy(self.preview)
            row[name]['slots']['1']['missing'] = 1
            with self.assertRaises(RuntimeError):
                r.validate(self.bases, row)


if __name__ == '__main__':
    unittest.main()
