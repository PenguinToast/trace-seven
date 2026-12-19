"""Independent E449 evidence checks. No model objects or training runtime needed."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duplex_evidence as duplex
from test_duplex_evidence import fixture
from window_results import canonical, commitments, digest


class TerminalEvidence(unittest.TestCase):
    def setUp(self):
        root = '.neural/window-a'
        self.job = dict(name='window-a', outputs=[root, root+'-controls'],
                        args=['src/native_trial.py', root, '--window-curve', '40'])
        self.files = {}
        self.hashes = {'scratch.pt': digest(b'initial')}
        self.record = dict(version=2, count=80, rounds=40, mid=16, terminal=True,
                           job_sha256=digest(canonical(self.job)), initial=self.hashes['scratch.pt'],
                           markers={}, omitted={})
        for j in range(80):
            i = j//2
            key = f'lane{j%2}/{i:04d}'
            sha = digest(key.encode())
            self.marker(key, i, sha)
            if i in (15, 39):
                self.hashes[key+'.pt'] = sha
            else:
                self.record['omitted'][key+'.pt'] = sha

    def save(self, path, doc):
        self.files[path] = canonical(doc)
        self.hashes[path] = digest(self.files[path])
        return self.hashes[path]

    def marker(self, key, i, sha):
        row = dict(log=[dict(iteration=i)], files={'.pt': sha})
        self.record['markers'][key] = self.save(key+'.ready.json', row)

    def check(self, **changes):
        manifest = dict(self.record, **changes)
        self.save('window.json', manifest)
        return commitments(self.job, self.files, self.hashes, manifest)

    def test_distinguishes_measured_and_committed_weights(self):
        retired = self.check()
        self.assertEqual(retired, self.record['omitted'])
        self.assertEqual(len(retired), 76)
        self.assertFalse(self.hashes.keys() & retired.keys())
        self.assertEqual(sum(p.endswith('.pt') for p in self.hashes), 5)
        for key in ('scratch.pt', 'lane0/0015.pt', 'lane1/0039.pt'):
            original = self.hashes.pop(key)
            with self.assertRaisesRegex(ValueError, 'physical'):
                self.check()
            self.hashes[key] = digest(b'changed')
            with self.assertRaises(ValueError):
                self.check()
            self.hashes[key] = original
        self.hashes['lane0/0000.pt'] = retired['lane0/0000.pt']
        with self.assertRaisesRegex(ValueError, 'physical'):
            self.check()

    def test_regenerated_manifest_cannot_override_original_markers_or_job(self):
        for changes in (dict(count=79), dict(terminal=False), dict(job_sha256=digest(b'other')),
                        dict(omitted={**self.record['omitted'], 'lane0/0000.pt': digest(b'other')})):
            with self.subTest(changes=changes), self.assertRaisesRegex(ValueError, 'terminal window'):
                self.check(**changes)
        del self.files['lane0/0001.ready.json']
        with self.assertRaisesRegex(ValueError, 'marker'):
            self.check()

    def test_even_rehashed_markers_must_commit_valid_policies_in_order(self):
        for i, sha in ((2, digest(b'valid')), (0, digest(b'')), (0, 'invalid')):
            self.marker('lane0/0000', i, sha)
            self.record['omitted']['lane0/0000.pt'] = sha
            with self.assertRaisesRegex(ValueError, 'policy receipt'):
                self.check()

    def test_dense_reader_still_requires_unscored_weights(self):
        data = fixture(recovery=True)
        k = 'lane0/0000.pt'
        omitted = {k: data['hashes'].pop(k)}
        with self.assertRaisesRegex(ValueError, 'incomplete'):
            duplex.verify_lane(**data)
        with self.assertRaisesRegex(ValueError, 'retired checkpoint set'):
            duplex.verify_lane(**data, omitted=omitted)
        with self.assertRaisesRegex(ValueError, 'Unexpected checkpoint omissions'):
            duplex.bounded.training(data['files'], data['hashes'], data['queue'], 'lane0', data['perf'],
                                    data['rounds'], data['seed'], protocol=duplex.PROTOCOL,
                                    workload='lane0-workload.json', omitted=omitted)


if __name__ == '__main__':
    unittest.main()
