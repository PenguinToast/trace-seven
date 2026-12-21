import hashlib
import io
from pathlib import Path
import tarfile
from tempfile import TemporaryDirectory
import unittest

from scored_history import recover


class LocalHistoryTest(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.tar = self.root/'capture.tar.gz'
        self.sha = hashlib.sha256(b'model').hexdigest()

    def pack(self, *names):
        with tarfile.open(self.tar, 'w:gz') as archive:
            for name in names:
                item = tarfile.TarInfo(name)
                item.size = 5
                archive.addfile(item, io.BytesIO(b'model'))
        return hashlib.sha256(self.tar.read_bytes()).hexdigest()

    def test_only_requested_content_under_its_digest(self):
        digest = self.pack('ignore', 'lane0/0119.pt')
        recover(self.tar, digest, {'lane0/0119.pt': self.sha}, self.root)
        self.assertEqual((self.root/(self.sha+'.pt')).read_bytes(), b'model')
        self.assertEqual(len(list(self.root.iterdir())), 2)

    def test_fail_closed_on_changed_hash_or_missing_member(self):
        digest = self.pack('a')
        for h, name, sha in [('0'*64, 'a', self.sha), (digest, 'b', self.sha),
                             (digest, 'a', '1'*64)]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                recover(self.tar, h, {name: sha}, self.root)
        self.assertEqual(list(self.root.iterdir()), [self.tar])

    def test_duplicate_member_is_ambiguous(self):
        digest = self.pack('a', 'a')
        with self.assertRaisesRegex(ValueError, 'Invalid historical member'):
            recover(self.tar, digest, {'a': self.sha}, self.root)


if __name__ == '__main__':
    unittest.main()
