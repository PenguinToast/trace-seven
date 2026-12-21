"""The idle replay must leave a complete and independently checkable training trace."""
from contextlib import redirect_stdout
from copy import deepcopy
import io
import json
from pathlib import Path
import shlex
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reuse_handoff as h


class ReuseHandoff(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.enterContext(patch.object(h, 'ROOT', Path(tmp.name)))
        self.enterContext(patch.object(h, 'AGE', h.ROOT/'age'))

    def test_no_replay_without_registration_or_after_attempt_or_staging(self):
        with patch.object(h, 'registration', side_effect=AssertionError('replay')):
            h.once(None, [], None, None)
            (h.ROOT/'registered.json').touch()
            h.AGE.mkdir()
            for block in [h.ROOT/'gpu.json', h.ROOT/'started.json', h.AGE/'staging.json']:
                block.touch()
                h.once(None, [], None, None)
                block.unlink()

    def test_both_assigned_devices_must_be_idle(self):
        with self.assertRaises(ValueError):
            h.command(['a', 'a'])
        args = shlex.split(h.command(['a', 'b']))
        script = args[args.index('-c')+1]
        blob = b'fixture'
        for answer in ('a,0,0\nb,0,5', 'a,256,0\nb,0,0', 'c,0,0\nb,0,0', 'a,0,0'):
            capture = io.StringIO()
            with (redirect_stdout(capture), patch('subprocess.check_output', return_value=answer),
                  patch('subprocess.run', side_effect=AssertionError('unexpected replay')),
                  patch.object(sys, 'stdin', SimpleNamespace(buffer=io.BytesIO(blob))),
                  patch.object(sys, 'argv', ['-', h.sha256(blob).hexdigest(), args[-1]])):
                exec(script, {})
            self.assertEqual(h.summary(json.loads(capture.getvalue())), dict(skipped='busy'))

    def pair(self):
        result = {}
        keys = [[144, 48, 160, 16], [192, 64, 320, 16], [208, 96, 320, 24]]
        for name in h.JOBS:
            (h.ROOT/name).mkdir()
            rows = []
            for i in range(2):
                log = [dict(decisions=42+i, rollout_sha256='r', behavior_sha256='b'),
                       dict(ppo=[1]), dict(ppo=[2]), dict(shared=dict(live=[2, 3, 4], eligible=9, dynamic=2),
                                                          warm_rate=dict(parent=dict(checkpoint='p')))]
                mark = dict(identity=dict(torch='t'), log=log, shuffle=i)
                (h.ROOT/name/f'{i:04d}.ready.json').write_text(json.dumps(mark))
                fresh = dict(states=['a'*64, 'b'*64], used=keys, new=keys, reused=[], tables=list(range(6)),
                             calls=9, dynamic=2, metrics=[[1], [2]], shuffle=i, overflow=False, learner_s=2.)
                kept = dict(deepcopy(fresh), new=[] if i else keys, reused=keys if i else [], learner_s=1.)
                rows.append(dict(games=432, decisions=42+i, rollout='r', behavior='b', fresh=fresh, kept=kept))
            result[name] = dict(mode='cuda', torch='t', job=name, parent='p', peak_bytes=100, rows=rows)
        return result

    def test_unchanged_weights_alone_are_insufficient(self):
        data = self.pair()
        self.assertEqual(h.summary(data)[h.JOBS[1]]['seconds_fresh_kept'], [[2., 1.], [2., 1.]])
        for change in (dict(states=['c'*64, 'b'*64]), dict(overflow=True), dict(learner_s=float('inf')),
                       dict(shuffle=0), dict(metrics=[[1], [3]]), dict(reused=[]), dict(calls=0)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                damaged = deepcopy(data)
                damaged[h.JOBS[1]]['rows'][1]['kept'].update(change)
                h.summary(damaged)
        data[h.JOBS[0]]['rows'][0]['behavior'] = 'changed'
        with self.assertRaisesRegex(ValueError, 'trajectory'):
            h.summary(data)


if __name__ == '__main__':
    unittest.main()
