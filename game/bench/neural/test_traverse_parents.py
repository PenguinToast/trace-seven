"""E1343. Check signed Summit assignments without loading or publishing weights."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import summit_rule as previous
import traverse_parents as parents
import traverse_registration as field


ROOT = Path('.neural/cloud-summit-e1293')


class TraverseParents(unittest.TestCase):
    def test_await_terminal_report_selection_and_manifest(self):
        with patch.object(parents, 'REPORT', ''):
            with self.assertRaisesRegex(ValueError, 'terminal report'):
                parents.review(None)
            with self.assertRaisesRegex(ValueError, 'terminal report'):
                parents.decode(b'', '')
        report = parents.digest(b'fixture')
        source = parents._continuation(report)
        with patch.object(parents, 'REPORT', report), patch.object(parents, 'source', source), \
                patch.object(source, 'seal') as read:
            with self.assertRaisesRegex(ValueError, 'assignment'):
                parents.review(Path('other'))
            with patch('checkpoint_window.regular') as regular:
                regular.return_value.read_bytes.return_value = b'changed'
                with self.assertRaisesRegex(ValueError, 'assignment'):
                    parents.review(Path(parents.ATTEMPT))
                regular.assert_called_once_with(Path(parents.ATTEMPT)/'selection.json')
            read.assert_not_called()
        with patch.object(parents, 'PARENTS', ''), patch.object(parents, '_terminal') as terminal:
            with self.assertRaisesRegex(ValueError, 'optimizer manifest'):
                parents.seal(None)
            terminal.assert_not_called()

    def test_review_cannot_authorize_a_different_manifest(self):
        with patch.object(parents, '_terminal', return_value=(b'fixture', {})):
            reviewed = parents.review(None)
            self.assertEqual(reviewed['PARENTS'], parents.digest(b'fixture'))
            with patch.object(parents, 'PARENTS', parents.digest(b'other')):
                with self.assertRaisesRegex(ValueError, 'optimizer manifest'):
                    parents.seal(None)
            with patch.object(parents, 'PARENTS', reviewed['PARENTS']):
                self.assertEqual(parents.seal(None), (b'fixture', {}))

    @unittest.skipUnless((ROOT/'origins.json').is_file(), 'Needs Summit input manifests')
    def test_all_four_origins_from_the_signed_summit_schedule(self):
        jobs, lanes, files = [json.loads((ROOT/name).read_bytes())
                              for name in ('jobs.json', 'lanes.json', 'files.json')]
        self.assertEqual(parents.digest(parents.canonical([jobs, lanes, files])), parents.PLAN)
        self.assertEqual(jobs['inputs'], parents.INPUTS)
        self.assertEqual(files['.neural/bounded-ab-source/bench/neural/native.py'], parents.WORKER)
        course = previous.Course((ROOT/'origins.json').read_bytes(), parents.MANIFEST)
        report = parents.digest(b'fixture')
        with patch.object(parents, 'source', parents._continuation(report)), patch.object(parents, 'REPORT', report):
            for job in field.SEEDS:
                for i, lane in enumerate(parents.LANES):
                    origin = parents.lineage(course, job, lane)
                    old = 'summit-'+job[-1]
                    self.assertEqual(origin['job'], old)
                    self.assertEqual(origin['initial_steps'], course.parents[old][lane]['adam_steps'])
                    self.assertEqual(origin['initial'], course.parents[old][lane]['checkpoint'])
                    self.assertEqual(origin['rate'], previous.rate(old, i))
                    self.assertEqual(origin['workload'], previous.WORKLOADS[f'{old}-{i}'])
                    with self.assertRaisesRegex(ValueError, 'source lane'):
                        with patch.dict(course.parents[old][lane], adam_steps=origin['initial_steps']+1):
                            parents.lineage(course, job, lane)


if __name__ == '__main__':
    unittest.main()
