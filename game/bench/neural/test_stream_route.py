"""E844 independent upload crossover admission, transfer and sparse recovery."""
from contextlib import chdir
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import dual_queue
import heads_replicates
import input_delta
import shared_retry_plan as archived
from stream_plan import jobs, WORKERS
import window_archive


class StreamRoute(unittest.TestCase):
    def test_only_the_ordered_pair_uses_both_gates_and_pins_their_content(self):
        root = Path(self.enterContext(TemporaryDirectory()))/'cloud-stream-e844'
        root.mkdir()
        archive = root/'inputs.tar.gz'
        archive.write_bytes(b'fixture')
        package = dict(version=1, image=cloud_queue.IMAGE, inputs=cloud_queue.digest(archive))
        a, b = jobs()
        lanes = [['stream-a'], ['stream-b']]

        def launch(request, assignment=lanes):
            (root/'lanes.json').write_text(json.dumps(assignment))
            (root/'jobs.json').write_text(json.dumps(dict(package, jobs=request)))
            return dual_queue.plan(root)

        _, key, payload = launch([a, b])
        self.assertEqual(tuple(p.name for p in payload[2:]), WORKERS)
        self.assertEqual(WORKERS, (
            *archived.WORKERS[:2], 'queue_stream.py', 'stock_gate.py', 'early_duplex.py', *archived.WORKERS[2:]))
        digest = cloud_queue.digest
        for name in ('stock_gate.py', 'early_duplex.py'):
            with self.subTest(worker=name), patch.object(
                    cloud_queue, 'digest', lambda p: '0'*64 if p.name == name else digest(p)):
                self.assertNotEqual(launch([a, b])[1], key)
        for pair in ([a], [b, a], archived.jobs(), [a, archived.jobs()[1]]):
            with self.assertRaises(ValueError):
                launch(pair)
        with self.assertRaises(ValueError):
            launch([a, b], lanes[::-1])
        for index, value in ((5, a['args'][5]), (7, b['args'][5]), (9, '.neural/progress-e552')):
            args = b['args'].copy()
            args[index] = value
            with self.subTest(index=index), self.assertRaises(ValueError):
                launch([a, dict(b, args=args)])

    def test_stream_libraries_have_exact_paths_and_round_trip_in_the_delta(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        Path('bun').write_bytes(b'\x7fELFcpu-fixture')
        first, second = '.neural/libframe_offsets.so', '.neural/libcompact_stream.so'

        def build(key, files, assignments):
            root = Path(key)
            script = assignments[0]['args'][0]
            for name, data in {script: b'pass', **files}.items():
                path = root/'overlay'/name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            cloud_queue.build(root, [dict(j, inputs=[script]) for j in assignments], files, Path('bun'))
            return root/'inputs.tar.gz'

        libraries = {first: b'\x7fELFone', second: b'\x7fELFtwo'}
        target = build('new', libraries, jobs())
        base = build('base', {}, archived.jobs())
        wire, out = Path('delta'), Path('rebuilt')
        proof = input_delta.prepare(target, [base], wire)
        self.assertEqual(input_delta.apply(wire, [base], out), proof)
        self.assertEqual(target.read_bytes(), out.read_bytes())
        with self.assertRaisesRegex(ValueError, 'Disallowed file'):
            build('other', libraries, archived.jobs())
        with self.assertRaisesRegex(ValueError, 'Expected Linux executable'):
            build('bad', {first: b'non-ELF'}, jobs())
        for name in (first+'2', second.replace('.neural/', '.neural/study/')):
            with self.assertRaisesRegex(ValueError, 'Disallowed file'):
                build('changed', {name: b'\x7fELF'}, jobs())
            with self.assertRaises(ValueError):
                input_delta._member(name, 4, 'bun')

    def test_snapshot_and_result_readers_bind_each_lane(self):
        path = Path(self.enterContext(TemporaryDirectory()))/'test.tar.gz'
        for job in jobs():
            with patch.object(window_archive, 'validate', return_value={'count': 80}) as check:
                cloud_queue.check_snapshot(path, job, True, 80)
                check.assert_called_once_with(path, job, terminal=True)
            with tarfile.open(path, 'w:gz', format=tarfile.GNU_FORMAT) as archive:
                for key in (job['outputs'][0]+'/lane0.log', 'reports/'+job['name']+'.log'):
                    entry = tarfile.TarInfo(key)
                    entry.size = 1
                    archive.addfile(entry, BytesIO(b'x'))
            read = heads_replicates.read_archive
            digest = cloud_queue.digest(path)
            self.assertEqual(read(path, job, digest, extended=True, curve=True)[0], {'lane0.log': b'x'})
            with self.assertRaisesRegex(ValueError, 'Unexpected curve archive'):
                read(path, dict(job, name='stream-c'), digest, extended=True, curve=True)
            with self.assertRaisesRegex(ValueError, 'Wrong terminal archive digest'):
                read(path, job, '0'*64, extended=True, curve=True)


if __name__ == '__main__':
    unittest.main()
