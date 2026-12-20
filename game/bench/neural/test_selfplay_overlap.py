"""Matched chance schedules can produce different play. Fresh seeds can repeat play."""
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from selfplay_overlap import count, records


class TestOverlap(unittest.TestCase):
    def test_live_suffix_ignores_unfinished_update_and_binds_opening(self):
        with TemporaryDirectory() as path:
            root = Path(path)
            parent = root/'0000.pt'
            parent.write_bytes(b'prior')
            home = root/'a-graph'
            home.mkdir()
            (home/'0001.pt').write_bytes(b'saved')
            deck = dict(identity='test', cards={'test': 1})
            specs = [dict(seed=str(i), games=1, pairs=[[deck, deck]]) for i in range(3)]
            workload = root/'workload.json'
            workload.write_text(json.dumps(dict(rounds=specs)))
            args = dict(workload=str(workload), workload_sha256=sha256(workload.read_bytes()).hexdigest(),
                        resume=str(parent), resume_sha256=sha256(parent.read_bytes()).hexdigest(),
                        start_iteration=1, iterations=3, stream_audit=True, parallel=1)
            (home/'args.json').write_text(json.dumps(args))
            snapshot = dict(specs[1], forced_passes=True, captions=True, run_history=True,
                            access_links=True, current_links=True, parallel=1)
            (home/'0001.json').write_text(json.dumps(snapshot))
            checked = [dict(deal=0, steps=4, passes=2, digest='01'*32, winner='runner')]
            audit = dict(streamed=True, checked=checked, replayed=[0], disputed=[],
                         native_s=.5, recovery_s=.1, audit_s=.1)
            (home/'0001.audit.json').write_text(json.dumps(audit))
            update = dict(iteration=1, games=1, decisions=2, teacher_free=True, corp_wins=0)
            log = home.with_suffix('.log')
            rows = [update, dict(total_s=2), dict(update, iteration=2)]
            log.write_bytes(b''.join(json.dumps(r).encode()+b'\n' for r in rows)+b'{"ppo":')
            [(key, digest, i)] = records(home, live=True)
            self.assertEqual((key[:2], digest, i), (('1', 0), b'\x01'*32, 1))
            with self.assertRaises(ValueError):
                list(records(home))
            parent.write_bytes(b'other')
            with self.assertRaisesRegex(ValueError, 'prefix'):
                list(records(home, live=True))

    def test_same_deal_and_same_transcript_are_separate_counts(self):
        runs = [('a', [('one', b'a', 0), ('two', b'b', 1)]),
                ('b', [('one', b'a', 0), ('two', b'c', 1), ('three', b'b', 2)])]
        out = count(runs)
        self.assertEqual((out['processed'], out['distinct_deals'], out['distinct_transcripts']), (5, 3, 3))
        self.assertEqual(out['runs']['b'], dict(processed=3, repeated_deals=2, repeated_transcripts=2,
                                                 repeated_at_opening_update=1, new_transcripts=1))
        with self.assertRaises(ValueError):
            count(runs+runs)


if __name__ == '__main__':
    unittest.main()
