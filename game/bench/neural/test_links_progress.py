"""Local endpoint-only evidence, with opaque test checkpoint bytes."""
from contextlib import chdir
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import links_progress as progress
import test_endpoint_rescue as rescue_fixture


class ProgressTest(unittest.TestCase):
    def test_worker_digest_binds_both_endpoints_and_cache(self):
        job = 'links-a'
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        rescue = progress.endpoint_rescue
        self.enterContext(patch.dict(rescue._PLANS, {job: rescue_fixture.trial(job)}))
        spec = json.loads(Path('jobs.json').read_bytes())['jobs'][0]
        record = rescue.pack(job)
        path = Path(record['name']).rename(job + '.tar.gz')
        sidecar = Path(job + '.json')
        sidecar.write_text(json.dumps(record))
        files, measured, cache, sha = progress.read_rescue(Path(), spec)
        self.assertEqual(sha, record['sha256'])
        self.assertEqual(len(cache), 4)
        self.assertEqual({k: v for k, v in measured.items() if k.endswith('.pt')}, record['checkpoints'])
        self.assertNotIn('access/0014.pt', measured)
        self.assertIn('current/0014.ready.json', files)
        self.assertIn('access-after/hard.jsonl', files)
        self.assertFalse(any(k.endswith('.pt') for k in files))
        for changes in (dict(job='links-b'), dict(partial=False), dict(sha256='1'*64),
                        dict(checkpoints={}), dict(complete=True)):
            sidecar.write_text(json.dumps(dict(record, **changes)))
            with self.assertRaises(ValueError):
                progress.read_rescue(Path(), spec)
        sidecar.write_text(json.dumps(record))
        path.write_bytes(path.read_bytes() + b'changed')
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            progress.read_rescue(Path(), spec)

    def test_one_available_seed_requires_explicit_selection(self):
        jobs = [dict(name=k) for k in progress.links.LINKS.seeds]
        with patch.object(progress.heads, 'plan', return_value=(jobs, {})), \
                patch.object(progress, 'trial', side_effect=[{}, {}, FileNotFoundError()]):
            result = progress.report(Path(), 'links-a')
            self.assertTrue(result['partial'])
            self.assertEqual(result['summary'], [])
            self.assertNotIn('complete', result)
            with self.assertRaises(FileNotFoundError):
                progress.report(Path())

    def test_replications_need_fresh_controls_and_same_initial_models(self):
        def repeat(seed, value):
            row = dict(seat='runner', opponent='transfer', endpoint=dict(pp=value),
                       initial=dict(pp=0.), gain_difference=dict(pp=value))
            return dict(workload=seed, controls={k: seed+k for k in progress.heads.FINAL},
                        checkpoints={'full': 'full', 'access-before': 'v8', 'current-before': 'v9'},
                        order=['access', 'current'] if seed == 'a' else ['current', 'access'], rows=[row])
        a, b = repeat('a', -2.), repeat('b', 4.)
        row, = progress.summary(a, b)
        self.assertEqual(row['endpoint'], dict(mean_pp=1., range_pp=[-2., 4.]))
        for changed in (dict(workload='a'), dict(order=a['order']), dict(controls=a['controls']),
                        dict(checkpoints={**b['checkpoints'], 'access-before': 'other'})):
            with self.assertRaisesRegex(ValueError, 'shared anchors'):
                list(progress.summary(a, dict(b, **changed)))


if __name__ == '__main__':
    unittest.main()
