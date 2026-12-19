"""The timing experiment may skip work offers, never terminal evidence."""
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_chunk_audit as bench


class StaggeredReplay(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.file = Path(tmp.name) / 'round.json'
        self.choices = [[1]*320, [2]*7, [3]*193]
        self.receipts = [dict(deal=i, steps=len(tape)+2, passes=2, winner='corp', digest=str(i))
                         for i, tape in enumerate(self.choices)]
        self.file.write_text(json.dumps(dict(mode='policy', parallel=2, games=3)))
        self.file.with_suffix('.choices.json').write_text(json.dumps(self.choices))
        self.file.with_suffix('.audit.json').write_text(json.dumps(
            dict(replayed=[], disputed=[], checked=self.receipts)))

    def test_refill_uses_global_deal_and_seals_after_exact_boundary(self):
        # The third tape starts at tick 7 and offers its first prefix at tick 200.
        self.assertEqual(bench.dispatch(self.choices, 2, 128, staggered=True), [
            (14, True, 1, 7), (256, False, 0, 128),
            (400, False, 2, 193), (400, True, 2, 193),
            (520, False, 0, 320), (520, True, 0, 320)])
        with self.assertRaisesRegex(ValueError, '128'):
            bench.dispatch(self.choices, 2, 64, staggered=True)

    def test_counts_actual_requests_and_checks_all_receipts_after_skips(self):
        with patch.object(bench, 'ChunkAudit') as constructor:
            audit = constructor.return_value.__enter__.return_value
            audit.staggered_offered = 3
            audit.staggered_sent = 1
            audit.finish.return_value = self.receipts
            def replay():
                return bench.replay(self.file, 'bun', 2, None, 128, 0, staggered=True)

            row = replay()
            self.assertIs(constructor.call_args.kwargs['staggered'], True)
            self.assertEqual((row['packets'], row['staggered_offered'], row['staggered_sent']), (4, 3, 1))
            self.assertEqual([(i, len(t)) for (i, t), _ in audit.progress.call_args_list],
                             [(0, 128), (2, 193), (0, 320)])
            self.assertEqual(dict(args for args, _ in audit.submit.call_args_list), dict(enumerate(self.choices)))
            self.assertEqual(audit.finish.call_args.args[1:], (self.choices, ['0', '1', '2']))
            audit.staggered_offered = 2
            with self.assertRaisesRegex(ValueError, 'prefix counts'):
                replay()
            audit.staggered_offered = 3
            audit.finish.return_value = [self.receipts[0], dict(self.receipts[1], winner='runner'), self.receipts[2]]
            with self.assertRaisesRegex(ValueError, 'Receipt drift'):
                replay()

    def test_third_mode_must_share_the_same_frozen_inputs(self):
        argv = ['bench_chunk_audit.py', '--staggered', str(self.file)]
        with patch.object(sys, 'argv', argv), redirect_stdout(io.StringIO()), patch.object(
                bench, 'replay', side_effect=[dict(source=s) for s in ('same', 'same', 'different')]):
            with self.assertRaisesRegex(ValueError, 'Source changed'):
                bench.main()
