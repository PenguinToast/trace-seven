"""Queue archives keep exact tar bytes across reference-only SSH transfers."""
from contextlib import chdir
import gzip
from hashlib import sha256
import io
import json
from pathlib import Path
import random
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_pack
import snapshot_delta as delta


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def job(name):
    return dict(name=name, args=['.neural/fixture-source/bench/neural/native_trial.py'],
                outputs=['.neural/' + name])


def snapshot(name, checkpoints):
    """Real queue_pack output, including per-file PAX timestamps and a long path."""
    root = Path('.neural') / name
    folder = root / ('arm-' + 'x' * 96)
    folder.mkdir(parents=True, exist_ok=True)
    (Path('reports') / (name + '.log')).write_bytes(b'job output\n')
    for i, data in enumerate(checkpoints):
        (folder / f'{i:04d}.pt').write_bytes(data)
        (folder / f'{i:04d}.ready.json').write_text('{}')
    # An identical payload without a .pt suffix must always remain literal.
    (folder / '0000.json').write_bytes(checkpoints[0][:511])
    info = queue_pack.snapshot(job(name), False, 0)
    path = Path('snapshot.tar.gz').rename(name + '.tar.gz')
    assert info['sha256'] == digest(path)
    return path


class SnapshotDeltaTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        here = chdir(tmp.name)
        here.__enter__()
        self.addCleanup(here.__exit__, None, None, None)
        Path('reports').mkdir()
        self.wire = Path('snapshot.delta')
        self.out = Path('restored.tar.gz')

    def test_intra_archive_and_cross_gpu_reuse_preserve_pax_and_raw_tar(self):
        rng = random.Random(7)
        a, b = rng.randbytes(1065673), rng.randbytes(65539)
        first = snapshot('gpu-a', [a, b, b, a])
        second = snapshot('gpu-b', [b, a, a, b])
        with patch.object(delta, '_CHUNK', 65536):
            info = delta.pack(first, self.wire, [], job('gpu-a'))
            self.assertEqual(info['source_sha256'], digest(first))
            self.assertEqual((info['reused'], info['saved_bytes']), (2, len(a) + len(b)))
            self.assertEqual(info['sha256'], digest(self.wire))
            self.assertLess(info['size'], first.stat().st_size * .55)
            result = delta.restore(self.wire, self.out, {}, job('gpu-a'), info)
            self.assertEqual(result, digest(self.out))
            self.assertEqual(gzip.decompress(self.out.read_bytes()), gzip.decompress(first.read_bytes()))
            lookup = delta.index([(self.out, job('gpu-a'))])
            public = json.loads(json.dumps(delta.known(lookup)))
            self.assertEqual(public, sorted([[sha256(x).hexdigest(), len(x)] for x in (a, b)]))
            wire = Path('second.delta')
            info = delta.pack(second, wire, public, job('gpu-b'))
            self.assertEqual((info['reused'], info['saved_bytes']), (4, 2 * (len(a) + len(b))))
            self.assertLess(info['size'], 10000)
            with self.assertRaisesRegex(ValueError, 'Unavailable checkpoint'):
                delta.restore(wire, 'failed', {}, job('gpu-b'), info)
            self.assertFalse(Path('failed').exists())
            result = delta.restore(wire, 'gpu-b-new.tar.gz', lookup, job('gpu-b'), info)
            target = Path('gpu-b-new.tar.gz')
            self.assertEqual(result, digest(target))
            raw = gzip.decompress(second.read_bytes())
            self.assertEqual(gzip.decompress(target.read_bytes()), raw)
            self.assertEqual((info['tar_sha256'], info['tar_size']), (sha256(raw).hexdigest(), len(raw)))
            with self.assertRaises(FileExistsError):
                delta.restore(wire, target, lookup, job('gpu-b'), info)
            self.assertEqual(digest(target), result)

    def test_checkpoint_bytes_rehashed_even_after_indexing_and_wrong_size_not_shared(self):
        old = snapshot('past', [b'a' * 513])
        other = snapshot('other', [b'b' * 129])
        new = snapshot('new', [b'a' * 513, b'b' * 129, b'x' * 27, b''])
        prior = delta.index([(old, job('past')), (other, job('other'))])
        keys = delta.known(prior) + [[sha256(b'x' * 27).hexdigest(), 28]]
        info = delta.pack(new, self.wire, keys, job('new'))
        self.assertEqual((info['reused'], info['saved_bytes']), (2, 513 + 129))
        delta.restore(self.wire, 'ok.tar.gz', prior, job('new'), info)
        raw = gzip.decompress(old.read_bytes())
        self.assertIn(b'a' * 513, raw)
        old.write_bytes(gzip.compress(raw.replace(b'a' * 513, b'x' * 513)))
        with self.assertRaisesRegex(ValueError, 'Referenced checkpoint changed'):
            delta.restore(self.wire, self.out, prior, job('new'), info)
        self.assertFalse(self.out.exists())

    def test_bad_delta_digest_raw_digest_and_forged_tag_fail_closed(self):
        source = snapshot('trial', [b'checkpoint'])
        info = delta.pack(source, self.wire, [], job('trial'))
        for key, value in [('sha256', 'b' * 64), ('tar_sha256', 'a' * 64), ('size', 999),
                           ('tar_size', 42), ('saved_bytes', 3), ('reused', True)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                delta.restore(self.wire, self.out, {}, job('trial'), dict(info, **{key: value}))
            self.assertFalse(self.out.exists())
        raw = gzip.decompress(self.wire.read_bytes())
        self.assertIn(b'Lcheckpoint', raw)
        for bad in (raw.replace(b'Lcheckpoint', b'Xcheckpoint'), raw[:-512], raw + b'junk',
                    raw.replace(b'job output', b'bad output'), raw[1:]):
            self.wire.write_bytes(gzip.compress(bad))
            stamp = dict(info, size=self.wire.stat().st_size, sha256=digest(self.wire))
            with self.assertRaises(ValueError):
                delta.restore(self.wire, self.out, {}, job('trial'), stamp)
            self.assertFalse(self.out.exists())

    def test_reject_unsafe_names_types_scope_and_expansion_before_publication(self):
        path = Path('malformed.tar.gz')
        bad = ['../x.pt', '.neural/other/x.pt', '.neural/trial/a/../x.pt',
               '.neural/trial/file:ads.pt', '.neural/trial/script.py', 'reports/trial.log',
               '.neural/trial/' + 'a' * 120 + '/../bad.pt', '.neural/trial/symlink.pt',
               '.neural/trial/hardlink.pt']
        for case in bad:
            with tarfile.open(path, 'w:gz') as tar:
                tar.addfile(tarfile.TarInfo('reports/trial.log'))
                info = tarfile.TarInfo(case)
                if case.endswith('link.pt'):
                    info.type = tarfile.SYMTYPE if case.endswith('symlink.pt') else tarfile.LNKTYPE
                    info.linkname = 'reports/trial.log'
                tar.addfile(info)
            with self.subTest(case=case), self.assertRaises(ValueError):
                delta.index([(path, job('trial'))])
            with self.assertRaises(ValueError):
                delta.pack(path, self.wire, [], job('trial'))
            self.assertFalse(self.wire.exists())
        with tarfile.open(path, 'w:gz') as tar:
            info = tarfile.TarInfo('reports/trial.log')
            info.size = 4096
            tar.addfile(info, io.BytesIO(bytes(4096)))
        with patch.object(delta, '_TAR_LIMIT', 1024), self.assertRaises(ValueError):
            delta.pack(path, self.wire, [], job('trial'))
        self.assertFalse(self.wire.exists())
        with self.assertRaises(ValueError):
            delta.pack(path, self.wire, [['f' * 64, True]], job('trial'))
        with self.assertRaises(ValueError):
            delta.pack(path, self.wire, [], job('other'))


if __name__ == '__main__':
    unittest.main()
