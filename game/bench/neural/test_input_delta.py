"""Input reuse must reconstruct the exact frozen artifact or publish nothing."""
from contextlib import chdir
import gzip
from hashlib import sha256
import io
import json
from pathlib import Path
import random
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import input_delta as delta


def build(key, data):
    """Exercise the real operator GNU tar builder with harmless local bytes."""
    root = Path('.neural') / key
    script = f'.neural/{key}-source/bench/neural/test.py'
    files = {script: b'raise RuntimeError("do not execute")', **data}
    for name, content in files.items():
        path = root / 'overlay' / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
    job = dict(name=key, args=[script], outputs=['.neural/result'], inputs=list(files))
    cloud_queue.build(root, [job], [], Path('bun'))
    return root / 'inputs.tar.gz'


class InputDeltaTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        here = chdir(tmp.name)
        here.__enter__()
        self.addCleanup(here.__exit__, None, None, None)
        Path('bun').write_bytes(b'\x7fELF' + random.Random(31).randbytes(65536))
        self.wire, self.out = Path('pack.delta'), Path('rebuilt.tar.gz')

    def test_inherited_runtime_is_emitted_once_in_base_and_target(self):
        base = build('base', {'bun': b'ignored overlay'})
        target = build('target', {'bun': b'ignored overlay', '.neural/long-f/a.pt': b'checkpoint'})
        for path in (base, target):
            manifest = json.loads((path.parent / 'files.json').read_bytes())
            with tarfile.open(path) as archive:
                self.assertEqual(archive.getnames(), ['bun', *sorted(set(manifest) - {'bun'})])
                self.assertEqual(archive.extractfile('bun').read(), Path('bun').read_bytes())
        info = delta.prepare(target, [base], self.wire)
        self.assertEqual(delta.apply(self.wire, [base], self.out), info)
        self.assertEqual(self.out.read_bytes(), target.read_bytes())

    def test_real_queue_bytes_across_renames_repeats_and_two_bases(self):
        first = random.Random(1).randbytes(8193)
        second = random.Random(2).randbytes(16385)
        new = b'changed content'
        a = build('aaa', {'.neural/long-f/a.pt': first})
        b = build('bbb', {'.neural/bbb-source/config.json': second})
        target = build('ccc', {
            '.neural/long-f/renamed.pt': first,
            '.neural/ccc-source/' + 'x'*120 + '.json': second,
            '.neural/ccc-source/one.ts': new, '.neural/ccc-source/two.ts': new,
            '.neural/ccc-source/empty.ts': b'',
            '.neural/progress-e9a': b'\x7fELFfake',
            '.neural/libboard_pack.so': b'\x7fELFfake'})
        info = delta.prepare(target, [a, b], self.wire)
        self.assertEqual(info['files'], 9)
        # Reuse bun, the renamed script and two distinct base payloads, then
        # two internal duplicates, including a .so with a different tar mode.
        self.assertEqual(info['reused'], 6)
        self.assertEqual(info['sha256'], json.loads((target.parent / 'jobs.json').read_bytes())['inputs'])
        self.assertEqual(info['bundle_sha256'], sha256(self.wire.read_bytes()).hexdigest())
        self.assertLess(info['bundle_size'], info['size'] // 10)
        self.assertEqual(delta.prepare(target, [a, b], Path('same.delta')), info)
        self.assertEqual(delta.apply(self.wire, [b, a], self.out), info)
        self.assertEqual(target.read_bytes(), self.out.read_bytes())
        self.assertFalse(Path('.neural/long-f/renamed.pt').exists())
        self.assertFalse(Path('.neural/ccc-source').exists())
        with self.assertRaises(FileExistsError):
            delta.apply(self.wire, [a, b], self.out)
        self.assertEqual(target.read_bytes(), self.out.read_bytes())

    def test_worker_is_standalone_and_accepts_only_exact_compressed_target(self):
        base = build('old', {})
        target = build('new', {'.neural/new-source/config.json': b'fresh settings',
                               '.neural/libunion_pack.so': b'\x7fELFtest'})
        info = delta.prepare(target, [base], self.wire)
        worker = Path('input_delta.py')
        worker.write_bytes(Path(delta.__file__).read_bytes())
        result = subprocess.check_output([sys.executable, '-I', '-B', worker, self.wire, self.out, base])
        self.assertEqual(json.loads(result), info)
        self.assertEqual(self.out.read_bytes(), target.read_bytes())
        # Same raw tar and identical members, incompatible gzip container.
        other = bytearray(target.read_bytes())
        other[4] ^= 1
        Path('different.gz').write_bytes(other)
        delta.prepare(Path('different.gz'), [base], Path('other.delta'))
        with self.assertRaisesRegex(ValueError, 'compressed SHA-256'):
            delta.apply(Path('other.delta'), [base], Path('failed'))
        self.assertFalse(Path('failed').exists())

    def test_union_library_has_one_path_and_requires_elf(self):
        with self.assertRaisesRegex(ValueError, 'Expected Linux executable'):
            build('wrong', {'.neural/libunion_pack.so': b'not ELF'})
        for i, name in enumerate(('.neural/study/libunion_pack.so', '.neural/libunion_pack2.so')):
            with self.assertRaisesRegex(ValueError, 'Disallowed file'):
                build('bad'+str(i), {name: b'\x7fELFtest'})
            with self.assertRaisesRegex(ValueError, 'Unexpected or unordered'):
                delta._member(name, 8, 'bun')

    def test_missing_or_changed_base_corrupt_literals_and_malformed_wire(self):
        base = build('old', {})
        target = build('new', {'.neural/new-source/conf.json': b'fresh settings'})
        delta.prepare(target, [base], self.wire)
        for bases in ([], [target]):
            with self.assertRaisesRegex(ValueError, 'base archive'):
                delta.apply(self.wire, bases, self.out)
            self.assertFalse(self.out.exists())
        raw = gzip.decompress(self.wire.read_bytes())
        for bad in (raw[:10], raw + b'junk', raw.replace(b'fresh settings', b'other settings'),
                    raw.replace(b'conf.json', b'../x.json'), raw.replace(b'bun"', b'../"')):
            self.assertNotEqual(bad, raw)
            self.wire.write_bytes(gzip.compress(bad))
            with self.assertRaises(ValueError):
                delta.apply(self.wire, [base], self.out)
            self.assertFalse(self.out.exists())

    def test_reject_unsafe_members_duplicates_and_oversize(self):
        path = Path('invalid.tar.gz')
        for name, kind in (('bun', tarfile.REGTYPE), ('.neural/aaa-source/../x.py', tarfile.REGTYPE),
                           ('.neural/aaa-source/link.py', tarfile.SYMTYPE),
                           ('.neural/aaa-source/hard.py', tarfile.LNKTYPE)):
            with tarfile.open(path, 'w:gz', format=tarfile.GNU_FORMAT) as tar:
                first = tarfile.TarInfo('bun')
                first.mode = 0o700
                tar.addfile(first)
                bad = tarfile.TarInfo(name)
                bad.mode, bad.type = 0o600, kind
                tar.addfile(bad, io.BytesIO())
            with self.subTest(name=name), self.assertRaises(ValueError):
                delta.prepare(path, [], self.wire)
            self.assertFalse(self.wire.exists())
        target = build('new', {})
        with patch.object(delta, '_TAR_LIMIT', 512), self.assertRaises(ValueError):
            delta.prepare(target, [], self.wire)
        self.assertFalse(self.wire.exists())
