"""Only regenerate old deals and retire measured weights with exact surviving bytes."""
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import closed_copies as study
import lag_plan
import sweep_plan
import tempo_plan


def rows(plan):
    def worker(i, job):
        return dict(job=job['name'], slot=i, archive='c'*64, training={
            lane: dict(updates=plan.ROUNDS, parent='e'*64) for lane in ('lane0', 'lane1')},
            window={'omitted_commitments': {lane+'/0019.pt': 'd'*64 for lane in ('lane0', 'lane1')}},
            midpoints={lane: 'a'*64 for lane in ('lane0', 'lane1')}, endpoints={lane: 'b'*64 for lane in ('lane0', 'lane1')})
    return [worker(i, job) for i, job in enumerate(plan.jobs())]


class ClosedCopies(unittest.TestCase):
    def test_sole_measurements_and_restart_point_stay(self):
        plan = tempo_plan
        folder = plan.TARGET.absolute()/'attempt'
        with patch.object(study, 'copies', side_effect=AssertionError):
            names, ((files, protected, _),) = study.inventory(folder, plan, rows(plan), {})
        for i, (job,) in enumerate(names):
            base = f'.neural/{job}/'
            self.assertEqual(set(files[str(i)]), {base+lane+'-workload.json' for lane in ('lane0', 'lane1')})
            self.assertEqual(set(protected[str(i)]), {base+lane+f'/{n:04d}.pt'
                                                      for lane in ('lane0', 'lane1') for n in (15, 19, 39)})

    def test_measured_copies_require_every_independent_archive(self):
        for plan in (lag_plan, sweep_plan):
            folder = plan.TARGET.absolute()/'attempt'
            data = rows(plan)
            with patch.object(study, 'copies', side_effect=ValueError('bad digest')):
                with self.assertRaisesRegex(ValueError, 'bad digest'):
                    study.inventory(folder, plan, data, {})
            with patch.object(study, 'copies', side_effect=lambda p, pin, wanted, s: dict.fromkeys(wanted, 32_000_000)):
                names, ((files, keep, _),) = study.inventory(folder, plan, data, {})
                for i, (job,) in enumerate(names):
                    self.assertEqual({f for f in files[str(i)] if f.endswith('.pt')},
                                     {f'.neural/{job}/{lane}/{n-1:04d}.pt' for lane in ('lane0', 'lane1')
                                      for n in (plan.MID, plan.ROUNDS)})
                    self.assertTrue(keep[str(i)])
                data[1]['training']['lane1']['updates'] -= 1
                with self.assertRaisesRegex(RuntimeError, 'Incomplete'):
                    study.inventory(folder, plan, data, {})

    def test_latest_endpoints_stay_even_when_archived(self):
        plan = sweep_plan
        folder = plan.TARGET.absolute()/'attempt'
        with patch.object(study, 'copies', side_effect=lambda p, pin, wanted, s: dict.fromkeys(wanted, 32_000_000)):
            names, ((files, keep, sizes),) = study.inventory(folder, plan, rows(plan), {}, preserve_endpoints=True)
        for i, (job,) in enumerate(names):
            base = f'.neural/{job}/'
            self.assertEqual(files[str(i)], {base+lane+'/0119.pt': 'a'*64 for lane in ('lane0', 'lane1')})
            self.assertEqual(keep[str(i)], {base+'scratch.pt': 'e'*64, base+'lane0/0239.pt': 'b'*64,
                                            base+'lane1/0239.pt': 'b'*64})
            self.assertEqual(sizes[str(i)], 64_000_000)

    def test_correct_tar_digest_alone_cannot_authorize_an_absent_member(self):
        import tarfile
        with TemporaryDirectory() as tmp:
            path = Path(tmp).resolve()/'results.tar.gz'
            with tarfile.open(path, 'w:gz'):
                pass
            stamps = {}
            with self.assertRaisesRegex(RuntimeError, 'Missing independent'):
                study.copies(path, sha256(path.read_bytes()).hexdigest(), {'measured.pt': 'a'*64}, stamps)
            self.assertFalse(stamps)


if __name__ == '__main__':
    unittest.main()
