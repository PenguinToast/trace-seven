"""Eligibility of E851 inputs and closed tapes. No worker or storage access."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_plan as plan
import circuit_window as window
import retire_inputs
import retire_tapes as tapes
from test_dual_pair_report import write_tar


class CircuitRetirement(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()/plan.TARGET.name
        self.attempt = self.root/('attempt-'+'a'*32)
        self.attempt.mkdir(parents=True)
        self.launch = 'f'*64
        self.enterContext(patch.object(plan, 'LAUNCH', self.launch))
        self.parents = {job: {lane: dict(checkpoint=tapes.digest((job+lane).encode()))
                             for lane in ('lane0', 'lane1')} for job in plan.SEEDS}
        self.enterContext(patch.object(plan, 'course', return_value=SimpleNamespace(parents=self.parents)))

    def test_only_copies_of_four_source_weights_match(self):
        jobs, lanes = plan.jobs(), [[k] for k in plan.SEEDS]
        pins = {path: self.parents[job][lane]['checkpoint'] for job, lane, path in plan.paths()}
        files = pins | {'.neural/circuit-a/lane0/0239.pt': '0'*64, '.neural/study/other/parent.pt': '1'*64}
        read = retire_inputs._training_inputs
        self.assertEqual(read(self.root, self.launch, jobs, lanes, files), pins)
        self.assertEqual(tapes._protocol(self.root.name, self.launch).rounds, 240)
        with self.assertRaises(ValueError):
            tapes._protocol(self.root.name, plan.source.LAUNCH)
        for launch, pair, manifest in [(plan.source.LAUNCH, jobs, files), (self.launch, jobs[::-1], files),
                (self.launch, jobs, files | {'.neural/study/circuit-a/lane1.pt': files['.neural/study/circuit-b/lane1.pt']})]:
            with self.assertRaises(ValueError):
                read(self.root, launch, pair, lanes, manifest)

    def test_full_window_includes_only_committed_repairs(self):
        job = plan.jobs()[0]
        name, root = job['name'], job['outputs'][0]
        parents = tuple(p['checkpoint'] for p in self.parents[name].values())
        files = {key: key.encode() for key in ('experiment.json', 'queue.json', 'study.json',
                 'lane0.log', 'lane1.log', 'lane0-workload.json', 'lane1-workload.json')}
        files['scratch.pt'] = (name+'lane0').encode()
        markers = {}
        for lane, origin in zip(('lane0', 'lane1'), parents):
            files[lane+'/args.json'] = b'{}'
            identity = dict(initial=origin, experiment=tapes.digest(files['experiment.json']),
                            workload=tapes.digest(files[lane+'-workload.json']))
            for i in range(240):
                stem = f'{lane}/{i:04d}'
                weight = stem.encode()
                if i in (119, 239):
                    files[stem+'.pt'] = weight
                pins = {'.pt': tapes.digest(weight), 'args.json': tapes.digest(b'{}')}
                repairs = tapes.CIRCUIT_REPAIRS if stem == 'lane1/0017' else ()
                for ext in tapes.SUFFIXES+repairs:
                    files[stem+ext] = (stem+ext).encode()
                    pins[ext] = tapes.digest(files[stem+ext])
                markers[stem] = window.encode(dict(identity=identity, files=pins, log=[dict(iteration=i)]))
        hashes = {k: tapes.digest(v) for k, v in files.items()}
        manifest = window._record(job, True, 240, 120, hashes, markers, parents=parents)
        files['window.json'] = window.encode(manifest)
        files.update({k+'.ready.json': v for k, v in markers.items()})
        path = self.attempt/(name+'.tar.gz')

        def save():
            return write_tar(path, {root+'/'+k: v for k, v in files.items()} | {f'reports/{name}.log': b'ok'})

        sha = save()
        device = dict(job=name, archive=sha, window=dict(manifest=tapes.digest(files['window.json'])),
                      training={k: dict(parent=p['checkpoint']) for k, p in self.parents[name].items()},
                      midpoints={k: hashes[k+'/0119.pt'] for k in self.parents[name]},
                      endpoints={k: hashes[k+'/0239.pt'] for k in self.parents[name]})
        rows = tapes._archive(path, job, sha, device, 240)
        self.assertEqual(sum(len(t) for t, _, _ in rows), 1443)
        self.assertEqual(set(rows[17][0]), {root+'/'+k for k in files if '/0017.' in k and not k.endswith('.ready.json')})
        self.assertTrue(all(len(p) == 2 and all(k.endswith('.ready.json') for k in p)
                            and not any(k.endswith(('.pt', '.ready.json')) for k in t) for t, p, _ in rows))
        with self.assertRaisesRegex(ValueError, 'commitments'):
            tapes._archive(path, job, sha, dict(device, window={'manifest': '0'*64}), 240)
        files['lane1/0017.disputes.json'] = b'uncommitted'
        sha = save()
        with self.assertRaisesRegex(ValueError, 'committed evidence'):
            tapes._archive(path, job, sha, dict(device, archive=sha), 240)


if __name__ == '__main__':
    unittest.main()
