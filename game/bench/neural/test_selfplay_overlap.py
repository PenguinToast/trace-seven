"""Matched chance schedules can produce different play. Fresh seeds can repeat play."""
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from unittest.mock import patch
from selfplay_overlap import count, joined, matched, records


class TestOverlap(unittest.TestCase):
    def test_repeats_do_not_charge_untrained_history_or_later_equal_actions(self):
        from selfplay_overlap import credited_overlap
        prior = [dict(deal=i, steps=7, passes=2, digest=str(i)) for i in range(3)]
        current = [*prior[:2], dict(prior[2], digest='new')]
        baseline = [[1, 2, 0, 0, 1]]*3
        traces = [*baseline[:2], [1, 2, 0, 2, 1]]
        self.assertEqual(credited_overlap(traces, current, baseline, prior, cuts={1: 4, 2: 2}),
                         dict(same_as_control=2, same_continuations=1, same_rows=6,
                              common_live_prefix=7, common_burn_in=6))
        for invalid in ({2: 4}, {1: 5}, {3: 1}):
            with self.assertRaises(ValueError):
                credited_overlap(traces, current, baseline, prior, cuts=invalid)
        with self.assertRaisesRegex(ValueError, 'referee'):
            credited_overlap(baseline, current, baseline, prior)

    def test_join_uses_only_commits_through_the_exact_resumed_weight(self):
        with TemporaryDirectory() as path:
            old, new = Path(path)/'old', Path(path)/'new'
            old.mkdir()
            new.mkdir()
            pt = old/'0001.pt'
            pt.write_bytes(b'one')
            base = dict(start_iteration=0, seed=31, workload_sha256='a'*64)
            end = dict(base, start_iteration=2, resume=str(pt), resume_sha256=sha256(b'one').hexdigest())
            (old/'args.json').write_text(json.dumps(base))
            (new/'args.json').write_text(json.dumps(end))
            with patch('selfplay_overlap.records', side_effect=lambda f, **kw:
                       [(f, b'', i, [1]) for i in (range(3) if f == old else range(2, 4))]):
                self.assertEqual([(r[0], r[2]) for r in joined(new)], [(old, 0), (old, 1), (new, 2), (new, 3)])
                (old/'args.json').write_text(json.dumps(dict(base, seed=32)))
                with self.assertRaisesRegex(ValueError, 'changed recipe'):
                    list(joined(new))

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
            actions = home/'0001.choices.json'
            actions.write_text('[[0, 2]]')
            self.assertEqual(list(records(home, live=True, paths=True)), [(key, digest, 1, [0, 2])])
            actions.write_text('[[0]]')
            with self.assertRaisesRegex(ValueError, 'path length'):
                list(records(home, live=True, paths=True))
            with self.assertRaises(ValueError):
                list(records(home))
            parent.write_bytes(b'other')
            with self.assertRaisesRegex(ValueError, 'prefix'):
                list(records(home, live=True))

    def test_matched_counts_the_longest_prefix_once_and_separates_planned_openings(self):
        first = ('a', b'1', 0, [0, 1])
        last = ('b', b'2', 1, [0, 0, 2, 1])
        change = ('b', b'3', 1, [0, 1, 2, 1])
        third = ('b', b'4', 1, [0, 1, 2, 3])
        result = matched([('control', [first, last]), ('fork', [first, change]),
                          ('other', [first, third]), ('copy', [first, change])], [0, 1, 0, 1])
        self.assertEqual((result['distinct_deals'], result['distinct_transcripts']), (2, 4))
        self.assertEqual(result['runs']['fork'], dict(games=2, rows=6, planned=1, planned_rows=2,
                                                     repeated=0, prefix_rows=1))
        self.assertEqual(result['runs']['other'], dict(games=2, rows=6, planned=0, planned_rows=0,
                                                      repeated=1, prefix_rows=5))
        self.assertEqual(result['runs']['copy']['prefix_rows'], 4)
        for bad in [('c', *last[1:]), ('b', b'2', 1, change[3]), ('b', b'3', 1, last[3]),
                    ('b', b'3', 1, [0, 0])]:
            with self.assertRaises(ValueError):
                matched([('control', [first, last]), ('other', [first, bad])], [0, 1])
        with self.assertRaisesRegex(ValueError, 'Opening'):
            matched([('control', [first, last]), ('other', [('a', b'2', 0, [1]), change])], [0, 1])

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
