from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from trial_replay import verify


class TrialReplayTest(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        self.output, self.archive = root / 'verified', root / 'result.tar.gz'
        self.plan = dict(jobs=[dict(name='study', outputs=['.neural/study'], args=[
            'pinned/native_trial.py', '.neural/study', '--catalogue', 'scratch',
            '--scratch', 'anchor', '--exe', 'worker', '--past', 'frozen', '--seed', 'train',
            '--persistent-audit', '--deals', 'dev', '--iterations', '1', '--slots', '1'])])
        spec = dict(seed='train/0/0', games=1, parallel=1, pairs=[['c', 'r']])
        self.enterContext(patch('trial_replay.schedules', return_value=[spec]))
        self.rows = [dict(deal=0, winner='corp', steps=2, passes=1, digest='0'*64)]
        self.referee = self.enterContext(patch('native_replay.audit_games', return_value=self.rows))
        self.files = []
        for arm in ('control', 'embedding'):
            base = f'.neural/study/{arm}/0000'
            self.files.extend([(base + '.json', spec), (base + '.choices.json', [[0]]),
                               (base + '.audit.json', dict(checked=self.rows, replayed=[0], disputed=[]))])

    def check(self, files, digest=None):
        with tarfile.open(self.archive, 'w:gz') as tar:
            for name, value in files:
                data = json.dumps(value).encode()
                member = tarfile.TarInfo(name)
                member.size = len(data)
                tar.addfile(member, BytesIO(data))
        verify(self.archive, digest or sha256(self.archive.read_bytes()).hexdigest(),
               self.plan, 'study', self.output, 'bun', 2)

    def test_primary_transcripts_only(self):
        self.check(self.files + [('.neural/study/embedding-persistent/0000.json', {}),
                                 ('.neural/study/control/0000.pt', 'unused'),
                                 ('../unexpected', 'unused')])
        self.assertEqual(self.referee.call_count, 2)
        self.assertEqual({p.name for p in self.output.iterdir()}, {'control', 'embedding'})
        self.assertFalse((self.output.parent / 'unexpected').exists())
        for folder in self.output.iterdir():
            self.assertEqual({p.name for p in folder.iterdir()},
                             {'args.json', '0000.json', '0000.choices.json', '0000.audit.json'})
            self.assertEqual(json.loads((folder / 'args.json').read_bytes())['iterations'], 1)

    def test_corrupt_archive_or_last_round_never_publishes_a_partial_set(self):
        self.assertRaisesRegex(ValueError, 'digest', self.check, self.files, 'a'*64)
        self.assertRaisesRegex(ValueError, 'Duplicate', self.check, self.files + self.files[:1])
        self.assertRaisesRegex(ValueError, 'Missing', self.check, self.files[:-1])
        self.referee.assert_not_called()
        for i, value, error in [(-3, dict(games=1), 'schedule'), (-2, [[True]], 'choice'),
                                (-1, dict(checked=self.rows, replayed=[False], disputed=[]), 'recovery'),
                                (-1, dict(checked=[dict(self.rows[0], steps=2.)],
                                          replayed=[], disputed=[]), 'evidence')]:
            files = self.files.copy()
            files[i] = (files[i][0], value)
            self.assertRaisesRegex(ValueError, error, self.check, files)
            self.assertFalse(self.output.exists())
        self.referee.side_effect = [self.rows, [dict(self.rows[0], digest='b'*64)]]
        self.assertRaisesRegex(ValueError, 'local TypeScript', self.check, self.files)
        self.assertFalse(self.output.exists())
