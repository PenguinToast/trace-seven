"""E891. Verify lineage contrasts, paired uncertainty and selective dispatch on toy openings."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lineage_field as f
import lineage_results as scores


class Contrasts(unittest.TestCase):
    def test_additive_ability_and_runner_sign(self):
        # Corp improvement and Runner regression are identical against either opponent.
        games = {}
        for same in (False, True):
            for c, r in f.suite(same):
                games[c, r] = [.1*int(c[0] == 'a')+.2*int(r[0] == 'b')
                               + .25*int(c.endswith('-240')) + .125*int(r.endswith('-240'))]
        result = scores.contrasts(games, ('a0', 'b1'))
        self.assertAlmostEqual(result['own']['corp'][0], .25)
        self.assertAlmostEqual(result['own']['runner'][0], -.125)
        for v in result['own_minus_peer'].values():
            self.assertAlmostEqual(v[0], 0.)

    def test_whole_opening_resampling_cancels_opposite_changes_across_rates(self):
        games = {}
        for same in (False, True):
            for c, r in f.suite(same):
                signal = same and c.endswith('-240') and r.endswith('-0')
                fast = c[:2] in f.RATES['fast']
                games[c, r] = [int(signal and (i < 3) != fast) for i in range(4)]
        with patch.object(f.field, 'SIZE', 4):
            data = scores.compare(games)
        slow = data['slow']['own_minus_peer']
        self.assertEqual([slow[k][0] for k in ('corp', 'runner', 'both')], [37.5]*3)
        self.assertLess(slow['both'][1], slow['both'][2])
        self.assertEqual(data['pooled']['own_minus_peer']['both'], [25., 25., 25.])


class LineageCells(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(patch.object(f, 'ROOT', root/'diagonal'))
        self.enterContext(patch.object(f.field, 'ROOT', root/'original'))
        self.enterContext(patch.object(f.field.panels, 'FIELD', root))
        self.enterContext(patch.object(f.field, 'SIZE', 4))
        self.enterContext(patch.object(f.field.panels, 'reference', return_value='fixture'))
        f.field.ROOT.mkdir()
        weights = root/'weights'
        weights.mkdir()
        pins, panels = {}, {}
        for key in {p for pair in f.field.suite(240) for p in pair}:
            who, age = key.split('-')
            pins[key] = pin = sha256(key.encode()).hexdigest()
            (weights/(pin+'.pt')).write_bytes(key.encode())
            panel = panels.setdefault('circuit-'+who[0], {})
            panel['lane'+who[1]+'-'+age] = dict(sha=pin)
        self.spec = dict(pins=pins, actor=f.field.player_id(), study=f.field.panels.plan.PLAN,
                         reference='fixture', games=4, deals=f.field.DEALS, temperature=f.field.TEMP,
                         through=240, seed=f.field.SEED)
        self.enterContext(patch.object(f, 'ROSTER', f.field.fingerprint(self.spec)))
        (f.field.ROOT/'inputs-240.json').write_text(json.dumps(dict(spec=self.spec, digest=f.ROSTER)))
        (root/'through-240.json').write_text(json.dumps(dict(reference='fixture', panels=panels)))
        stub = root/'dummy'
        stub.write_bytes(b'stub')
        bun = dict(version='1.4.4', executable=str(stub), sha256=sha256(b'stub').hexdigest())
        self.runtime = dict(bun=bun, threads=1, torch=str(f.actor.torch.__version__))
        self.cfg = dict(pool='dev', seed=f.field.DEALS, parallel=4, maxSteps=24000, workers=4,
                        runtime='bun', version=2, headless=True, manual=True, binary=True,
                        temperature=1., deterministic=True, groups=1)
        for c, r in f.suite(False):
            self.publish(c, r)

    def publish(self, c, r):
        link = f.actor.bind(self.spec, self.runtime, c, r, self.cfg)
        rows = [dict(i=i, winner='corp', steps=100, schedule=['a', str(i)], lists=['c', 'r'],
                     corp='C', runner='R') for i in range(4)]
        self.write(f.cell(c, r), dict(link=link, games=rows))

    def write(self, path, value):
        path.write_text(json.dumps(dict(cell=value, sha256=f.actor.identity(value))))

    def test_never_schedule_a_peer_or_a_finished_cell(self):
        f.ROOT.mkdir()
        initial = next(f.suite(True))
        self.publish(*initial)
        missing = list(f.suite(False))[-1]
        f.cell(*missing).unlink()
        launched = []

        def dispatch(cmd, cwd, check):
            self.assertEqual(cmd[3:5], [str(f.field.PLAYER.resolve()), str(f.ROOT)])
            self.assertEqual(cwd, f.field.panels.FROZEN)
            self.assertTrue(check)
            for c, r in json.loads(cmd[-1]):
                self.assertEqual(c[:2], r[:2])
                self.assertFalse(f.cell(c, r).exists())
                launched.append((c, r))
                self.publish(c, r)

        with patch.object(f.subprocess, 'run', side_effect=dispatch):
            f.play(2)
            f.play(2)
        self.assertCountEqual(launched, list(f.suite(True))[1:])
        self.assertEqual(len(launched), 15)
        with self.assertRaisesRegex(ValueError, 'Missing'):
            scores.report()
        self.publish(*missing)
        report = scores.report()
        self.assertEqual((report['reused_games'], report['additional_games']), (64, 64))
        self.assertEqual(len(report['corp_wins']), 32)

    def test_rehashed_cells_must_match_both_lineages_and_openings(self):
        f.ROOT.mkdir()
        for c, r in f.suite(True):
            self.publish(c, r)
        for same in (True, False):
            path = f.cell(*list(f.suite(same))[-1])
            original = path.read_bytes()
            for change in ({'schedule': ['b', '3']}, {'lists': ['w', 'z']}, {'steps': True},
                           {'winner': None}, {'step_cap': True}, {'runner': 'other'}):
                with self.subTest(path=path.name, change=change):
                    value = json.loads(original)['cell']
                    value['games'][3].update(change)
                    self.write(path, value)
                    with self.assertRaises(ValueError):
                        f.read()
            for change in ({'weights': ['wrong']*2}, {'temperature': .7}, {'policy_seed': 884}):
                value = json.loads(original)['cell']
                value['link'].update(change)
                self.write(path, value)
                with self.assertRaisesRegex(ValueError, 'evaluation conditions'):
                    f.read()
            path.write_bytes(original)


if __name__ == '__main__':
    unittest.main()
