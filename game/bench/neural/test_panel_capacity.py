"""Evaluation time projections must preserve populations and simultaneous clocks."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import panel_capacity as cap


def logs(panel):
    files = {}
    for rival, seconds in zip(cap.RIVALS, (10, 30, 10, 80)):
        n = 144 if rival == 'hard' else 288
        arena = dict(parallel=144, workers=12, seconds=seconds, games=288, read_s=5, inference_s=2)
        hits = 0 if panel == 'direct' else n
        rows = [] if hits else [dict(arena=dict(arena, games=n))]
        rows += [dict(arena=arena), dict(control_games=n, control_cache_hits=hits,
                                        challenger_games=288, control_reference=rival)]
        files[f'{panel}/{rival}.log'] = '\n'.join(map(json.dumps, rows))
    return files


class PanelCapacity(unittest.TestCase):
    def test_past_can_only_hide_behind_guarded_and_medium(self):
        refs = {}
        cold = cap.costs(logs('direct'), 'direct', refs)
        warm = cap.costs(logs('lane0-40'), 'lane0-40', refs)
        self.assertEqual((cold['controls'], warm['controls']), (130, 0))
        self.assertEqual((cold['past_overlap'], warm['past_overlap']), (40, 20))
        refs['past'] = 'changed'
        with self.assertRaisesRegex(ValueError, 'controls'):
            cap.costs(logs('lane0-40'), 'lane0-40', refs)

    def test_later_exit_can_switch_lanes(self):
        panels, work = [], {}
        for name, t, seconds, read in zip(cap.group_clock.NAMES, (0, 20, 21, 40, 40),
                                          (10, 10, 8, 8, 8), (4, 8, 0, 4, 4)):
            panels.append(dict(name=name, launch=t, start=t, end=t+seconds, exit=t+seconds))
            work[name] = dict(arenas=seconds, read=read, inference=0, controls=0, past_overlap=0)
        result = cap.critical(panels, work)
        self.assertEqual(result['panel_union'], 28)
        # Direct saves 2s. First pair's slower lane saves 4s but the pair
        # saves only 1s. The two identical 2s improvements count once.
        self.assertEqual(result['read_2x'], 5)

    def test_odd_prefix_is_a_projection_until_terminal(self):
        log = [dict(verified=432), dict(games=432, teacher_free=True, iteration=0), {}, {}, {}]
        files = {'lane0/0000.ready.json': json.dumps(dict(segment=1, wall_s=20, log=log))}
        snapshot = files, dict(count=1, terminal=False), 'archive'
        first = dict(timing='measured', potential_s=dict(direct=100), evaluation_s=400)
        with patch.object(cap.published_window, 'read', return_value=snapshot), patch.object(cap.shared_epoch, 'verify'):
            result = cap.device(None, None, first)
        self.assertIn('projection', result['timing'])
        self.assertEqual(result['saved_games'], 432)
        self.assertEqual(result['games_h']['through_evaluation'], cap.GAMES*3600/2000)
        self.assertEqual(result['full_run_upper_games_h'], cap.GAMES*3600/20)


if __name__ == '__main__':
    unittest.main()
