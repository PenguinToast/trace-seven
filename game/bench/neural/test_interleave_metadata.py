"""Inert protocol-2 fixtures for the E310/E312 metadata distinction."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import interleave_metadata as meta


def number(i):
    return i.to_bytes(4, 'little')


def string(s, memo):
    return b'X' + number(len(s)) + s + b'r' + number(memo)


def example(shared):
    # memo 301 = device value. The RNG dictionary key either points at
    # this value, or occupies an additional slot ahead of another alias.
    key = b'j' + number(301) if shared else string(b'cuda', 305)
    after = 305 if shared else 306
    return (b'\x80\x02}(' + string(b'device', 300) + string(b'cuda', 301)
            + string(b'bf16', 302) + b'\x88' + string(b'rng', 303)
            + b'}(' + string(b'cpu', 304) + b'N' + key + b'('
            + string(b'payload', after) + b'j' + number(after) + b'j' + number(304) + b'tuu.')


class InterleaveMetadataTest(unittest.TestCase):
    def test_memo_reuse_preserves_all_values_and_tensor_storage(self):
        raw = BytesIO()
        with ZipFile(raw, 'w') as z:
            z.writestr('archive/data.pkl', example(False))
            z.writestr('archive/byteorder', b'little')
            z.writestr('archive/data/0', b'RNG')
            z.writestr('archive/data/1', b'AdamW')
        tensors, before = meta.ni.evidence(raw)
        changed = meta._checkpoint(raw.getvalue())
        self.assertEqual(meta.ni.evidence(BytesIO(changed)), [tensors, sha256(example(True)).hexdigest()])
        self.assertEqual(before, sha256(example(False)).hexdigest())

    def test_reject_already_aliased_or_ambiguous_identity(self):
        raw = example(False)
        for invalid in (example(True), raw.replace(b'device', b'parent'), raw.replace(b'rng', b'odd'),
                        raw.replace(b'j'+number(306), b'j'+number(305)), raw+b'anything'):
            with self.subTest(invalid=invalid), self.assertRaises(RuntimeError):
                meta._alias(invalid)

    def test_digest_prefix_and_coverage_required_before_derivation(self):
        with TemporaryDirectory() as folder:
            path = Path(folder)/'test.tar.gz'
            for job, message in [('prefill-a-scratch', 'prefix'), ('referee-b-scratch', 'Missing')]:
                with tarfile.open(path, 'w:gz') as tar:
                    log = tarfile.TarInfo('reports/' + job + '.log')
                    log.size = 2
                    tar.addfile(log, BytesIO(b'{}'))
                with self.assertRaisesRegex(RuntimeError, 'digest'):
                    meta.derive(path, '0'*64)
                with self.assertRaisesRegex(RuntimeError, message):
                    meta.derive(path, sha256(path.read_bytes()).hexdigest())
