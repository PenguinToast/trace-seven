"""No model loads, simulators, subprocesses or GPU access."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import paired_panels as panels


def schedule(mode):
    children = {}
    for i, group in enumerate(panels.groups(mode)):
        for j, name in enumerate(group):
            t = 10*i+j
            children[name] = [t, t+1, t+6, t+7]
    return dict(mode=mode, children=children, start=0., end=t+8.)


def dump(rows):
    return b'\n'.join(json.dumps(row).encode() for row in rows)


def fixture():
    """Full-sized populations with tiny rows and the original cache bindings."""
    files, pinned = {}, {}
    for rival in panels.RIVALS:
        key = panels.digest(rival)
        games = [(i, rival, 'hard', dict(i=i, steps=42)) for i in range(144 if rival == 'hard' else 288)]
        checksum = panels.digest([key, games])
        files['cache/'+key+'.json'] = json.dumps(dict(checksum=checksum, controls=[g[3] for g in games])).encode()
        complete = games + [(i, 'net', rival, dict(i=i, steps=55)) for i in range(288)]
        rows = [dict(index=i, corp=c, runner=r, outcome=o) for i, c, r, o in complete]
        for name in panels.PATHS:
            stem = name+'/'+rival
            pinned[stem+'.jsonl'] = rows
            files[stem+'.jsonl'] = dump(dict(r, control_key=key, control_reference=checksum) for r in rows)
            hits = 0 if name == 'direct' else len(games)
            log = [dict(control_games=len(games), control_reference=checksum,
                        control_cache_hits=hits, challenger_games=288)]
            files[stem+'.log'] = dump(log + [dict(arena=dict(games=n))
                                             for n in ([288] if hits else [len(games), 288])])
    return files, panels.digest(pinned)


class Panels(unittest.TestCase):
    def test_both_orders_count_startup_and_exit(self):
        self.assertEqual(panels.verify_clock(schedule('serial'), 'serial'), dict(seconds=48, overlap_s=0))
        self.assertEqual(panels.verify_clock(schedule('paired'), 'paired'), dict(seconds=29, overlap_s=8))

    def test_overlapping_interpreters_alone_do_not_count(self):
        for name, position, value in (('lane1-40', 1, 16), ('lane0-40', 0, 6),
                                      ('lane1-16', 0, 17), ('lane0-16', 3, 25)):
            bad = schedule('paired')
            bad['children'][name][position] = value
            with self.assertRaises(ValueError):
                panels.verify_clock(bad, 'paired')

    def test_control_miss_corrupt_cache_and_changed_game_steps(self):
        files, digest = fixture()
        with patch.dict(panels.ROWS, sample=digest):
            proof = panels.verify_rows('sample', files.__getitem__)
            self.assertEqual(len(proof['caches']), 4)
            cache = 'cache/'+panels.digest('past')+'.json'
            for file, old, new in (('lane0-40/past.log', b'"control_cache_hits": 288', b'"control_cache_hits": 0'),
                                   ('lane1-16/medium.jsonl', b'"steps": 55', b'"steps": 56'),
                                   (cache, b'"steps": 42', b'"steps": 43')):
                self.assertIn(old, files[file])
                with patch.dict(files, {file: files[file].replace(old, new, 1)}), self.assertRaises(ValueError):
                    panels.verify_rows('sample', files.__getitem__)

    def test_different_runtime_cache_keys_fail_fresh_comparison(self):
        proof = dict(caches={'past': ('a', 'b')}, rows='same')
        changed = dict(proof, caches={'past': ('new', 'checksum')})
        with patch.object(panels, 'evidence', side_effect=[(proof, {}), (changed, {})]):
            with self.assertRaisesRegex(ValueError, 'different controls'):
                panels.compare('window-a', 'one', 'two')


if __name__ == '__main__':
    unittest.main()
