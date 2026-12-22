"""E1264. Keep the two proposals fixed and restrict variation to their continuations."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan_repeat as repeat
import plan_repeat_report as report


def root():
    return dict(turn=2, tick=1, digest='abcdef', actions=[1, 2], broad=True, scores=[0., .3, .1])


def tapes():
    return [dict(trace=[[5, a, 7], [3]], ends=[{}, {}], digests=['a', 'b']) for a in (1, 2)]


class Repeat(unittest.TestCase):
    def test_seed_is_common_per_seat_and_pair_only(self):
        streams = repeat.Streams(0, 1, [root()])
        self.assertEqual(streams.proposal(root()['scores'], 'E1238/menu/0/0'), ([1, 2], True))
        with self.assertRaises(ValueError):
            streams.proposal(root()['scores'], 'E1238/menu/0/0')
        a, b = 'E1238/suffix/0/0/runner', 'E1238/suffix/0/0/corp'
        x, y = streams.rng(a), streams.rng(a)
        self.assertIsNot(x, y)
        self.assertEqual(x.getstate(), y.getstate())
        self.assertNotEqual(x.getstate(), streams.rng(b).getstate())
        self.assertNotEqual(x.getstate(), repeat.Streams(0, 2, [root()]).rng(a).getstate())
        with self.assertRaises(ValueError):
            streams.verify()
        streams.rng(b)
        streams.verify()
        with self.assertRaises(ValueError):
            streams.rng('E1238/round/0/0')

    def test_both_forced_clicks_and_absent_games_are_fixed(self):
        old = [root(), None]
        prior, new = tapes(), tapes()
        new[1]['trace'][0][2:] = [2, 6]
        repeat.prefix(old, old, prior, new)
        for arm, game, tick in ((0, 0, 0), (1, 0, 1), (0, 1, 0)):
            bad = deepcopy(new)
            bad[arm]['trace'][game][tick] += 1
            with self.assertRaises(ValueError):
                repeat.prefix(old, old, prior, bad)
        with self.assertRaises(ValueError):
            repeat.prefix(old, [dict(root(), digest='other'), None], prior, new)

    def test_proofs_are_bound_to_selected_draw_and_exact_files(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp).resolve()
            for k in repeat.OUTPUTS:
                (path/k).write_bytes(k.encode())
            proof = dict(label=repeat.LABEL, slot=2, draw=1, n=430, source=repeat.visible.PINS[2],
                         code=repeat.base.pin(Path(repeat.__file__)), collector=repeat.original.COLLECTOR,
                         replay=repeat.base.pin(Path(repeat.visible.__file__)),
                         files={k: sha256(k.encode()).hexdigest() for k in repeat.OUTPUTS})
            raw = json.dumps(proof).encode()
            (path/'proof.json').write_bytes(raw)
            pin = sha256(raw).hexdigest()
            self.assertEqual(report.evidence(path, 2, 1, pin), proof['files'])
            for slot, draw in ((2, 0), (2, 2), (1, 1)):
                with self.assertRaises(ValueError):
                    report.evidence(path, slot, draw, pin)
            (path/'observed.npz').write_bytes(b'altered')
            with self.assertRaises(ValueError):
                report.evidence(path, 2, 1, pin)
