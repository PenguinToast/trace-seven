"""Guard the paired opening and matched steady-state load on both devices."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from readback_crossover import blocks, check_pair, schedule


class Crossover(unittest.TestCase):
    def test_collectors_share_a_mode_per_gpu_after_opening(self):
        for device in range(2):
            a, b = [schedule(device, lane) for lane in range(2)]
            self.assertNotEqual(a[0], b[0])
            self.assertEqual(a[1:], b[1:])
            self.assertFalse(any(a[1:8]))
            steady = a[8:]
            self.assertEqual(len(steady), 32)
            self.assertEqual(sum(steady), 16)
            self.assertEqual(sum(i for i, x in enumerate(steady) if x), sum(range(32))//2)
            self.assertEqual(steady, tuple(not x for x in schedule(1-device, 0)[8:]))

    def test_save_windows_include_repair_time_once_and_bind_logs_to_receipts(self):
        files, events = {}, []
        for lane in (0, 1):
            rows = []
            for i, pinned in enumerate(schedule(0, lane)):
                primary = dict(readback_bytes=32)
                if pinned:
                    primary['readback_wait_s'] = .2
                update = dict(iteration=i, teacher_free=True, games=432,
                              rollout_sha256='ab'*32, behavior_sha256='cd'*32)
                marker = [update, dict(primary_pinned=pinned)]
                files[f'lane{lane}/{i:04d}.ready.json'] = json.dumps(dict(log=marker))
                rows.append(dict(arena=primary))
                if i == 10:
                    rows.append(dict(arena=dict(games=1)))
                rows.extend(marker)
                j = 2*i+lane
                events.append(dict(event='saved', index=j, clock=j+int(j >= 20)))
            files[f'lane{lane}.log'] = '\n'.join(map(json.dumps, rows))
        clock = dict(runs=[dict(events=events[:40]), dict(events=events[40:])])
        actual = blocks(0, files, clock)
        self.assertEqual([x['seconds'] for x in actual], [9]+[8]*7)
        self.assertEqual(sum(x['games'] for x in actual if x['pinned']), 32*432)
        files['lane1/0021.ready.json'] = files['lane1/0022.ready.json']
        with self.assertRaises(ValueError):
            blocks(0, files, clock)

    def test_primary_actor_must_agree_with_its_timer_and_sibling(self):
        def log(on):
            return [dict(arena=dict(readback_bytes=32, **({'readback_wait_s': .1} if on else {}))),
                    dict(iteration=0, teacher_free=True, games=432, rollout_sha256='ab'*32,
                         behavior_sha256='cd'*32), dict(primary_pinned=on)]
        a, b = log(False), log(True)
        check_pair(a, b, 0)
        with self.assertRaises(ValueError):
            check_pair(a, b, 1)
        with self.assertRaises(ValueError):
            check_pair(a, [a[0], *b[1:]], 0)
        for key in ('rollout_sha256', 'behavior_sha256'):
            with self.assertRaises(ValueError):
                check_pair(a, [b[0], dict(b[1], **{key: 'ae'*32}), b[2]], 0)


if __name__ == '__main__':
    unittest.main()
