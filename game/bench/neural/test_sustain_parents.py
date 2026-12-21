"""Sustain lineage, rate and endpoint admission tests. No model or outcome reads."""
from copy import deepcopy
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sustain_parents as parents
import sustain_rule as rule


class Sustain(unittest.TestCase):
    def test_unreviewed_or_changed_report_rejected_before_any_extraction(self):
        with patch.object(parents, 'REPORT', ''), patch.object(parents, '_seal') as seal:
            with self.assertRaisesRegex(ValueError, 'verified E1100'):
                parents.seal(Path('missing'))
            with self.assertRaisesRegex(ValueError, 'verified E1100'):
                parents.decode(b'', 'a'*64)
            seal.assert_not_called()

    def test_both_grid_assignments_and_gpu_manifest(self):
        rates = {'sustain-a': (3e-6, 6e-6), 'sustain-b': (6e-6, 3e-6)}
        origin = {job: {lane: dict(rate=rates[job][i], seed=100+2*j+i, workload=f'old-{j}-{i}')
                        for i, lane in enumerate(rule.LANES)} for j, job in enumerate(rates)}
        raw = b'fixture'
        pin = parents.digest(raw)
        with patch.object(parents, 'decode', return_value=origin):
            course = rule.Course(raw, pin)
            with patch.dict(origin['sustain-b']['lane0'], rate=3e-6), self.assertRaisesRegex(ValueError, 'rate'):
                rule.Course(raw, pin)
        for job, seeds in rule.SEEDS.items():
            for i, lane in enumerate(rule.LANES):
                assignment = course.assignment(seeds[i], lane, rule.WORKLOADS[f'{job}-{i}'])
                self.assertEqual(assignment['parent'], origin[job][lane])
                self.assertEqual(assignment['rate'], rates[job][i])
                with self.assertRaisesRegex(ValueError, 'Repeated parent workload'):
                    course.assignment(seeds[i], lane, origin[job][lane]['workload'])
                with self.assertRaises(ValueError):
                    course.assignment(seeds[1-i], lane, rule.WORKLOADS[f'{job}-{i}'])
        for bad in ('', 'a'*64):
            with patch.object(rule, 'PARENTS', bad), self.assertRaisesRegex(ValueError, 'endpoint manifest'):
                course.admit(SimpleNamespace(device='cuda'), {}, b'', [])

    @unittest.skipUnless(Path('.neural/cloud-sweep-e1100/inputs.tar.gz').is_file(), 'Operator E1100 inputs')
    def test_signed_starting_lineages_and_synthetic_endpoint_mixups(self):
        import sweep_plan
        signed, course, scripts = sweep_plan._sealed(sweep_plan.TARGET)
        self.assertEqual(tuple(signed[k] for k in ('plan', 'launch', 'inputs', 'origins')),
                         (parents.PLAN, parents.LAUNCH, parents.INPUTS, parents.MANIFEST))
        self.assertEqual(scripts['native.py'], parents.WORKER)
        report = parents.digest(b'synthetic test report')
        fork = parents._continuation(report)
        with patch.object(parents, 'source', fork), patch.object(parents, 'REPORT', report):
            starts = {}
            for job in rule.SEEDS:
                pair = starts[job] = {}
                for slot, lane in enumerate(rule.LANES):
                    base = parents.lineage(course, job, lane)
                    self.assertEqual((base['job'], base['lane'], base['rate']),
                                     ('sweep-'+job[-1], slot, rule.rate(job, slot)))
                    payload = (job+lane).encode()
                    pair[lane] = dict(base, archive=parents.digest(job.encode()),
                                      checkpoint=parents.digest(payload), adam_steps=base['initial_steps']+1000)
                    parents.admit(pair[lane], job, lane, payload)
                    with self.assertRaisesRegex(ValueError, 'swapped'):
                        parents.admit(pair[lane], job, lane, (job+rule.LANES[1-slot]).encode())
            doc = dict(version=1, updates=240, plan=parents.PLAN, launch=parents.LAUNCH, report=report,
                       parents=starts)
            raw = parents.canonical(doc)
            self.assertEqual(rule.Course(raw, parents.digest(raw)).parents, starts)
            self.assertIn(b'from sustain_parents import restore', rule.binding(raw))
            for corruption in ('age', 'crossed', 'archive'):
                changed = deepcopy(doc)
                pair = changed['parents']['sustain-b']
                if corruption == 'age':
                    pair['lane0']['adam_steps'] = pair['lane0']['initial_steps']
                elif corruption == 'crossed':
                    pair['lane0'], pair['lane1'] = pair['lane1'], pair['lane0']
                else:
                    pair['lane0']['archive'] = 'a'*64
                damaged = parents.canonical(changed)
                with self.assertRaises(ValueError):
                    rule.Course(damaged, parents.digest(damaged))


if __name__ == '__main__':
    unittest.main()
