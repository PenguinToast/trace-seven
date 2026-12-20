"""Collector handoff must never authorize an update or release a second actor on retry."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from duplex_worker import _Gate
from encoder_overlap import _EarlyRelease, release_timing


class Handoff(unittest.TestCase):
    primary = SimpleNamespace(shadow=True, reference=False, retry=None)
    retry = SimpleNamespace(shadow=False, reference=True, retry=[5])

    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        self.gate = _Gate(self.folder, 0, (0, 0), False, time.monotonic()+10, None)
        self.gate.event('rollout')

    def test_only_primary_returns_the_collector_slot(self):
        def play(*, simulator):
            self.assertEqual((self.folder/'collected-0').exists(), simulator is self.retry)
            return simulator.retry

        release = _EarlyRelease(self.gate, play)
        with self.assertRaises(ValueError):
            release(simulator=self.retry)
        with self.assertRaises(ValueError):
            release.verified()
        self.assertIsNone(release(simulator=self.primary))
        self.assertTrue((self.folder/'collected-0').is_file())
        self.assertEqual(release(simulator=self.retry), [5])
        with self.assertRaises(ValueError):
            release(simulator=self.primary)
        self.assertEqual(self.gate.step, 2)
        self.assertEqual(len(release.windows), 1)
        self.assertNotIn('verified', release.windows[0])
        release.verified()
        self.assertGreaterEqual(release.windows[0]['verified'], release.windows[0]['primary_end'])
        with self.assertRaises(ValueError):
            release.verified()
        self.assertFalse((self.folder/'saved-0').exists())

    def test_failed_play_cannot_publish_a_save(self):
        def fail(*, simulator):
            raise RuntimeError('simulator stopped')

        release = _EarlyRelease(self.gate, fail)
        with self.assertRaises(RuntimeError):
            release(simulator=self.primary)
        self.assertFalse((self.folder/'collected-0').exists())
        self.assertEqual(release.windows, [])
        release.play = lambda **kwargs: None
        release(simulator=self.primary)
        release.play = fail
        with self.assertRaises(RuntimeError):
            release(simulator=self.retry)
        self.assertEqual(self.gate.step, 2)
        self.assertNotIn('verified', release.windows[0])
        self.assertFalse((self.folder/'saved-0').exists())

    def test_active_tail_only_releases_peer_collection(self):
        def play(*, simulator):
            release.frame(33)
            self.assertEqual(self.gate.step, 1)
            for n in (32, 30, 1, 1, 0):
                release.frame(n)
                self.assertEqual(self.gate.step, 2)
                with self.assertRaises(ValueError):
                    release.verified()

        release = _EarlyRelease(self.gate, play, tail=True)
        release(simulator=self.primary)
        window, = release.windows
        self.assertEqual((window['released_at'], window['tail_frames'], window['tail_rows']), (32, 4, 64))
        self.assertFalse((self.folder/'saved-0').exists())
        release.verified()

    def test_count_only_real_peer_play_during_verification(self):
        def run(i, clocks):
            return dict(events=[dict(index=i, event=label, clock=t) for label, t in
                                zip(('rollout', 'collected', 'learning', 'saved'), clocks, strict=True)])
        timeline = dict(runs=[run(0, (0, 6, 11, 12)), run(1, (8, 10, 16, 18))])
        windows = [[dict(index=0, primary_end=5, verified=11)],
                   [dict(index=1, primary_end=9, verified=15)]]
        totals = release_timing(timeline, windows)
        self.assertEqual(totals['remaining_s'], 10)
        self.assertEqual(totals['overlap_s'], 1)
        with self.assertRaises(ValueError):
            release_timing(timeline, windows[::-1])
        windows[0][0].update(primary_end=9, released_at=32, tail_frames=10, tail_rows=45)
        with self.assertRaises(ValueError):
            release_timing(timeline, windows)
        totals = release_timing(timeline, windows, tail=True)
        self.assertEqual(totals['tail_overlap_s'], 1)
        self.assertEqual(totals['overlap_s'], 1)
        windows[0][0]['verified'] = 12
        with self.assertRaises(ValueError):
            release_timing(timeline, windows, tail=True)


if __name__ == '__main__':
    unittest.main()
